//! A photo's whites by its own tails or by its reference's spans scaled onto its longest channel, each with its twin.

use oni_measure::span::{laid, over, roll_spans, whites, Method};
use oni_settings::axis::graduation;
use oni_settings::{ConversionMode, PipelineSettings};

const BLACK: [f32; 3] = [0.02, 0.05, 0.12];
const PRESET: [f32; 3] = [0.345, 0.364, 0.398];

#[test]
fn extremes_place_each_white_on_its_own_tail() {
    let tails = [0.40, 0.31, 0.50];
    assert_eq!(whites(Method::Extremes, BLACK, PRESET, tails), tails);
    // Twin: the preset's way moves the middle channel off its own tail.
    assert_ne!(whites(Method::Preset, BLACK, PRESET, tails)[1], tails[1]);
}

#[test]
fn the_preset_keeps_its_proportions_and_fits_the_longest_channel() {
    let tails = [0.20, 0.30, 0.45];
    let w = whites(Method::Preset, BLACK, PRESET, tails);
    let spans = [0, 1, 2].map(|c| w[c] - BLACK[c]);
    for c in 0..3 {
        assert!((spans[c] / spans[1] - PRESET[c] / PRESET[1]).abs() < 1e-5, "the proportions are the preset's");
        assert!(w[c] >= tails[c] - 1e-6, "no tail stands past its white");
    }
    let longest = (0..3).max_by(|&a, &b| ((tails[a] - BLACK[a]) / PRESET[a]).total_cmp(&((tails[b] - BLACK[b]) / PRESET[b]))).unwrap();
    assert!((w[longest] - tails[longest]).abs() < 1e-6, "the longest channel's white is its tail");
    // Twin: scaled onto the shortest channel, a tail ends up past its white.
    let shortest = (0..3).min_by(|&a, &b| ((tails[a] - BLACK[a]) / PRESET[a]).total_cmp(&((tails[b] - BLACK[b]) / PRESET[b]))).unwrap();
    let k = (tails[shortest] - BLACK[shortest]) / PRESET[shortest];
    assert!((0..3).any(|c| BLACK[c] + PRESET[c] * k < tails[c] - 1e-6));
}

#[test]
fn a_channel_that_falls_short_keeps_the_presets_place_not_its_own_tail() {
    // A dark night frame: green's tail stands at 40 % of its preset while red's and blue's stand higher.
    let tails = [0.20, 0.14, 0.25];
    let w = whites(Method::Preset, BLACK, PRESET, tails);
    assert!(w[1] > tails[1] + 0.05, "green is not stretched onto its short tail");
    // Twin: the extremes do stretch it there.
    assert_eq!(whites(Method::Extremes, BLACK, PRESET, tails)[1], tails[1]);
}

#[test]
fn a_tail_under_its_black_leaves_the_narrowest_window_and_none_passes_the_axis() {
    let flat = whites(Method::Extremes, BLACK, PRESET, [0.0; 3]);
    for c in 0..3 {
        assert!((flat[c] - BLACK[c] - 0.02).abs() < 1e-6);
    }
    assert!(whites(Method::Preset, BLACK, PRESET, [2.0; 3]).iter().all(|w| *w <= 1.0));
    // Twin: a tail well over its black is no narrowest window.
    assert!(whites(Method::Extremes, BLACK, PRESET, [0.5; 3])[0] - BLACK[0] > 0.3);
}

#[test]
fn laid_whites_stand_on_the_axis_and_leave_the_blacks() {
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let out = laid(&s, [0.4, 0.5, 0.6]);
    for (l, f) in [(&out.levels.red, 0.4), (&out.levels.green, 0.5), (&out.levels.blue, 0.6)] {
        assert!((l.white - graduation::value(f, ConversionMode::Negative)).abs() < 1e-5);
    }
    assert_eq!((out.levels.red.black, out.levels.green.black, out.levels.blue.black), (s.levels.red.black, s.levels.green.black, s.levels.blue.black));
    // Twin: the settings it came from are untouched.
    assert_ne!(s.levels.red.white, out.levels.red.white);
}

#[test]
fn a_rolls_spans_stand_where_most_of_its_photos_end_not_on_a_dark_one() {
    let blacks = [BLACK; 5];
    let tails = [[0.15, 0.12, 0.18], [0.35, 0.40, 0.42], [0.38, 0.41, 0.45], [0.36, 0.39, 0.44], [0.37, 0.42, 0.46]];
    let spans = roll_spans(Method::Extremes, &blacks, PRESET, &tails).unwrap();
    // The roll ends with its lights: the dark first photo leaves it unmoved, as the lights of the others stand.
    for c in 0..3 {
        assert!(spans[c] > tails[1][c] - BLACK[c] - 0.03, "channel {c}: {}", spans[c]);
    }
    // Twin: the darkest photo alone would give a far narrower roll.
    let dark = roll_spans(Method::Extremes, &blacks[..1], PRESET, &tails[..1]).unwrap();
    assert!(dark[1] < spans[1] - 0.15);
    // The preset's way keeps its proportions over the roll as it does over a photo.
    let p = roll_spans(Method::Preset, &blacks, PRESET, &tails).unwrap();
    assert!((p[0] / p[1] - PRESET[0] / PRESET[1]).abs() < 1e-5 && (p[2] / p[1] - PRESET[2] / PRESET[1]).abs() < 1e-5);
    assert_eq!(roll_spans(Method::Preset, &[], PRESET, &[]), None);
}

#[test]
fn a_photo_stands_that_far_over_its_own_black_and_never_past_the_axis() {
    let spans = [0.3, 0.3, 0.3];
    let own = over([0.1, 0.2, 0.7], spans);
    assert!((own[0] - 0.4).abs() < 1e-6 && own[2] == 1.0);
    // Twin: another black gives another white.
    assert_ne!(over([0.2, 0.2, 0.7], spans)[0], own[0]);
}
