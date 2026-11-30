use super::*;
use crate::plain;
use std::path::PathBuf;

/// The synthetic charts of `fixtures/heif`: `chart.heic` coded by macOS in Display P3 on a grid,
/// `chart-macos.png` every second pixel of every second row of macOS's own decode of it.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/heif").join(name)
}

/// Display P3 code values to CIELAB under D65.
fn lab(rgb: [f32; 3]) -> [f64; 3] {
    let lin = rgb.map(|v| {
        let v = f64::from(v);
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let m = [[0.4865709, 0.2656677, 0.1982173], [0.2289746, 0.6917385, 0.0792869], [0.0, 0.0451134, 1.0439444]];
    let white = [0.95047, 1.0, 1.08883];
    let f = |t: f64| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let [x, y, z]: [f64; 3] = std::array::from_fn(|r| f((0..3).map(|c| m[r][c] * lin[c]).sum::<f64>() / white[r]));
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// CIEDE2000 between two CIELAB colours.
fn de2000(a: [f64; 3], b: [f64; 3]) -> f64 {
    use std::f64::consts::PI;
    let (c1, c2) = (a[1].hypot(a[2]), b[1].hypot(b[2]));
    let mean7 = ((c1 + c2) / 2.0).powi(7);
    let g = 0.5 * (1.0 - (mean7 / (mean7 + 25f64.powi(7))).sqrt());
    let (a1, a2) = ((1.0 + g) * a[1], (1.0 + g) * b[1]);
    let (c1, c2) = (a1.hypot(a[2]), a2.hypot(b[2]));
    let hue = |y: f64, x: f64| if x == 0.0 && y == 0.0 { 0.0 } else { y.atan2(x).rem_euclid(2.0 * PI) };
    let (h1, h2) = (hue(a[2], a1), hue(b[2], a2));
    let dl = b[0] - a[0];
    let dc = c2 - c1;
    let dh = if c1 * c2 == 0.0 { 0.0 } else if (h2 - h1).abs() <= PI { h2 - h1 } else if h2 <= h1 { h2 - h1 + 2.0 * PI } else { h2 - h1 - 2.0 * PI };
    let dhh = 2.0 * (c1 * c2).sqrt() * (dh / 2.0).sin();
    let l = (a[0] + b[0]) / 2.0;
    let c = (c1 + c2) / 2.0;
    let h = if c1 * c2 == 0.0 { h1 + h2 } else if (h1 - h2).abs() <= PI { (h1 + h2) / 2.0 } else if h1 + h2 < 2.0 * PI { (h1 + h2 + 2.0 * PI) / 2.0 } else { (h1 + h2 - 2.0 * PI) / 2.0 };
    let t = 1.0 - 0.17 * (h - PI / 6.0).cos() + 0.24 * (2.0 * h).cos() + 0.32 * (3.0 * h + PI / 30.0).cos() - 0.20 * (4.0 * h - 63.0 * PI / 180.0).cos();
    let sl = 1.0 + 0.015 * (l - 50.0).powi(2) / (20.0 + (l - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * c;
    let sh = 1.0 + 0.015 * c * t;
    let rc = 2.0 * (c.powi(7) / (c.powi(7) + 25f64.powi(7))).sqrt();
    let rt = -(PI / 3.0 * (-((h * 180.0 / PI - 275.0) / 25.0).powi(2)).exp()).sin() * rc;
    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhh / sh).powi(2) + rt * (dc / sc) * (dhh / sh)).sqrt()
}

/// The largest CIEDE2000 between `read`, each pixel laid by `laid`, and macOS's decode.
fn farthest_from_macos(read: &plain::Encoded, laid: impl Fn([f32; 4]) -> [f32; 3]) -> f64 {
    let reference = image::open(fixture("chart-macos.png")).unwrap().to_rgb8();
    reference
        .enumerate_pixels()
        .map(|(x, y, p)| {
            let ours = laid(read.pixels[(2 * y as usize) * read.width + 2 * x as usize]);
            de2000(lab(ours), lab(p.0.map(|v| f32::from(v) / 255.0)))
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_heic_reads_within_four_of_macos_in_its_own_display_p3() {
    let read = plain::read(&fixture("chart.heic"), None).expect("the chart reads");
    assert_eq!((read.width, read.height, read.full), (1024, 768, (1024, 768)));
    let profile = ColorProfile::new_from_slice(read.icc.as_deref().expect("its profile is kept")).unwrap();
    let p3 = ColorProfile::new_display_p3();
    assert!((profile.red_colorant.x - p3.red_colorant.x).abs() < 2e-3, "the profile is Display P3: {:?}", profile.red_colorant);
    assert!((profile.red_colorant.x - ColorProfile::new_srgb().red_colorant.x).abs() > 2e-2, "twin: sRGB's red is told apart");
    let farthest = farthest_from_macos(&read, |p| [p[0], p[1], p[2]]);
    assert!(farthest < 4.0, "ΔE2000 at most {farthest:.2} from macOS");
    // Twin: the same picture read on video's range, as a decoder blind to `full_range` would, is far off.
    let video = farthest_from_macos(&read, |p| [p[0], p[1], p[2]].map(|v| (16.0 + v * 219.0) / 255.0));
    assert!(video >= 4.0, "a video-range read is caught: {video:.2}");
}

#[test]
fn an_irot_heic_comes_out_upright() {
    let chart = plain::read(&fixture("chart.heic"), None).unwrap();
    let turned = plain::read(&fixture("turned.heic"), None).expect("the turned chart reads");
    assert_eq!((turned.width, turned.height), (768, 1024), "coded 1024 × 768, shown a quarter turn clockwise");
    assert_eq!(size(&fixture("turned.heic")), Some((768, 1024)));
    let gap = |at: &dyn Fn(usize, usize) -> (usize, usize)| {
        let mut sum = 0.0;
        for y in (0..turned.height).step_by(7) {
            for x in (0..turned.width).step_by(7) {
                let (cx, cy) = at(x, y);
                let (a, b) = (turned.pixels[y * turned.width + x], chart.pixels[cy * chart.width + cx]);
                sum += (0..3).map(|c| f64::from((a[c] - b[c]).abs())).sum::<f64>();
            }
        }
        sum / ((turned.height / 7 + 1) * (turned.width / 7 + 1) * 3) as f64
    };
    let clockwise = gap(&|x, y| (y, chart.height - 1 - x));
    assert!(clockwise < 0.02, "each pixel lies where the chart turned clockwise puts it: {clockwise:.4}");
    // Twin: the chart turned the other way is not what the decode shows.
    let counter = gap(&|x, y| (chart.width - 1 - y, x));
    assert!(counter > 0.1, "a turn the wrong way is caught: {counter:.4}");
}

#[test]
fn a_ten_bit_heic_keeps_its_ten_bits_and_its_nclx_names_its_profile() {
    let read = plain::read(&fixture("ten.heic"), None).expect("the 10-bit gradient reads");
    let row = &read.pixels[16 * read.width..17 * read.width];
    let levels = |scale: f32| row.iter().map(|p| (p[0] * scale).round() as u32).collect::<std::collections::BTreeSet<_>>().len();
    assert!(levels(1023.0) > 300, "{} levels of red along a 512-pixel ramp", levels(1023.0));
    // Twin: the same row held on 8 bits keeps at most 256.
    assert!(levels(255.0) <= 256);
    let bytes = std::fs::read(fixture("ten.heic")).unwrap();
    let red = |b: &[u8]| ColorProfile::new_from_slice(&declared(b).expect("the nclx names a profile")).unwrap().red_colorant.x;
    let srgb = ColorProfile::new_srgb().red_colorant.x;
    assert!((red(&bytes) - srgb).abs() < 2e-3 && read.icc.is_some(), "nclx 1/13 is sRGB");
    // Twin: the same box naming primaries 12 is Display P3.
    let at = bytes.windows(4).position(|w| w == b"nclx").unwrap() + 4;
    let mut p3 = bytes.clone();
    p3[at..at + 2].copy_from_slice(&12u16.to_be_bytes());
    assert!((red(&p3) - ColorProfile::new_display_p3().red_colorant.x).abs() < 2e-3);
}

#[test]
fn a_gain_map_is_left_aside_and_said() {
    let gained = plain::read(&fixture("gained.heic"), None).expect("its SDR picture reads");
    assert!(gained.gain_map && (gained.width, gained.height) == (1024, 768));
    // Twin: the chart carries none.
    assert!(!plain::read(&fixture("chart.heic"), None).unwrap().gain_map);
}

#[test]
fn a_cut_or_damaged_heic_fails_cleanly_and_a_reduction_keeps_its_side() {
    let dir = std::env::temp_dir().join(format!("oni-heif-cut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = std::fs::read(fixture("chart.heic")).unwrap();
    for share in [0.1, 0.3, 0.6, 0.9, 0.99] {
        let cut = dir.join(format!("cut-{share}.heic"));
        std::fs::write(&cut, &bytes[..(bytes.len() as f64 * share) as usize]).unwrap();
        assert!(plain::read(&cut, None).is_none(), "a file cut at {share} is refused");
    }
    for at in [0.3, 0.5, 0.7, 0.9] {
        let mut damaged = bytes.clone();
        let from = (damaged.len() as f64 * at) as usize;
        for (i, b) in damaged[from..(from + 512).min(bytes.len())].iter_mut().enumerate() {
            *b ^= 0x5a ^ i as u8;
        }
        let path = dir.join(format!("damaged-{at}.heic"));
        std::fs::write(&path, damaged).unwrap();
        // Refused, or read with wrong pixels: never a panic.
        let _ = plain::read(&path, Some(300.0));
    }
    // Twin: the whole file reads, and a reduction keeps the side asked.
    let small = plain::read(&fixture("chart.heic"), Some(300.0)).unwrap();
    assert_eq!((small.width, small.height, small.full), (300, 225, (1024, 768)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_heif_is_claimed_by_its_brands() {
    let dir = std::env::temp_dir().join(format!("oni-heif-brands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let named = |name: &str, head: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, head).unwrap();
        claims(&path)
    };
    assert!(named("a.heic", b"\0\0\0\x18ftypheic\0\0\0\0mif1heic"));
    assert!(named("a.hif", b"\0\0\0\x18ftypmif1\0\0\0\0mif1heix"));
    assert!(claims(&fixture("ten.heic")));
    // Twins: an AVIF, a CR3 and a JPEG are left to their own readers.
    assert!(!named("a.avif", b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf"));
    assert!(!named("b.heic", b"\0\0\0\x1cftypmif1\0\0\0\0mif1avifmiaf"));
    assert!(!named("a.cr3", b"\0\0\0\x18ftypcrx \0\0\0\x01crx isom"));
    assert!(!named("a.jpg", b"\xff\xd8\xff\xe0\0\x10JFIF\0"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cameras_hif_reads_as_its_heic_does() {
    let dir = std::env::temp_dir().join(format!("oni-hif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let hif = dir.join("IMG_0001.HIF");
    std::fs::copy(fixture("chart.heic"), &hif).unwrap();
    let (named, read) = (plain::read(&hif, None).expect("a .HIF reads"), plain::read(&fixture("chart.heic"), None).unwrap());
    assert!(crate::named_decodable(&hif) && claims(&hif));
    assert_eq!((named.width, named.height, named.pixels == read.pixels), (read.width, read.height, true));
    // Twin: a PNG named .HIF is not Heifer's.
    let png = dir.join("chart.HIF");
    std::fs::copy(fixture("chart-macos.png"), &png).unwrap();
    assert!(!claims(&png));
    std::fs::remove_dir_all(&dir).unwrap();
}
