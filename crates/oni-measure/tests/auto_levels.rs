//! The suggestion's threshold, the alignment, the placed handles, the two
//! steps on simulated densities, each with its twin.

use oni_core::balance::{self as core_balance, Suggestion};
use oni_measure::Histogram;
use oni_measure::auto_levels::*;
use oni_settings::axis::graduation;
use oni_settings::ConversionMode;

const NEG: ConversionMode = ConversionMode::Negative;

/// The share a synthetic histogram skips at each end; a reading of the app skips nothing.
const DEFAULT_THRESHOLD: f32 = 0.001;

fn block(from: usize, to: usize, strays: f32) -> Vec<f32> {
    let mut counts = vec![0.0f32; 1024];
    for c in &mut counts[from..=to] {
        *c = 100.0;
    }
    counts[0] += strays;
    counts[1023] += strays;
    counts
}

#[test]
fn the_threshold_skips_isolated_pixels_and_bites_when_raised() {
    let raw = suggest_counts(&block(300, 700, 1.0), 0.0).unwrap();
    assert_eq!((raw.black, raw.white), (0.0, 1.0), "zero threshold reaches the isolated pixels");
    let cleaned = suggest_counts(&block(300, 700, 1.0), DEFAULT_THRESHOLD).unwrap();
    let (eb, ew) = (300.0 / 1023.0, 700.0 / 1023.0);
    assert!((cleaned.black - eb).abs() < 0.01 && (cleaned.white - ew).abs() < 0.01);
    // Twin: at 5 % the threshold bites into the block.
    let biting = suggest_counts(&block(300, 700, 1.0), 0.05).unwrap();
    assert!(biting.black > eb && biting.white < ew);
    let weak: Vec<f32> = block(300, 700, 1.0).iter().map(|v| v * 0.01).collect();
    assert_eq!(suggest_counts(&weak, DEFAULT_THRESHOLD), Some(cleaned), "a channel less populated gives the same suggestion");
    assert_eq!(suggest_counts(&[], 0.0), None);
    assert_eq!(suggest_counts(&[0.0; 1024], 0.0), None);
    let mut spike = vec![0.0f32; 1024];
    spike[512] = 1000.0;
    assert_eq!(suggest_counts(&spike, 0.0), None, "a flat channel suggests no violent stretch");
    if let Some(d) = suggest_counts(&block(300, 700, 1.0), 0.9) {
        assert!(d.white > d.black);
    }
    for i in 0..=25 {
        let t = i as f32 * 0.002;
        if let Some(s) = suggest_counts(&block(200, 800, 1.0), t) {
            assert!(s.white > s.black && s.black >= 0.0 && s.white <= 1.0);
        }
    }
}

fn lobe(centre: i64, tail: Option<(usize, usize)>, tail_mass: f32) -> Vec<f32> {
    let spread = 60i64;
    let mut counts = vec![0.0f32; 1024];
    for bin in (centre - spread).max(0)..=(centre + spread).min(1023) {
        let d = (bin - centre) as f32 / spread as f32;
        counts[bin as usize] = (1.0 - d * d).max(0.0) * 1000.0;
    }
    for bin in (centre - spread * 3).max(0)..=(centre - spread * 2).max(0) {
        counts[bin as usize] += 300.0;
    }
    if let Some((a, b)) = tail {
        for c in &mut counts[a..=b] {
            *c += tail_mass;
        }
    }
    counts
}

fn scene(shifts: [i64; 3], tails: [Option<(usize, usize)>; 3], tail_mass: f32) -> Histogram {
    let ch: Vec<Vec<f32>> = (0..3).map(|c| lobe(500 - shifts[c], tails[c], tail_mass)).collect();
    Histogram { rgb: (0..1024).map(|i| [ch[0][i], ch[1][i], ch[2][i]]).collect(), luma: ch[1].clone(), ends: None }
}

#[test]
fn a_known_shift_comes_back_and_classic_moves_no_median_or_white() {
    let known = scene([80, 0, -50], [None; 3], 0.0);
    let placed = placement(&known, DEFAULT_THRESHOLD).unwrap();
    let anchor = suggest(&known, REFERENCE, DEFAULT_THRESHOLD).unwrap();
    let (er, eb) = (anchor.black - 80.0 / 1023.0, anchor.black + 50.0 / 1023.0);
    assert!((placed[0].black - er).abs() < 2e-3 && (placed[1].black - anchor.black).abs() < 1e-6 && (placed[2].black - eb).abs() < 2e-3);
    let spans: Vec<f32> = placed.iter().map(|p| p.white - p.black).collect();
    assert!(spans.iter().cloned().fold(f32::MIN, f32::max) - spans.iter().cloned().fold(f32::MAX, f32::min) < 1e-6);

    let cast = scene([40, 0, -20], [None, None, Some((700, 1000))], 12.0);
    let placed = placement(&cast, DEFAULT_THRESHOLD).unwrap();
    assert!(placed.iter().all(|p| p.mid == 0.5 && p.shadows == 0.25 && p.highlights == 0.75), "the two added points at rest");
    assert_eq!(placement(&Histogram::default(), 0.0), None);
    assert_eq!(median(&[0.0; 1024]), None);
}

#[test]
fn placing_writes_all_five_handles_on_the_mode_s_own_window() {
    let window = graduation::window(NEG);
    let whole = core_balance::placed(&Suggestion { mid: 0.62, ..Suggestion::ends(0.0, 1.0) }, NEG);
    assert!(whole.black == *window.start() && whole.white == *window.end() && whole.mid == 0.62);
    // Twin: written as measured, the black would sit at 0 and the white at 1.
    assert!(whole.black != 0.0 && whole.white != 1.0);
    let reset = core_balance::placed(&Suggestion::ends(0.05, 0.9), NEG);
    assert!(reset.mid == 0.5 && reset.shadows == 0.25 && reset.highlights == 0.75);
    let carried = core_balance::placed(&Suggestion { black: 0.05, white: 0.9, mid: 0.62, shadows: 0.37, highlights: 0.58 }, NEG);
    assert!(carried.shadows == 0.37 && carried.highlights == 0.58);
    let positive = core_balance::placed(&Suggestion::ends(0.0, 1.0), ConversionMode::Positive);
    let pw = graduation::window(ConversionMode::Positive);
    assert!(positive.black == *pw.start() && positive.white == *pw.end() && positive.black != whole.black);
}
