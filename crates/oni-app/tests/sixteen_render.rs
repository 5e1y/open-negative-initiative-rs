//! A photo of ONI 1.6 migrated onto the 2.0 chain prints on its face's 1.6 paper near 1.6.0's own render of it: each
//! fixture's reference is that render's mean CIELAB over a 6 by 4 grid, frozen; on ONI Flat it lies far from it.

use oni_app::render::{self, Device, Engine, Linear, Reading};
use oni_settings::{PaperStock, PipelineSettings, sidecar};
use std::path::Path;

type Grid = [[f32; 3]; 24];

/// 1.6.0's render of DSC_6452 on the Scanner face, ONI machine (corpus 347).
const SCANNER: Grid = [
    [69.22, -4.76, 5.39], [85.05, -4.18, 1.77], [73.94, -4.51, 8.27], [73.42, -4.28, 5.86], [46.65, -8.53, 11.88], [45.24, -9.01, 17.41],
    [51.59, -9.13, 17.03], [61.76, -4.16, 10.25], [47.88, -1.12, 1.08], [49.17, 8.99, -5.94], [46.32, -6.43, 15.48], [46.23, -6.39, 12.53],
    [27.1, 1.08, 2.05], [46.91, 0.76, 2.41], [38.48, 3.28, 1.21], [31.55, 7.67, -2.99], [38.71, 3.7, -1.78], [30.72, 2.56, -1.81],
    [49.56, 1.21, 2.47], [64.29, -0.69, 2.66], [54.27, 0.12, 2.77], [25.85, 5.73, -4.5], [23.71, 3.28, -3.19], [33.36, 2.69, -6.35],
];
/// 1.6.0's render of DSC_6438 on the Pro face (corpus 047).
const PRO: Grid = [
    [82.13, -0.62, -2.86], [85.55, -0.63, -1.99], [86.78, -0.62, -1.42], [86.23, -0.69, -1.33], [77.75, -1.16, -1.6], [63.36, -0.54, -3.22],
    [52.75, -1.78, -4.39], [71.53, -0.89, -2.34], [71.01, -0.49, -1.65], [56.06, -1.15, -3.99], [40.96, -2.18, -5.25], [29.18, -1.5, -4.79],
    [55.89, 0.24, -1.88], [66.02, -1.34, -0.83], [64.69, -1.69, -0.94], [63.49, -1.63, -1.55], [64.45, -1.25, -0.99], [53.07, 0.36, -1.29],
    [52.92, 0.95, -2.96], [62.47, -0.44, -0.79], [65.47, -0.96, -0.32], [64.13, -0.8, -0.93], [61.56, -0.25, -1.88], [55.43, 0.82, -3.31],
];

fn lab(rgb: [f32; 3]) -> [f32; 3] {
    const M: [[f32; 3]; 3] = [[0.636958, 0.144617, 0.168881], [0.2627, 0.677998, 0.059302], [0.0, 0.028073, 1.060985]];
    const WHITE: [f32; 3] = [0.95047, 1.0, 1.08883];
    let f = |c: usize| {
        let x = (0..3).map(|i| M[c][i] * rgb[i].max(0.0)).sum::<f32>() / WHITE[c];
        if x > 216.0 / 24389.0 { x.cbrt() } else { (24389.0 / 27.0 * x + 16.0) / 116.0 }
    };
    [116.0 * f(1) - 16.0, 500.0 * (f(0) - f(1)), 200.0 * (f(1) - f(2))]
}

/// The render's mean CIELAB in each cell of a 6 by 4 grid, the mean taken on the light.
fn grid(l: &Linear) -> Grid {
    std::array::from_fn(|cell| {
        let (i, j) = (cell % 6, cell / 6);
        let (w, h) = (l.width, l.height);
        let mut sum = [0.0f64; 3];
        let mut n = 0.0;
        for y in j * h / 4..(j + 1) * h / 4 {
            for x in i * w / 6..(i + 1) * w / 6 {
                let p = l.pixels[y * w + x];
                (0..3).for_each(|c| sum[c] += f64::from(p[c]));
                n += 1.0;
            }
        }
        lab(sum.map(|v| (v / n) as f32))
    })
}

fn apart(a: &Grid, b: &Grid) -> f32 {
    a.iter().zip(b).map(|(p, q)| (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f32>().sqrt()).sum::<f32>() / 24.0
}

/// The fixture's 1.6 sidecar beside a copy of its original, read through the migration.
fn migrated(roll: &Path, corpus: &str, name: &str, scratch: &Path) -> (std::path::PathBuf, PipelineSettings) {
    let original = scratch.join(name);
    std::fs::copy(roll.join(name), &original).unwrap();
    let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-settings/tests/corpus/19-plain").join(corpus);
    std::fs::copy(stored, scratch.join(format!("{name}.json"))).unwrap();
    let s = sidecar::read(&original, true).unwrap().settings;
    (original, s)
}

#[test]
fn a_photo_of_1_6_prints_on_its_faces_paper_near_its_frozen_1_6_render() {
    let check = "a_photo_of_1_6_prints_on_its_faces_paper_near_its_frozen_1_6_render";
    let Some(roll) = oni_fixtures::raw_dir(check) else { return };
    if !oni_fixtures::heavy(check) {
        return;
    }
    let scratch = oni_fixtures::scratch("sixteen-render");
    let device = Device::open().expect("a GPU");
    let engine = Engine::shared(&device);
    let mut e = engine.lock().unwrap();
    let cases = [
        ("347-DSC_6452.NEF.json", "DSC_6452.NEF", "oni-16-scanner", &SCANNER, 1.8),
        ("047-DSC_6438.NEF.json", "DSC_6438.NEF", "oni-16", &PRO, 3.0),
    ];
    for (corpus, name, paper, reference, x) in cases {
        let (original, s) = migrated(&roll, corpus, name, &scratch);
        assert_eq!((s.print_paper, s.legacy_print), (Some(PaperStock::of(paper)), None), "{name}");
        let negative = e.prepare(render::decode(&original, Reading::of(&s)).unwrap()).unwrap();
        let on_paper = apart(&grid(&e.render(&negative, &s, Some(1200)).unwrap()), reference);
        // Twin: the same photo on ONI Flat, the pure inversion, lies past the bound.
        let flat = PipelineSettings { print_paper: None, ..s };
        let on_flat = apart(&grid(&e.render(&negative, &flat, Some(1200)).unwrap()), reference);
        println!("{name}: ΔE76 to 1.6.0 on its paper {on_paper:.2}, on ONI Flat {on_flat:.2}");
        assert!(on_paper < x && on_flat > x, "{name}: {on_paper} on its paper, {on_flat} on ONI Flat, bound {x}");
    }
}
