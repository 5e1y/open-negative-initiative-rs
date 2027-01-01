//! The paper's ends: whatever Lighting moves, the frame's pick prints where the rest lays it, the whites stay free, the
//! points move the ends, the print continuous and monotone; pure ends are Black lift's and White lift's at rest. Each
//! verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;
#[path = "paper/ends.rs"]
mod ends;

use ends::*;
use frames::*;
use oni_pipeline::{conversion, paper};
use oni_render::{Paper, Shown, Stage47, cpu};
use oni_settings::PipelineSettings;

#[test]
fn every_lighting_slider_keeps_the_pick_where_the_rest_prints_it() {
    // On the paper's own ends, where the pick prints its own black.
    for (label, s) in frames().map(|(label, s)| (label, own_ends(s))) {
        let rest = ended(&s, printed_on(&s, &conversion::stage47(&s))[0]);
        let mut lifted = 0;
        for (name, f) in SLIDERS {
            let t = moved(&s, f);
            let k = conversion::stage47(&t);
            let (now, before) = (ended(&s, printed_on(&s, &k)[0]), printed_on(&s, &unanchored(k))[0]);
            let (held, lift) = (worst(now, rest), worst(before, rest));
            println!("{label}, {name}: the pick {now:?} from {rest:?} (off {held:.1e}); unanchored {before:?} (off {lift:.1e})");
            assert!(held < 1e-6, "{label}, {name}: {now:?} {rest:?}");
            lifted += usize::from(lift > 1e-4);
        }
        // On the negative every move leaves the bare film at its fog; twin: an eighth of the enlarger's time lifts it,
        // unanchored, by a tenth of its light at least.
        let timed = |p: Paper| unanchored(Stage47 { shown: Shown::Paper(timed(&p, latitude_of(&s), -3.0)), ..conversion::stage47(&s) });
        let most = rest.iter().copied().fold(0.0f32, f32::max);
        assert!(lifted == 0 && worst(printed_on(&s, &timed(paper_of(&s)))[0], rest) > 0.1 * most, "{label}: {lifted} of {} moves lift the pick", SLIDERS.len());
    }
}

#[test]
fn contrast_holds_prepares_white_on_a_colour_negative() {
    let mut seen = 0;
    // A black and white film keeps its one curve, which Contrast develops again.
    for (label, s) in frames().into_iter().filter(|(label, _)| *label != "black and white") {
        let [_, rest_white, _] = printed_on(&s, &conversion::stage47(&s));
        for travel in [-0.3f32, 0.3] {
            let k = conversion::stage47(&moved(&s, |t| t.print.contrast = travel));
            let white = printed_on(&s, &k)[1];
            println!("{label}, Contrast {travel:+}: the densest read {white:?}, at rest {rest_white:?}");
            assert!(worst(white, rest_white) < 2e-5, "{label}, {travel}: {white:?} {rest_white:?}");
            // Twin: a tone at 95 % of the window, by the white, moves under the same Contrast.
            let near = scan_at(&s, s.levels.windows().map(|l| l.black + 0.95 * (l.white - l.black)));
            let (at_rest, lit) = (rgb(cpu::stage47(near, &conversion::stage47(&s))), rgb(cpu::stage47(near, &k)));
            assert!(worst(lit, at_rest) > 1e-3, "{label}, {travel}: {lit:?} {at_rest:?}");
            seen += 1;
        }
    }
    assert!(seen == 8, "{seen}");
}

/// The log exposure the window's span lays on `s`'s paper.
fn latitude_of(s: &PipelineSettings) -> f32 {
    paper::sheet(s.paper().expect("a paper")).expect("its look").latitude
}

/// `p` under the enlarger's light `stops` longer: every share read where the light that much stronger lays it.
fn timed(p: &Paper, latitude: f32, stops: f32) -> Paper {
    Paper { curve_low: p.curve_low + stops * std::f32::consts::LOG10_2 / latitude, ..*p }
}

#[test]
fn the_points_still_move_the_ends() {
    for (label, s) in frames() {
        let [rest_pick, rest_white, _] = printed_on(&s, &conversion::stage47(&s));
        for (name, black, white) in [("black point +0.05", 0.05f32, 0.0f32), ("black point -0.05", -0.05, 0.0), ("white point +0.05", 0.0, 0.05)] {
            let t = moved(&s, |u| (u.print.black_point, u.print.white_point) = (black, white));
            let k = conversion::stage47(&t);
            let [pick, densest, _] = printed_on(&s, &k);
            let (p, span) = (k.paper().unwrap(), span_of(&s));
            // The upper range under the white: Endura Premier prints black and white's 0.7 of the range on its white.
            let (high, rest_high) = (lit_shown(&s, &k, span.map(|a| a * 0.6)), lit_shown(&s, &conversion::stage47(&s), span.map(|a| a * 0.6)));
            let (sank, lightened) = (worst(pick, rest_pick), worst(high, rest_high));
            // The Frontier's pick lies at its fit's 0.9 Dmax, a density of 4.2: a move of its light is read on its own scale.
            let pick_scale = rest_pick.iter().copied().fold(0.0f32, f32::max);
            println!("{label}, {name}: the pick {pick:?} from {rest_pick:?}, the densest read {densest:?} from {rest_white:?}, 0.6 of the range {high:?} from {rest_high:?}");
            if black != 0.0 {
                // A black point crushes the deep shadows onto the print's black, never under it; a negative one lifts the pick.
                let near = |k: &Stage47| lit_shown(&s, k, span.map(|a| a * 0.05));
                let (deep, rest_deep) = (near(&k), near(&conversion::stage47(&s)));
                if black > 0.0 {
                    let held = (0..3).all(|c| deep[c] < rest_deep[c] && (pick[c] - rest_pick[c]).abs() < 1e-6);
                    assert!(worst(deep, rest_deep) > 0.01 * pick_scale && held, "{label}, {name}: {deep:?} {rest_deep:?}");
                } else {
                    assert!(sank > 0.01 * pick_scale && (0..3).all(|c| pick[c] > rest_pick[c]), "{label}, {name}");
                }
                // Twin: the pick anchored through the points stays where the rest prints it.
                let through = Paper { pick: p.printed(paper::shares_of(&t, &k, k.negative.unwrap().pointed([0.0; 3]))), ..p };
                let held = rgb(cpu::stage47(anchor_scans(&s)[0], &Stage47 { shown: Shown::Paper(through), ..k }));
                assert!(worst(held, rest_pick) < 1e-6, "{label}, {name}: {held:?}");
            } else {
                // A white point lightens the upper range toward the paper's white, the pick held.
                assert!(sank < 1e-6 && lightened > 1e-4 && (0..3).all(|c| high[c] > rest_high[c] && densest[c] >= rest_white[c]), "{label}, {name}");
            }
        }
    }
}

#[test]
fn the_print_is_continuous_and_monotone_from_past_the_pick_to_past_the_white() {
    let settings: [Move; 4] = [
        ("at rest", |_| {}),
        ("own ends", |s| (s.print.black_lift, s.print.white_lift) = s.paper().and_then(|p| p.rests()).unwrap().lifts()),
        ("Exposure +2", |s| s.print.exposure += 2.0),
        ("Exposure -1, Contrast +0.3, own ends", |s| {
            (s.print.exposure, s.print.contrast) = (s.print.exposure - 1.0, 0.3);
            (s.print.black_lift, s.print.white_lift) = s.paper().and_then(|p| p.rests()).unwrap().lifts();
        }),
    ];
    for (label, s) in frames() {
        for (name, f) in settings {
            let (k, span) = (conversion::stage47(&moved(&s, f)), span_of(&s));
            let print = |u: f32| lit_shown(&s, &k, span.map(|a| a * u));
            let (coarse, fine) = (steps(&print, 2000), steps(&print, 4000));
            let (falls_by, lowest) = (fall(&print, 4000), least(&print, 4000));
            println!("{label}, {name}: the largest step {coarse:.2e} over 2000 tones, {fine:.2e} over 4000; its largest fall {falls_by:.1e}, its least light {lowest:.1e}");
            assert!(fine < 0.6 * coarse, "{label}, {name}");
            // Monotone and at or above black on every paper and frame, to a few of f32's steps: a paper reading another
            // space takes two powers more.
            assert!(falls_by < 3e-6 && lowest >= 0.0, "{label}, {name}");
            // Twin: a jump of a tenth past the middle keeps its step whatever the sampling, so the check refuses it.
            let jump = |u: f32| print(u).map(|v| if u > 0.5 { v + 0.1 } else { v });
            assert!(steps(&jump, 4000) >= 0.6 * steps(&jump, 2000), "{label}, {name}");
            // Twin: a fall of a hundredth is refused.
            let dip = |u: f32| print(u).map(|v| if u > 0.5 { v - 0.01 } else { v });
            assert!(fall(&dip, 4000) > 1e-3, "{label}, {name}");
        }
    }
}

/// The tones of `print` across the negative's range and past both its ends, `n` of them.
fn tones(print: &dyn Fn(f32) -> [f32; 3], n: usize) -> Vec<[f32; 3]> {
    (0..=n).map(|i| print(-1.0 + 3.0 * i as f32 / n as f32)).collect()
}

/// The largest rise of `print` between two neighbours of `n` tones.
fn steps(print: &dyn Fn(f32) -> [f32; 3], n: usize) -> f32 {
    tones(print, n).windows(2).flat_map(|w| (0..3).map(move |c| w[1][c] - w[0][c])).fold(0.0, f32::max)
}

/// The largest fall of `print` between two neighbours of `n` tones.
fn fall(print: &dyn Fn(f32) -> [f32; 3], n: usize) -> f32 {
    tones(print, n).windows(2).flat_map(|w| (0..3).map(move |c| w[0][c] - w[1][c])).fold(0.0, f32::max)
}

/// The least light of `print` over `n` tones.
fn least(print: &dyn Fn(f32) -> [f32; 3], n: usize) -> f32 {
    tones(print, n).iter().flatten().copied().fold(f32::INFINITY, f32::min)
}



