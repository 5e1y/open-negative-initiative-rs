//! What the pipeline tests share: a noise source, the judges of a stage against its reference, and
//! the gap between two renders.

#![allow(dead_code)]

use oni_graph::{Graph, Image};

pub type V4 = [f32; 4];

/// Largest error accepted, as |gpu - cpu| / (1 + |cpu|): lavapipe's `exp2` and `log2` sit near 1e-6.
pub const TOLERANCE: f32 = 1e-4;

pub fn graph(check: &str) -> Option<Graph> {
    Graph::new().map_err(|e| println!("SKIPPED {check}: {e}")).ok()
}

/// Deterministic noise in `low..high`, alpha one.
pub fn noise(width: u32, height: u32, seed: u64, low: f32, high: f32) -> Vec<V4> {
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    let mut next = move || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        low + ((state >> 40) as f32 / (1u64 << 24) as f32) * (high - low)
    };
    (0..width * height).map(|_| [next(), next(), next(), 1.0]).collect()
}

/// Largest relative error; a NaN on either side is infinite, so a NaN pixel never scores 0.
pub fn error(a: &[V4], b: &[V4]) -> f32 {
    assert_eq!(a.len(), b.len(), "buffers of different sizes");
    assert!(!a.is_empty(), "nothing to compare");
    a.iter()
        .zip(b)
        .flat_map(|(p, q)| {
            (0..4).map(move |c| {
                if p[c] == q[c] {
                    return 0.0;
                }
                let e = (p[c] - q[c]).abs() / (1.0 + q[c].abs());
                if e.is_nan() { f32::INFINITY } else { e }
            })
        })
        .fold(0.0, f32::max)
}

/// The GPU agrees with the reference and refuses the twin.
pub fn judge(name: &str, gpu: &[V4], reference: &[V4], twin: &[V4]) {
    let (e, t) = (error(gpu, reference), error(gpu, twin));
    println!("{name}: error {e:.2e}, twin {t:.2e}");
    assert!(e < TOLERANCE, "{name}: the GPU is {e:.2e} off its reference");
    assert!(t > TOLERANCE, "{name}: the twin passes at {t:.2e}, so the check sees nothing");
}

pub fn whole(g: &mut Graph, image: &Image) -> Vec<V4> {
    g.render(image, image.extent(), None).expect("the stage renders")
}

pub fn mapped(pixels: &[V4], f: impl Fn(V4) -> V4) -> Vec<V4> {
    pixels.iter().map(|&p| f(p)).collect()
}

/// Mean, 99th centile and worst of the worst channel's gap, after the output clip both sides share.
pub fn gap(a: &[V4], b: &[V4]) -> (f64, f64, f64) {
    assert_eq!(a.len(), b.len(), "renders of different sizes");
    let clip = |x: f32| x.clamp(0.0, 1.0);
    let mut e: Vec<f64> =
        a.iter().zip(b).map(|(x, y)| (0..3).map(|c| f64::from((clip(x[c]) - clip(y[c])).abs())).fold(0.0, f64::max)).collect();
    let mean = e.iter().sum::<f64>() / e.len() as f64;
    e.sort_by(|x, y| x.total_cmp(y));
    (mean, e[e.len() * 99 / 100], *e.last().unwrap())
}

/// The stops a paper's bake lifts its middle tones by (`scripts/paper-looks.py`'s `lift`), none on ONI's own.
pub fn lift_of(paper: oni_settings::PaperStock) -> f32 {
    let look: serde_json::Value = serde_json::from_str(&paper.entry().expect("its file").look).unwrap();
    look["lift"].as_f64().map_or(0.0, |v| v as f32)
}

/// The share whose odds, raised by `stops` of the film's own (1.8594 a stop), lay it on `u`.
pub fn unlifted(u: f32, stops: f32) -> f32 {
    let gain = 1.8594f32.powf(stops);
    u / (gain - (gain - 1.0) * u)
}

/// Oklab of linear sRGB light (Ottosson 2020).
pub fn oklab(rgb: [f64; 3]) -> [f64; 3] {
    let l = (0.412_221_470_8 * rgb[0] + 0.536_332_536_3 * rgb[1] + 0.051_445_992_9 * rgb[2]).cbrt();
    let m = (0.211_903_498_2 * rgb[0] + 0.680_699_545_1 * rgb[1] + 0.107_396_956_6 * rgb[2]).cbrt();
    let s = (0.088_302_461_9 * rgb[0] + 0.281_718_837_6 * rgb[1] + 0.629_978_700_5 * rgb[2]).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// The shipped catalogue with the reversal films no build ships (`oni-settings/stocks/reversal/`) laid as a person's own
/// files, as a developer trying them lays them in `Stocks`: their model stays checked on their data.
pub fn with_reversal_films() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        use oni_settings::stocks::{Catalogue, Loaded, Origin, file, hash, install, shipped};
        let (mut files, canisters) = shipped();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/stocks/reversal");
        let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
        paths.retain(|p| p.extension().is_some_and(|e| e == "json") && !p.file_name().unwrap().to_string_lossy().starts_with('.'));
        paths.sort();
        assert_eq!(paths.len(), 4, "the reversal films no build ships: {paths:?}");
        for path in paths {
            let bytes = std::fs::read(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            files.push(Loaded { name, origin: Origin::Own(path.clone()), file: file::read(&bytes).unwrap(), hash: hash(&bytes) });
        }
        let (catalogue, refused) = Catalogue::build(files, canisters);
        assert!(refused.is_empty(), "{refused:?}");
        install(catalogue);
    });
}

/// Every film a data sheet profiles, the reversal films no build ships among them.
pub fn sheets() -> Vec<oni_settings::VirtualStock> {
    with_reversal_films();
    oni_settings::VirtualStock::sheets()
}
