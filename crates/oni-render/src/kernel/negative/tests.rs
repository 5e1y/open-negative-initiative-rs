use super::*;

const COUPLERS: [V3; 3] = [[0.336, 0.353, 0.302], [0.154, 0.319, 0.353], [0.168, 0.226, 0.273]];

/// A smooth negative's three layers, each a toe, a straight line of its own slope and a shoulder, from −3 to 4 log.
fn sigmoid(e: f32, c: usize) -> f32 {
    let gamma = [0.55, 0.6, 0.7][c];
    let range = 2.6;
    range * 0.5 * (1.0 + (2.0 * gamma * (e - 0.6) / range).tanh()) + 0.005 * (e + 3.0)
}

static SMOOTH: std::sync::LazyLock<Development> = std::sync::LazyLock::new(|| {
    let (low, step) = (-3.0f32, 7.0 / (NEGATIVE_CURVE_NODES - 1) as f32);
    let normal: [V3; NEGATIVE_CURVE_NODES] = std::array::from_fn(|i| std::array::from_fn(|c| sigmoid(low + step * i as f32, c)));
    // The curve the couplers' pulled exposure develops on, so a grey develops on `normal`.
    let after = std::array::from_fn(|i| {
        std::array::from_fn(|c| {
            let x = low + step * i as f32;
            let (mut a, mut b) = (-12.0f32, 12.0f32);
            for _ in 0..60 {
                let e = 0.5 * (a + b);
                let pulled = e - (0..3).map(|d| sigmoid(e, d) * COUPLERS[d][c]).sum::<f32>();
                if pulled < x { a = e } else { b = e }
            }
            sigmoid(0.5 * (a + b), c)
        })
    });
    Development { normal, after, log_low: low, log_step: step, foot: [-10.0; 3], top: [10.0; 3], couplers: COUPLERS, share: 0.0 }
});

fn at_rest() -> Negative {
    Negative {
        gain: [1.0; 3],
        pedestal: 0.0,
        log_guard: 1e-12,
        black: [0.0; 3],
        sense: 1.0,
        development: &SMOOTH,
        scale: [1.0; 3],
        pivot: [0.0; 3],
        slope: [1.0; 3],
        shift: [0.0; 3],
        own_pivot: [0.0; 3],
        own_slope: [1.0; 3],
        own_shift: [0.0; 3],
        odds: 0.0,
        corners: Corners::NONE,
        spread: 1.0,
        mixer: None,
        curve: None,
        lightness: [0.0; LIGHTNESS_NODES],
        span: [2.0, 2.0, 2.2],
        origin: 0.0,
        points_black: [0.0; 3],
        points_white: [0.0; 3],
        zones: [0.0; 2],
        mids: [0.0; 3],
    }
}

#[test]
fn a_layers_exposure_reads_back_through_the_couplers() {
    let d = &*SMOOTH;
    for log in [[0.0, 0.0, 0.0], [-1.2, 0.4, 1.1], [2.0, -1.0, 0.3], [-1.5, 3.5, 0.0]] {
        let back = d.exposures(d.developed(log));
        assert!((0..3).all(|c| (back[c] - log[c]).abs() < 1e-3), "{log:?} {back:?}");
    }
    // Under the curve's first exposure no exposure develops: the fog.
    let under = d.developed([-5.0; 3]);
    assert!((0..3).all(|c| (under[c] - d.developed([-4.0; 3])[c]).abs() < 1e-6), "{under:?}");
    // A grey develops on the grey's own curve, the couplers' pull included.
    let grey = d.developed([0.4; 3]);
    assert!((0..3).all(|c| (grey[c] - sigmoid(0.4, c)).abs() < 2e-3), "{grey:?}");
    // Twin: read back without the couplers, a colour lands off its exposure.
    let plain = Development { couplers: [[0.0; 3]; 3], ..d.clone() };
    let off = plain.exposures(d.developed([-1.2, 0.4, 1.1]));
    assert!((0..3).any(|c| (off[c] - [-1.2, 0.4, 1.1][c]).abs() > 0.1), "{off:?}");
}

#[test]
fn at_rest_the_negative_reads_through_unmoved_and_a_stop_is_a_stop_of_exposure() {
    let k = at_rest();
    let density = [0.4, 1.1, 0.8];
    assert_eq!(k.redeveloped(density), density, "no move develops nothing again");
    let up = Negative { shift: [std::f32::consts::LOG10_2; 3], ..k };
    let log = SMOOTH.exposures(density);
    let expected = SMOOTH.developed(log.map(|e| e + std::f32::consts::LOG10_2));
    let got = up.redeveloped(density);
    assert!((0..3).all(|c| (got[c] - expected[c]).abs() < 1e-4 && got[c] > density[c]), "{got:?} {expected:?}");
    // Twin: a stop laid on the density, as a print's time would, is not the film's stop.
    assert!((0..3).any(|c| (density[c] + 0.3 * [0.55, 0.6, 0.7][c] - got[c]).abs() > 5e-3), "{got:?}");
    // The pixel leaves on its own bare film: unmoved, it is the light through the frame's gain the window read.
    let read = Negative { gain: [2.0, 1.0, 0.5], pedestal: 0.01, black: [0.3, 0.2, 0.25], ..k };
    let s = [0.2, 0.05, 0.4, 1.0];
    let out = negative(s, &read);
    assert!((0..3).all(|c| (out[c] / ((s[c] + 0.01) * read.gain[c]) - 1.0).abs() < 1e-5), "{out:?}");
    // Twin: the density above the bare film coded alone reads the black's share lighter.
    let above = map(read.lit(s), |_, v| (-std::f32::consts::LOG2_10 * v).exp2());
    assert!((above[0] / out[0] - 10f32.powf(0.3)).abs() < 1e-3);
}

#[test]
fn a_channels_own_move_stays_on_its_layer_and_the_neutral_moves_pull_on_all() {
    let k = at_rest();
    let density = [0.4, 1.1, 0.8];
    let red = Negative { own_shift: [0.2, 0.0, 0.0], own_slope: [1.0, 1.0, 1.0], ..k }.redeveloped(density);
    assert!(red[0] > density[0] + 0.05 && (red[1] - density[1]).abs() < 1e-4 && (red[2] - density[2]).abs() < 1e-4, "{red:?}");
    let steeper = Negative { own_slope: [1.0, 1.5, 1.0], own_pivot: [0.3; 3], ..k }.redeveloped(density);
    assert!((steeper[0] - density[0]).abs() < 1e-4 && (steeper[1] - density[1]).abs() > 0.02, "{steeper:?}");
    // Twin: the same move laid before the couplers pull moves the other layers too.
    let pulled = Negative { shift: [0.2, 0.0, 0.0], ..k }.redeveloped(density);
    assert!((pulled[1] - density[1]).abs() > 0.01 && (pulled[2] - density[2]).abs() > 0.01, "{pulled:?}");
}

#[test]
fn every_move_keeps_the_negative_rising_and_finite_past_its_curves() {
    let k = at_rest();
    let moves = [
        Negative { shift: [1.2; 3], ..k },
        Negative { shift: [-1.2, -1.0, -1.4], ..k },
        Negative { slope: [2.0; 3], pivot: [0.2; 3], ..k },
        Negative { slope: [0.5, 0.6, 0.5], pivot: [0.2; 3], shift: [0.3, 0.0, -0.3], ..k },
        Negative { own_slope: [2.0, 1.0, 0.5], own_pivot: [0.2; 3], own_shift: [0.3, 0.0, -0.3], shift: [0.5; 3], ..k },
        Negative { points_black: [0.1; 3], points_white: [0.2; 3], zones: [0.25, -0.25], mids: [0.2, 0.0, -0.2], ..k },
    ];
    for (i, m) in moves.iter().enumerate() {
        let mut last = [f32::NEG_INFINITY; 3];
        for step in 0..=400 {
            let d = -2.0 + step as f32 * 0.025;
            let out = m.toned(m.redeveloped([d; 3]));
            assert!(out.iter().all(|v| v.is_finite()), "{i}: {d} {out:?}");
            assert!((0..3).all(|c| out[c] >= last[c] - 1e-5), "{i}: {d} {out:?} {last:?}");
            last = out;
        }
    }
    // Twin: a slope under none turns the negative over.
    let turned = Negative { slope: [-1.0; 3], ..k };
    assert!(turned.redeveloped([1.5; 3])[1] < turned.redeveloped([0.5; 3])[1]);
}

#[test]
fn a_positive_reads_its_light_and_its_tone_share_runs_from_its_densest() {
    let line = Development {
        normal: std::array::from_fn(|i| [i as f32 - 128.0; 3]),
        after: std::array::from_fn(|i| [i as f32 - 128.0; 3]),
        log_low: -128.0,
        log_step: 1.0,
        foot: [-127.0; 3],
        top: [127.0; 3],
        couplers: [[0.0; 3]; 3],
        share: 0.0,
    };
    let line: &'static Development = Box::leak(Box::new(line));
    let k = Negative { sense: -1.0, development: line, span: [-2.0; 3], origin: 1.0, shift: [0.3; 3], ..at_rest() };
    // A stop of light takes 0.3 off a slide's density.
    let lit = k.lit([10f32.powf(-1.0), 10f32.powf(-0.5), 1.0, 1.0]);
    assert!((0..3).all(|c| (lit[c] - ([1.0, 0.5, 0.0][c] - 0.3)).abs() < 1e-5), "{lit:?}");
    // Its black point darkens its densest film, where it prints black.
    let pointed = Negative { points_black: [0.1; 3], shift: [0.0; 3], ..k };
    // The photo's window, read on a density in the print's sense as `toned` reads it.
    let windowed = |n: &Negative, d: V3| n.pointed(d.map(|v| n.sense * v)).map(|v| n.sense * v);
    let dense = windowed(&pointed, [1.9; 3]);
    assert!(dense[0] > 1.9 + 0.1 && (windowed(&pointed, [0.0; 3])[0] - 0.0).abs() < 0.25, "{dense:?}");
    // Twin: read as a negative, the same point lifts its clear film instead.
    let negative = Negative { sense: 1.0, span: [2.0; 3], origin: 0.0, ..pointed };
    assert!(windowed(&negative, [0.0; 3])[0] < -0.1);
}

#[test]
fn the_tones_stretch_the_range_lay_the_zones_by_tone_and_hold_both_ends() {
    let k = Negative { span: [1.0, 1.2, 1.4], ..at_rest() };
    let ends = |p: &Negative| (p.toned([0.0; 3]), p.toned(p.span));
    // The points: a black point of 0.1 reads a tenth of the range as bare film, a white point the top tenth as the densest.
    let pointed = Negative { points_black: [0.1; 3], points_white: [0.1; 3], ..k };
    let at = pointed.pointed([0.1, 0.12, 0.14]);
    assert!(at.iter().all(|v| v.abs() < 1e-6), "the black point's density reads as bare film: {at:?}");
    let top = pointed.pointed([0.9, 1.08, 1.26]);
    assert!((0..3).all(|c| (top[c] - k.span[c]).abs() < 1e-5), "the white point's as the densest: {top:?}");
    // The zones: no density at the bare film or at the densest, Shadows lifting the lower range most, Highlights the upper.
    for zones in [[0.25, 0.0], [-0.25, 0.0], [0.0, 0.25], [0.0, -0.4]] {
        let z = Negative { zones, ..k };
        let (low, high) = ends(&z);
        assert!(low.iter().all(|v| v.abs() < 1e-7) && (0..3).all(|c| (high[c] - k.span[c]).abs() < 1e-6), "{zones:?}");
    }
    let shadows = Negative { zones: [0.25, 0.0], ..k };
    let lifted = |p: &Negative, u: f32| p.toned(k.span.map(|s| s * u))[0] / k.span[0] - u;
    assert!(lifted(&shadows, 0.25) > lifted(&shadows, 0.75) && lifted(&shadows, 0.25) > 0.1, "{}", lifted(&shadows, 0.25));
    let highlights = Negative { zones: [0.0, 0.25], ..k };
    assert!(lifted(&highlights, 0.75) > lifted(&highlights, 0.25) && lifted(&highlights, 0.75) > 0.1);
    // One density by the mean tone: a coloured amount moves on every channel by the same share of its range.
    let colour = shadows.toned([0.2, 0.36, 0.7]);
    let moved: V3 = map(colour, |c, v| v / k.span[c] - [0.2, 0.3, 0.5][c]);
    assert!((moved[0] - moved[2]).abs() < 1e-6 && moved[0] > 0.0, "{moved:?}");
    // The mids: a channel's own, ends held.
    let mids = Negative { mids: [0.2, 0.0, 0.0], ..k };
    let (low, high) = ends(&mids);
    assert!(low == [0.0; 3] && (high[0] - k.span[0]).abs() < 1e-6);
    let half = mids.toned(k.span.map(|s| s * 0.5));
    assert!((half[0] / k.span[0] - 0.7).abs() < 1e-6 && (half[1] / k.span[1] - 0.5).abs() < 1e-6, "{half:?}");
    // Twin: at rest nothing moves, to the bit.
    assert_eq!(k.toned([0.2, 0.36, 0.7]), [0.2, 0.36, 0.7]);
}

#[test]
fn saturation_spreads_the_scenes_chroma_about_its_neutral_and_holds_its_luminance() {
    let rest = at_rest();
    let log = [0.3, -0.2, -0.4];
    assert_eq!(rest.coloured(log), log);
    let spread = Negative { spread: 2.0, ..rest };
    let out = spread.coloured(log);
    let neutral = |v: V3| dot(v, LUMA);
    let chroma = |v: V3| map(v, |_, x| x - neutral(v));
    let (was, now) = (chroma(log), chroma(out));
    assert!((0..3).all(|c| (now[c] - 2.0 * was[c]).abs() < 1e-5), "{was:?} {now:?}");
    let luminance = |v: V3| dot(v.map(|x| 10f32.powf(x)), LUMA);
    assert!((luminance(out) / luminance(log) - 1.0).abs() < 1e-5, "{out:?}");
    // A grey takes none.
    assert_eq!(spread.coloured([0.4; 3]).map(|v| (v * 1e5).round()), [0.4f32 * 1e5; 3].map(f32::round));
    // Twin: the spread about the plain mean, not the luma's, leaves another chroma.
    let mean = (log[0] + log[1] + log[2]) / 3.0;
    let plain = log.map(|v| mean + 2.0 * (v - mean));
    assert!((0..3).any(|c| (chroma(plain)[c] - now[c]).abs() > 1e-2 || (plain[c] - out[c]).abs() > 1e-2));
}

#[test]
fn a_mixer_band_moves_its_own_hues_alone() {
    let rest = at_rest();
    let blue = Spectrogram { hue_low: [0.0; 4], hue_high: [0.0, 20.0, 0.0, 0.0], sat_low: [0.0; 4], sat_high: [0.0, 0.5, 0.0, 0.0], luma_low: [0.0; 4], luma_high: [0.0; 4] };
    let k = Negative { mixer: Some(blue), ..rest };
    // Red at 0°, far from Blue's 240°, keeps its exposures; blue moves.
    let red = [0.4, -0.2, -0.2];
    let blueish = [-0.3, -0.1, 0.5];
    assert!((0..3).all(|c| (k.coloured(red)[c] - red[c]).abs() < 1e-6), "{:?}", k.coloured(red));
    assert!((0..3).any(|c| (k.coloured(blueish)[c] - blueish[c]).abs() > 1e-2), "{:?}", k.coloured(blueish));
    // Twin: the same dose on Red's band moves red.
    let on_red = Negative { mixer: Some(Spectrogram { hue_low: [20.0, 0.0, 0.0, 0.0], sat_low: [0.5, 0.0, 0.0, 0.0], hue_high: [0.0; 4], sat_high: [0.0; 4], ..blue }), ..rest };
    assert!((0..3).any(|c| (on_red.coloured(red)[c] - red[c]).abs() > 1e-2));
}

#[test]
fn exposure_on_the_tone_share_holds_the_windows_ends_and_scales_each_ends_tones_about_it() {
    let k = at_rest();
    let span = k.span[0];
    for odds in [-2.0f32, -0.4, 0.4, 2.0] {
        let lit = Negative { odds, ..k };
        // The window's black and white stay, and past them nothing moves.
        for d in [-0.3, 0.0, span, span + 0.4] {
            assert_eq!(lit.exposed([d; 3])[0], d, "{odds}: {d}");
        }
        // By each end a gain about it: the black's tones by e^odds, the white's distances by its inverse.
        let by_black = |t: f32| lit.exposed([t * span; 3])[0] / (t * span);
        let by_white = |t: f32| (span - lit.exposed([(1.0 - t) * span; 3])[0]) / (t * span);
        for t in [1e-3f32, 1e-2] {
            assert!((by_black(t) / odds.exp() - 1.0).abs() < 2.5 * t * odds.abs().exp(), "{odds}, {t}: {}", by_black(t));
            assert!((by_white(t) * odds.exp() - 1.0).abs() < 2.5 * t * odds.abs().exp(), "{odds}, {t}: {}", by_white(t));
        }
        // The share's odds take the gain on every tone, and the tones keep their order.
        let mut last = f32::NEG_INFINITY;
        for i in 1..1000 {
            let u = i as f32 / 1000.0;
            let v = lit.exposed([u * span; 3])[0] / span;
            assert!(((v / (1.0 - v)).ln() - (u / (1.0 - u)).ln() - odds).abs() < 2e-3, "{odds}, {u}: {v}");
            assert!(v > last, "{odds}, {u}");
            last = v;
        }
    }
    // Twin: the same light laid in log exposure, as the film develops it, moves the window's white.
    let shot = Negative { shift: [0.3; 3], ..k };
    assert!(shot.redeveloped([span; 3])[0] > span + 0.05, "{:?}", shot.redeveloped([span; 3]));
    // A negative's tone share reads from its densest on a positive: its bare film's white stays there too.
    let positive = Negative { sense: -1.0, span: [-2.0; 3], origin: 1.0, odds: 0.4, ..k };
    assert_eq!(positive.exposed([0.0; 3])[0], 0.0);
    assert!(positive.exposed([-1.0; 3])[0] > -1.0, "{:?}", positive.exposed([-1.0; 3]));
}

/// The share's own development: its odds, its tables unread, its foot and shoulder a thousandth in from its ends.
static SHARE: std::sync::LazyLock<Development> = std::sync::LazyLock::new(|| {
    let none = [[0.0; 3]; NEGATIVE_CURVE_NODES];
    Development { normal: none, after: none, log_low: 0.0, log_step: 1.0, foot: [1e-3; 3], top: [1.0 - 1e-3; 3], couplers: [[0.0; 3]; 3], share: 2.1 }
});

#[test]
fn on_the_shares_development_every_move_holds_the_windows_ends_at_a_bounded_slope_and_turns_about_the_grey() {
    let grey = 0.4664f32;
    let on = |d: &'static Development, scale: f32| Negative {
        development: d,
        scale: [scale; 3],
        pivot: [((grey / (1.0 - grey)).ln() / d.share.max(1e-6)); 3],
        slope: [4f32.powf(0.5); 3],
        shift: [0.3; 3],
        own_shift: [0.2, 0.0, -0.2],
        ..at_rest()
    };
    let k = on(&SHARE, 1.0);
    let shares: Vec<f32> = (0..=200).map(|i| i as f32 / 200.0).collect();
    let lit = |k: &Negative, u: f32| k.redeveloped([u; 3]);
    for &u in &shares {
        let v = lit(&k, u);
        assert!(v.iter().all(|x| (0.0..=1.0).contains(x)), "{u}: {v:?}");
    }
    assert_eq!((lit(&k, 0.0), lit(&k, 1.0)), ([0.0; 3], [1.0; 3]), "the window's ends stay");
    assert_eq!((lit(&k, -0.1), lit(&k, 1.2)), ([-0.1; 3], [1.2; 3]), "past them, none");
    // At either end the moves leave at a bounded slope, so a grain there stays a grain.
    let end_slopes = |f: &dyn Fn(f32) -> f32| [(f(1e-3) - f(0.0)) / 1e-3, (f(1.0) - f(1.0 - 1e-3)) / 1e-3];
    let softer = Negative { slope: [0.5; 3], ..k };
    for n in [&k, &softer] {
        let ends = end_slopes(&|u| lit(n, u)[1]);
        assert!(ends.iter().all(|s| (0.1..10.0).contains(s)), "{ends:?}");
    }
    // Twin: a softer Contrast as a power of the odds leaves the ends without bound.
    let power = end_slopes(&|u: f32| if u <= 0.0 || u >= 1.0 { u } else { 1.0 / (1.0 + ((1.0 - u) / u).powf(0.5)) });
    assert!(power.iter().all(|s| *s > 10.0), "{power:?}");
    // Contrast alone turns about the grey: the grey stays, a share either side moves away from it.
    let turned = Negative { shift: [0.0; 3], own_shift: [0.0; 3], ..k };
    assert!((lit(&turned, grey)[1] - grey).abs() < 1e-5 && lit(&turned, 0.7)[1] > 0.7 && lit(&turned, 0.2)[1] < 0.2);
    // Twin: the same moves on a film's tables carry the shoulder's move past the window's white.
    let film = Negative { development: &SMOOTH, pivot: [0.6; 3], ..on(&SMOOTH, 1.0 / 2.6) };
    let past = shares.iter().map(|&u| lit(&film, u)[1]).fold(0.0f32, f32::max);
    assert!(past > 1.0, "{past}");
}

#[test]
fn exposure_holds_the_photos_own_white_point_and_no_tone_passes_it() {
    // White point at −50 %: the photo's white at half the roll's window; Exposure +2 stops on top.
    let k = Negative { span: [1.0; 3], points_white: [0.5; 3], odds: 2.0 * 0.62, ..at_rest() };
    let share = |d: V3| k.toned(k.redeveloped(k.pointed(d)))[1] / k.span[1];
    let tones: Vec<f32> = (0..=50).map(|i| share([i as f32 * 0.01; 3])).collect();
    println!("the photo's white {:.6}, the tones under it at most {:.6}", share([0.5; 3]), tones[..50].iter().copied().fold(0.0f32, f32::max));
    assert!((share([0.5; 3]) - 1.0).abs() < 1e-6, "the photo's white stays its white");
    assert!(tones[..50].iter().all(|u| *u < 1.0) && tones.windows(2).all(|w| w[1] > w[0]), "no tone under it passes it");
    // Twin: Exposure held at the roll's window, then the points, pushes a tone under the photo's white past it.
    let roll_first = |d: V3| (k.exposed(d)[1] / k.span[1]) / 0.5;
    assert!((0..50).any(|i| roll_first([i as f32 * 0.01; 3]) > 1.0));
}

#[test]
fn shadows_and_highlights_reach_the_middle_tones_monotone_their_ends_held() {
    use super::super::stage47::quartered;
    // A quarter of a travel moves the middle grey by a ninth of the window, either side, monotone to the rail's end.
    for travel in [-0.5f32, -0.25, 0.25, 0.5] {
        for high in [false, true] {
            assert!(quartered(0.0, travel, high).abs() < 1e-7 && (quartered(1.0, travel, high) - 1.0).abs() < 1e-6);
            let slopes: Vec<f32> = (0..1000).map(|i| (quartered((i + 1) as f32 / 1000.0, travel, high) - quartered(i as f32 / 1000.0, travel, high)) * 1000.0).collect();
            // Two passes at the rail's end steepen an end at most 1.9 times each, under the former passes' 4.
            assert!(slopes.iter().all(|s| *s > 0.0 && *s < 3.7), "{travel} {high}: {:?}", slopes.iter().copied().fold(0.0f32, f32::max));
        }
    }
    let (shadows, highlights) = (quartered(0.5, 0.25, false) - 0.5, quartered(0.5, 0.25, true) - 0.5);
    assert!(shadows > 0.1 && highlights > 0.1, "{shadows} {highlights}");
    // Each still leans its own way: Shadows lifts a dark tone more than a light one, Highlights the other way round.
    assert!(quartered(0.25, 0.25, false) - 0.25 > quartered(0.75, 0.25, false) - 0.75);
    assert!(quartered(0.75, 0.25, true) - 0.75 > quartered(0.25, 0.25, true) - 0.25);
    // Twin: the former passes, 4 p (1 − p)³ and 4 p³ (1 − p), moved the grey by 0.0625 only.
    let former = 0.25 * 4.0 * 0.5f32.powi(4);
    assert!(former < 0.07 && shadows > 1.5 * former);
}

#[test]
fn contrast_turns_the_filtered_share_so_a_grey_the_filters_balance_stays_grey() {
    let grey = 0.4664f32;
    let pivot = [((grey / (1.0 - grey)).ln() / SHARE.share); 3];
    let filtered = Negative { development: &SHARE, pivot, own_shift: [0.25, 0.0, -0.3], ..at_rest() };
    // Each channel's share the filters lay on 0.6, the neutral the photo's cast hides.
    let balanced = |c: usize| {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if filtered.redeveloped([mid; 3])[c] < 0.6 { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    };
    let cast: V3 = std::array::from_fn(balanced);
    let spread = |v: V3| v.iter().fold(0.0f32, |m, x| m.max(*x)) - v.iter().fold(1.0f32, |m, x| m.min(*x));
    for c in [-2.0f32, 2.0] {
        let k = Negative { slope: [4f32.powf(c); 3], ..filtered };
        let lit = k.redeveloped(cast);
        assert!(spread(lit) < 1e-4, "Contrast {c}: {lit:?}");
        // Twin: turned before the filters, the cast's shares part about the grey and the neutral takes a colour.
        let early = filtered.redeveloped(std::array::from_fn(|i| share::turned(cast[i], grey, 4f32.powf(c))));
        assert!(spread(early) > 0.02, "Contrast {c} turned first: {early:?}");
    }
}
