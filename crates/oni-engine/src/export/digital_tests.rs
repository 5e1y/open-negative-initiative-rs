//! A lab's TIFF opened on the Digital film and exported untouched comes back as its file holds it, its colours read on
//! the working primaries and its white on a RAW's; the neutral film, its effects at none, the same to the bit, both of no
//! curve; on Portra 800, whose curve is a colour negative's, it does not.

use super::*;
use crate::render::{Decoded, Engine, Linear, Reading};
use oni_export::Format;
use oni_settings::{ConversionMode, VirtualStock};

const W: usize = 512;
const H: usize = 128;
/// Skin, sky, a red, a green, a blue, a yellow, a shadow and a near white, as a lab's 8-bit codes.
const PATCHES: [[u16; 3]; 8] =
    [[224, 172, 140], [96, 150, 210], [200, 30, 30], [40, 160, 60], [30, 40, 180], [240, 210, 40], [20, 24, 30], [250, 248, 245]];
const RED: usize = 2;

/// The file's 16-bit sRGB codes: a grey ramp from black to white over the top half, the patches side by side below.
fn codes() -> Vec<[u16; 3]> {
    (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            if y < H / 2 { [(x * 65_535 / (W - 1)) as u16; 3] } else { PATCHES[x * PATCHES.len() / W].map(|c| c * 257) }
        })
        .collect()
}

/// The places read: inside the ramp and each patch, clear of the edges the rest's sharpening and chroma denoise touch.
fn inner(x: usize, y: usize) -> bool {
    let patch = W / PATCHES.len();
    let (ramp, below) = ((16..H / 2 - 16).contains(&y), (H / 2 + 16..H - 16).contains(&y));
    (ramp && (16..W - 16).contains(&x)) || (below && (16..patch - 16).contains(&(x % patch)))
}

/// A lab's TIFF of `codes`, naming no profile so it reads as sRGB, in a folder of its own.
fn lab_tiff(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("oni-digital-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lab.tif");
    let flat: Vec<u16> = codes().concat();
    let mut encoder = tiff::encoder::TiffEncoder::new(std::fs::File::create(&file).unwrap()).unwrap();
    encoder.write_image::<tiff::encoder::colortype::RGB16>(W as u32, H as u32, &flat).unwrap();
    (dir, file)
}

/// The photo as it opens on `stock` on ONI Flat, the pure inversion, nothing else set.
fn opened(file: &Path, stock: VirtualStock) -> PipelineSettings {
    let rest = PipelineSettings::rest(ConversionMode::Digital, oni_decode::decodes_via_mosaic(file));
    let mut s = PipelineSettings { print_paper: None, ..rest }.picking(stock);
    // Colour sauce, Hue bands and the lifted blacks, which a digital photo rests on, are a look over what the file holds.
    (s.print.colour_sauce, s.print.hue_bands, s.print.black_lift) = (Some(0.0), Some(0.0), 0.0);
    s
}

/// `decoded` rendered on `settings` and exported in 16-bit sRGB: its codes.
fn exported(engine: &mut Engine, decoded: Decoded, settings: &PipelineSettings) -> Vec<u16> {
    let image = render_full(engine, decoded, settings).unwrap();
    let mut export = oni_export::Settings::default();
    export.set_format(Format::Tiff16);
    export.set_space(oni_colour::Space::Srgb);
    let oni_colour::Quantised::Sixteen(written) = oni_export::converted(&image, &export).unwrap().pixels else { panic!("a 16-bit export") };
    written
}

/// The largest gap, in 8-bit levels, between the file and its export.
fn gap(written: &[u16]) -> f64 {
    let codes = codes();
    let at = (0..W * H).filter(|i| inner(i % W, i / W)).flat_map(|i| (0..3).map(move |c| (i, c)));
    at.map(|(i, c)| (f64::from(written[i * 4 + c]) - f64::from(codes[i][c])).abs() / 257.0).fold(0.0, f64::max)
}

/// The Oklab chroma of 16-bit sRGB codes.
fn chroma(rgb: [f64; 3]) -> f64 {
    let lin = rgb.map(|v| {
        let v = v / 65_535.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let cone = |m: [f64; 3]| (m[0] * lin[0] + m[1] * lin[1] + m[2] * lin[2]).cbrt();
    let (l, m, s) = (cone([0.412_221_5, 0.536_332_5, 0.051_446]), cone([0.211_903_5, 0.680_699_5, 0.107_397]), cone([0.088_302_5, 0.281_718_8, 0.629_978_7]));
    let (a, b) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904 * l + 0.782_771_8 * m - 0.808_675_8 * s);
    a.hypot(b)
}

fn adapter() -> Option<Engine> {
    crate::render::Device::open().ok().map(|device| Engine::on(&device))
}

#[test]
fn a_lab_tiff_on_the_digital_film_exports_as_its_file_holds_it() {
    let Some(mut engine) = adapter() else {
        eprintln!("no adapter: the Digital film's round trip is not exercised");
        return;
    };
    let (dir, file) = lab_tiff("round-trip");
    let mut on = |stock: VirtualStock| {
        let settings = opened(&file, stock);
        gap(&exported(&mut engine, full_decode(&file, Reading::of(&settings)).unwrap(), &settings))
    };
    let digital = on(VirtualStock::of("digital"));
    // Twin: Portra 800 reads the scene through a colour negative's curve.
    let portra = on(VirtualStock::of("kodak-portra-800"));
    println!("the file against its export: {digital:.3} levels on Digital, {portra:.1} on Portra 800");
    assert!(digital < 0.5, "the Digital film moves the file by {digital:.3} levels");
    assert!(portra > 8.0, "the twin passes at {portra:.1} levels");
    // The neutral film, its effects and its colour laws at none, is Digital to the bit: no curve of its own, a paper's alone
    // laid over it; twin, its halation at its rest is seen.
    let mut written = |s: &PipelineSettings| exported(&mut engine, full_decode(&file, Reading::of(s)).unwrap(), s);
    let neutral = opened(&file, VirtualStock::NEUTRAL);
    let mut bare = neutral.clone();
    (bare.grain.amount, bare.halation.amount, bare.bloom.size) = (0.0, 0.0, 0.0);
    let (on_neutral, on_digital, glowing) = (written(&bare), written(&opened(&file, VirtualStock::of("digital"))), written(&neutral));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(on_neutral == on_digital, "the neutral film's export is Digital's");
    assert!(neutral.halation.amount > 0.0 && glowing != on_digital, "twin: its halation at rest moves it");
}

#[test]
fn a_digital_photo_s_red_keeps_its_saturation_on_the_working_primaries() {
    let Some(mut engine) = adapter() else {
        eprintln!("no adapter: a digital photo's primaries are not exercised");
        return;
    };
    let (dir, file) = lab_tiff("primaries");
    let settings = opened(&file, VirtualStock::of("digital"));
    assert!(Reading::of(&settings).primaries_converted && !settings.primaries_converted, "a digital photo reads on the working primaries");
    let mut red = |reading: Reading| {
        let written = exported(&mut engine, full_decode(&file, reading).unwrap(), &settings);
        let i = (H * 3 / 4) * W + RED * (W / PATCHES.len()) + W / PATCHES.len() / 2;
        chroma([0, 1, 2].map(|c| f64::from(written[i * 4 + c])))
    };
    let own = chroma(PATCHES[RED].map(|c| f64::from(c * 257)));
    let (read, held) = (red(Reading::of(&settings)), red(Reading { primaries_converted: false, ..Reading::of(&settings) }));
    println!("the red's chroma: {own:.4} in the file, {read:.4} exported, {held:.4} on its own primaries");
    let _ = std::fs::remove_dir_all(&dir);
    assert!((read / own - 1.0).abs() < 0.01, "the red's chroma moves from {own:.4} to {read:.4}");
    // Twin: its sRGB numbers taken for the working space's oversaturate it.
    assert!(held > own * 1.1, "the twin passes at {held:.4}");
}

#[test]
fn a_plain_file_s_white_lands_on_the_neutral_film_s_white_as_a_raw_s() {
    let Some(mut engine) = adapter() else {
        eprintln!("no adapter: a plain file's white is not exercised");
        return;
    };
    let side = 32;
    let mut white = |mosaic: bool, level: f32| {
        let linear = Linear { width: side, height: side, pixels: vec![[level, level, level, 1.0]; side * side] };
        let decoded = Decoded { linear, full_width: side as f64, undeclared: None, seed: [0, 0] };
        let settings = PipelineSettings { print_paper: None, ..PipelineSettings::rest(ConversionMode::Digital, mosaic) };
        f64::from(exported(&mut engine, decoded, &settings)[(side * side / 2 + side / 2) * 4 + 1]) / 257.0
    };
    let (raw, plain) = (white(true, oni_pipeline::film::saturation()), white(false, 1.0));
    // Twin: the plain file's white read on a RAW's scale lies under the film's white.
    let under = white(true, 1.0);
    println!("the white in 8-bit levels: {raw:.2} from a RAW, {plain:.2} from a plain file, {under:.2} on a RAW's scale");
    assert!((raw - plain).abs() < 0.5 && raw > 254.0, "a plain file's white lands at {plain:.2}, a RAW's at {raw:.2}");
    assert!(under < raw - 5.0, "the twin passes at {under:.2}");
}

/// A photo's film is laid round it in its export as on the screen: the file grows, the photo keeps every code.
#[test]
fn an_export_grows_by_the_film_and_keeps_every_code_of_the_photo() {
    let Some(mut engine) = adapter() else {
        eprintln!("no adapter: the film round an export is not exercised");
        return;
    };
    let (dir, file) = lab_tiff("edge");
    let bare = opened(&file, VirtualStock::of("digital"));
    let edged = PipelineSettings { film_edge: oni_settings::blocks::FilmEdge { film: true, white: true }, ..bare.clone() };
    let mut written = |s: &PipelineSettings| exported(&mut engine, crate::render::decode_full(&file, Reading::of(s)).unwrap(), s);
    let (alone, whole) = (written(&bare), written(&edged));
    let (w, h) = cropped_size((W as f64, H as f64), &edged);
    assert_eq!((w, h), crate::render::shown((W as f64, H as f64), &edged), "the screen's own size");
    let (w, h) = (w as usize, h as usize);
    assert_eq!(whole.len(), w * h * 4);
    assert!(w > W && h > H && whole[..3].iter().all(|c| *c > 65_500), "white to the corner: {:?}", &whole[..3]);
    let (left, top) = ((w - W) / 2, (h - H) / 2);
    let of = |x: usize, y: usize| whole[((top + y) * w + left + x) * 4..][..3].to_vec();
    let inside = || (0..W * H).map(|i| (i % W, i / W)).filter(|&(x, y)| (8..W - 8).contains(&x) && (8..H - 8).contains(&y));
    assert!(inside().all(|(x, y)| of(x, y) == alone[(y * W + x) * 4..][..3]));
    // Twin: read a pixel aside, the photo is another.
    assert!(!inside().all(|(x, y)| of(x + 1, y) == alone[(y * W + x) * 4..][..3]));
    let _ = std::fs::remove_dir_all(&dir);
}
