//! The decode's own checks: the conversion, the routes and the depth of each file kind.
use super::*;

mod cores;
mod frames;

/// Adobe's matrix for the Nikon Z f, as LibRaw holds it.
const Z_F: M3 = [
    [1.1607, -0.4491, -0.0977],
    [-0.4522, 1.246, 0.2304],
    [-0.0458, 0.1519, 0.7616],
];

fn neutral_xyz() -> [f64; 3] {
    white_xyz(Neutral::Negative)
}

fn converted_by(cam_xyz: &M3, stops: f64) -> Option<Conversion> {
    converted_on(cam_xyz, stops, Neutral::Negative)
}

/// What LibRaw hands out for a white `w` whose most sensitive channel reaches the white level.
fn rendered(conv: &Conversion, w: [f64; 3]) -> [f64; 3] {
    let n = apply(&Z_F, w);
    let hi = n.iter().cloned().fold(0.0, f64::max);
    let top = conv.mul.iter().cloned().fold(0.0, f32::max) as f64;
    let o = [0, 1, 2].map(|c| n[c] / hi * conv.mul[c] as f64 / top);
    let m = conv.matrix.map(|r| r.map(f64::from));
    apply(&m, o)
}

#[test]
fn the_5000_k_white_reads_neutral_at_the_baseline() {
    let conv = converted_by(&Z_F, DEFAULT_BASELINE_EV).unwrap();
    let level = DEFAULT_BASELINE_EV.exp2();
    let out = rendered(&conv, neutral_xyz());
    for v in out {
        assert!((v - level).abs() < 1e-5, "{out:?}");
    }
    // Twin: a D65 white, the balance of LibRaw's own pre_mul, comes out visibly blue.
    let d65 = rendered(&conv, xyz(D65_XY));
    assert!(d65[2] / d65[0] > 1.15, "{d65:?}");
}

#[test]
fn without_the_matrix_the_camera_s_channels_read_the_same_white_and_their_own_colours() {
    let conv = converted_by(&Z_F, DEFAULT_BASELINE_EV).unwrap();
    let raw = Conversion { matrix: unconverted(&conv.matrix), ..conv };
    let level = DEFAULT_BASELINE_EV.exp2();
    assert!(rendered(&raw, neutral_xyz()).iter().all(|v| (v - level).abs() < 1e-5), "the white reads (1, 1, 1) at the baseline");
    // A saturated colour lands on the camera's own channels, balanced on the white: no channel feeds another.
    let red = [0.4, 0.21, 0.02];
    let (n, w) = (apply(&Z_F, red), apply(&Z_F, neutral_xyz()));
    // The colour's most sensitive channel reaches the white level, as the white's does: each channel over the white's.
    let top = |v: [f64; 3]| v.iter().cloned().fold(0.0, f64::max);
    let own = rendered(&raw, red).map(|v| v / level);
    assert!((0..3).all(|c| (own[c] - n[c] / w[c] * top(w) / top(n)).abs() < 1e-5), "{own:?} against {n:?}");
    // Twin: through the matrix the same colour lands elsewhere.
    let through = rendered(&conv, red).map(|v| v / level);
    assert!((0..3).any(|c| (through[c] - own[c]).abs() > 0.05), "{through:?} {own:?}");
}

/// True when `w` has the chromaticity of a 5000 K Planckian radiator, (0.3451, 0.3516).
fn planckian_5000(w: [f64; 3]) -> bool {
    let (x, y) = (w[0] / w.iter().sum::<f64>(), w[1] / w.iter().sum::<f64>());
    (x - 0.3451).abs() < 2e-4 && (y - 0.3516).abs() < 2e-4
}

#[test]
fn the_neutral_is_the_planckian_5000_k() {
    assert!(planckian_5000(neutral_xyz()), "{:?}", neutral_xyz());
    // Twin: D50 sits 0.007 above the locus in y and must not pass.
    assert!(!planckian_5000(xyz((0.3457, 0.3585))));
}

#[test]
fn rec2020_and_bradford_land_whites_on_one() {
    let d65 = xyz(D65_XY);
    let to_2020 = rec2020_from_xyz();
    for v in apply(&to_2020, d65) {
        assert!((v - 1.0).abs() < 1e-9);
    }
    let adapted = apply(&bradford(neutral_xyz(), d65), neutral_xyz());
    for c in 0..3 {
        assert!((adapted[c] - d65[c]).abs() < 1e-9);
    }
    // Twin: without adaptation the 5000 K white is not grey in Rec. 2020.
    let raw = apply(&to_2020, neutral_xyz());
    assert!(raw[0] / raw[2] > 1.2, "{raw:?}");
}

#[test]
fn a_dng_tag_replaces_the_default() {
    assert_eq!(baseline(-999.0), DEFAULT_BASELINE_EV);
    assert_eq!(baseline(0.35), 0.35f32 as f64);
    // Twin: a tag of zero is a value, not an absence.
    assert_ne!(baseline(0.0), DEFAULT_BASELINE_EV);
}

#[test]
fn the_extension_counts_only_when_the_bytes_claim_nothing() {
    let dir = std::env::temp_dir().join(format!("oni-route-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let jpeg = dir.join("scan.NEF");
    std::fs::write(&jpeg, b"not a container").unwrap();
    assert_eq!(route(&jpeg), Branch::Mosaic, "unclaimed bytes fall back on a RAW extension");
    let plain = dir.join("scan.tif");
    std::fs::write(&plain, b"not a container").unwrap();
    assert_eq!(route(&plain), Branch::Plain);
    // Twin: a missing file with a RAW name still sorts as RAW, and fails at the decode.
    assert!(decodes_via_mosaic(&dir.join("absent.rw2")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_singular_matrix_is_refused() {
    assert!(converted_by(&[[0.0; 3]; 3], 0.0).is_none());
    // Twin: the Z f matrix is accepted.
    assert!(converted_by(&Z_F, 0.0).is_some());
}

/// True when `w` has the chromaticity of a 5500 K Planckian radiator, (0.3324, 0.3408).
fn planckian_5500(w: [f64; 3]) -> bool {
    let (x, y) = (w[0] / w.iter().sum::<f64>(), w[1] / w.iter().sum::<f64>());
    (x - 0.3324).abs() < 3e-4 && (y - 0.3408).abs() < 3e-4
}

#[test]
fn a_slide_is_balanced_on_the_planckian_5500_k_and_a_negative_on_5000_k() {
    assert!(planckian_5500(white_xyz(Neutral::Slide)), "{:?}", white_xyz(Neutral::Slide));
    assert_eq!(white_xyz(Neutral::Negative), neutral_xyz(), "a negative's neutral is untouched");
    let slide = converted_on(&Z_F, DEFAULT_BASELINE_EV, Neutral::Slide).unwrap();
    let level = DEFAULT_BASELINE_EV.exp2();
    let out = rendered(&slide, white_xyz(Neutral::Slide));
    assert!(out.iter().all(|v| (v - level).abs() < 1e-5), "the 5500 K white reads grey: {out:?}");
    // Twin: the 5000 K white is warm on a slide's decode, and the 5500 K one cool on a negative's.
    let warm = rendered(&slide, neutral_xyz());
    assert!(warm[0] / warm[2] > 1.05, "{warm:?}");
    let swift = converted_by(&Z_F, DEFAULT_BASELINE_EV).unwrap();
    let cool = rendered(&swift, white_xyz(Neutral::Slide));
    assert!(cool[2] / cool[0] > 1.05, "{cool:?}");
    assert!(!planckian_5500(neutral_xyz()));
}

/// A copy shorter than half the sensor waits for the `HALF` decode of its file under way, which serves it, rather than run
/// LibRaw beside it.
#[test]
fn a_shorter_copy_waits_for_the_half_decode_under_way() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = std::env::temp_dir().join(format!("oni-decode-half-flight-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.dng");
    oni_fixtures::dng::mosaic_dng(&path);
    let (None, Some(half)) = crate::keys(&path, 1.0, 40, Neutral::Negative) else { panic!("a copy of 40 is served by the half decode") };
    let flight = crate::cache::Flight::take(&half);
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let copy = std::thread::spawn({
        let (path, done) = (path.clone(), done.clone());
        move || {
            let (_, factor) = crate::decode_for(&path, 1.0, 40).expect("LibRaw");
            done.store(true, Ordering::Release);
            factor
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(!done.load(Ordering::Acquire), "twin: the copy ran LibRaw beside the half decode under way");
    drop(flight);
    assert_eq!(copy.join().unwrap(), 2, "the copy is read at half size once the half decode landed");
    let _ = std::fs::remove_dir_all(&dir);
}
