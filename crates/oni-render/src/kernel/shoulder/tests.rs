use super::*;

/// Every amount on the track, a quarter apart, and every share from under 0 to past 1, a thousandth apart.
fn amounts() -> impl Iterator<Item = f32> {
    (-200..=200).map(|i| i as f32 * 0.25)
}

fn shares() -> Vec<f32> {
    (-250..=1500).map(|i| i as f32 * 1e-3).collect()
}

/// The least rise of `curve` over every share.
fn least_rise(curve: impl Fn(f32) -> f32) -> f32 {
    shares().windows(2).map(|w| (curve(w[1]) - curve(w[0])) / (w[1] - w[0])).fold(f32::INFINITY, f32::min)
}

/// The slope of `curve` at `x`, over the thousandth under it.
fn slope(curve: &dyn Fn(f32) -> f32, x: f32) -> f32 {
    (curve(x) - curve(x - 1e-3)) / 1e-3
}

/// The curve the slider first drew, the odds gained over the light tones, which comes up to its white in a hollow.
fn hollow(x: f32, g: f32) -> f32 {
    let m = g.abs() / SHOULDER_END;
    let (s, w) = if g >= 0.0 { (1.3 * m, 1.0 - 0.2 * m) } else { (-0.4 * m, 1.0) };
    let t = x.clamp(0.0, 1.0);
    let q = 1.0 + s * 6.75 * t * t * (1.0 - t);
    w * q * t / (w + (q - w) * t) + (x - t) * if x > 1.0 { w * w } else { 1.0 }
}

#[test]
fn every_amount_rises_with_every_share_past_both_ends() {
    let least = amounts().map(|g| least_rise(|x| shouldered(x, g))).fold(f32::INFINITY, f32::min);
    println!("least slope {least:.3}");
    assert!(least > 0.025, "{least}");
    // Twin: the right bend laid on a white of 0.6 folds the lights back under it.
    let folded = Bend { white: 0.6, ..SHOULDER_RIGHT };
    assert!(least_rise(|x| folded.at(x.clamp(0.0, 1.0)) + (x - 1.0).max(0.0)) < 0.0);
}

#[test]
fn at_rest_every_bit_stays_and_the_least_amount_moves_one() {
    let pixels = [[0.0, 0.5, 1.0, 1.0], [-0.3, 1.7, 0.123_456_7, 0.25], [f32::MIN_POSITIVE, 0.999_999, 1e-7, 0.0]];
    for p in pixels {
        assert_eq!(shoulder(p, &Shoulder::NONE).map(f32::to_bits), p.map(f32::to_bits));
    }
    // Twin: a hundredth of a notch moves the mids.
    let moved = shoulder(pixels[0], &Shoulder { amount: 0.01 });
    assert!(moved[1] != pixels[0][1] && moved[3] == pixels[0][3], "{moved:?}");
}

/// Whether `curve` lays the slider's sense at each amount: right of rest the lights over the shadows, the white on its own
/// and the top lying down; left of it the mids and lights under them, the white held to the bit and the top steeper.
fn in_its_sense(curve: &dyn Fn(f32, f32) -> f32) -> bool {
    [10.0f32, 25.0, 50.0].iter().all(|&g| {
        let white = 1.0 + (SHOULDER_RIGHT.white - 1.0) * g / SHOULDER_END;
        let lying = slope(&|x| curve(x, g), 1.0) < 1.0;
        let right = curve(0.5, g) > 0.5 && curve(0.6, g) > 0.6 && (curve(1.0, g) - white).abs() < 1e-6 && lying;
        let steeper = (curve(0.95, -g) - curve(0.8, -g)) / 0.15 > 1.0;
        let left = curve(0.5, -g) < 0.5 && curve(0.8, -g) < 0.8 && curve(1.0, -g) == 1.0 && steeper;
        // The shadows near as they were either way.
        let shadows = (curve(0.1, g) - 0.1).abs() < 0.01 && (curve(0.1, -g) - 0.1).abs() < 0.01;
        right && left && shadows
    })
}

#[test]
fn right_of_rest_the_lights_rise_and_the_white_lies_down_left_of_it_the_mids_darken_and_the_white_holds() {
    assert!(in_its_sense(&shouldered));
    // Twin: the sides turned round meet none of it.
    assert!(!in_its_sense(&|x, g| shouldered(x, -g)));
}

/// Whether `curve` comes up to its lowered white in a dome at every amount right of rest, its slope falling all the way
/// from seven tenths to the white, and under 0.05 there at the track's end.
fn domed(curve: &dyn Fn(f32, f32) -> f32) -> bool {
    let falling = |g: f32| (700..1000).all(|i| slope(&|x| curve(x, g), (i + 1) as f32 * 1e-3) <= slope(&|x| curve(x, g), i as f32 * 1e-3) + 1e-3);
    slope(&|x| curve(x, 50.0), 1.0) < 0.05 && [10.0f32, 25.0, 50.0].into_iter().all(falling)
}

#[test]
fn right_of_rest_the_lights_come_up_to_the_white_in_a_dome_and_lie_flat_there() {
    println!("slope at the white at +50: {:.3}", slope(&|x| shouldered(x, 50.0), 1.0));
    assert!(domed(&shouldered));
    // Twin: the curve first drawn, its slope rising again toward the white, comes up in a hollow.
    assert!(!domed(&hollow));
}

#[test]
fn the_curve_comes_out_of_rest_and_crosses_every_share_without_a_step() {
    // Near rest, the identity, either way.
    let off = |g: f32| shares().iter().map(|x| (shouldered(*x, g) - x).abs()).fold(0.0, f32::max);
    assert!(off(1e-3) < 1e-4 && off(-1e-3) < 1e-4, "{} {}", off(1e-3), off(-1e-3));
    // No step and no angle anywhere, the ends included: each slope within three hundredths of its neighbour's.
    for g in [-50.0f32, -25.0, 25.0, 50.0] {
        let slopes: Vec<f32> = shares().windows(2).map(|w| (shouldered(w[1], g) - shouldered(w[0], g)) / 1e-3).collect();
        let jump = slopes.windows(2).map(|s| (s[1] - s[0]).abs()).fold(0.0, f32::max);
        assert!(jump < 0.03, "{g}: {jump}");
    }
    // Twin: the curve held at its white past 1 at −50 turns an angle there.
    let held = |x: f32| shouldered(x.min(1.0), -50.0);
    let angle = ((held(1.001) - held(1.0)) - (held(1.0) - held(0.999))).abs() / 1e-3;
    assert!(angle > 0.1, "{angle}");
}

#[test]
fn each_bend_holds_what_it_is_drawn_on() {
    let r = |x: f32| SHOULDER_RIGHT.at(x);
    let l = |x: f32| SHOULDER_LEFT.at(x);
    // Right: its white 0.77 reached at 0.03, its slope peaking near 1.5 over the low lights.
    let peak = (100..500).map(|i| slope(&r, i as f32 * 1e-3)).fold(0.0, f32::max);
    assert!((r(1.0) - 0.77).abs() < 1e-6 && (slope(&r, 1.0) - 0.03).abs() < 2e-3 && (peak - 1.51).abs() < 0.02, "{peak}");
    // Left: the mids 0.12 and 0.15 under, the white held, reached at 0.4, the top steepened past 1.7.
    let steepest = (700..1000).map(|i| slope(&l, i as f32 * 1e-3)).fold(0.0, f32::max);
    assert!((l(0.5) - 0.38).abs() < 2e-3 && (l(0.7) - 0.55).abs() < 2e-3 && l(1.0) == 1.0, "{} {}", l(0.5), l(0.7));
    assert!((SHOULDER_LEFT.past() + 0.6).abs() < 1e-6 && steepest > 1.7, "{steepest}");
    // Both leave the black at slope 1 with no bend.
    assert!((r(0.001) - 0.001).abs() < 1e-7 && (l(0.001) - 0.001).abs() < 1e-7);
    // Twin: each side's facts read on the other's bend miss.
    assert!((l(1.0) - 0.77).abs() > 0.1 && (r(0.5) - 0.38).abs() > 0.1);
}
