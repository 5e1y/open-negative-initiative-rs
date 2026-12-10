//! A slider's label and track name the colour the hand gets: each is measured through the kernel and read
//! off the registry the panel draws.

use oni_graph::{Graph, Rect};
use oni_params::readout::Axis;
use oni_params::Prefs;
use oni_pipeline::{Inputs, Pipeline, Request};
use oni_settings::axis::density_axis;
use oni_settings::levels::LevelsSet;
use oni_settings::tone::Print;
use oni_settings::{ConversionMode, PipelineSettings};

type V3 = [f32; 3];

/// Each gain row's hue and complement, as the panel names them.
const NAMES: [(&str, &str); 3] = [("Red", "Cyan"), ("Green", "Magenta"), ("Blue", "Yellow")];

fn param(id: &str) -> &'static oni_params::Param {
    oni_params::all().iter().find(|p| p.id == id).unwrap_or_else(|| panic!("no parameter {id}"))
}

/// The right-hand end `id`'s label names on a photo of `mode`, and whether the panel shows it there.
fn right_end(id: &str, mode: ConversionMode) -> (String, bool) {
    let (p, s) = (param(id), PipelineSettings { mode, ..PipelineSettings::default() });
    (p.label_on(&s).split(" ↔ ").nth(1).unwrap_or_default().to_string(), (p.shown)(&s, Prefs::default()))
}

/// A neutral 0.2 patch through each window's own arithmetic; `lit` keeps Lighting on.
fn render(g: &mut Graph, mode: ConversionMode, lit: bool, build: impl FnOnce(&mut PipelineSettings)) -> V3 {
    let mut s = PipelineSettings { mode, ..PipelineSettings::default() };
    s.levels = LevelsSet::neutral(mode, density_axis::base());
    build(&mut s);
    let mut m = s.per_pixel_only();
    m.print.bypassed = !lit;
    m.chroma_decompression = 1.0;
    m.roll_reference = None;
    let source = g.upload(2, 2, &[[0.2, 0.2, 0.2, 1.0]; 4]).expect("the patch uploads");
    let request = Request { region: Some(Rect { x: 0, y: 0, w: 1, h: 1 }), ..Request::default() };
    let (_, px) = Pipeline::new().render(g, &source, &m, &request, &Inputs::default(), None).expect("the patch renders");
    [px[0][0], px[0][1], px[0][2]]
}

/// How far the render stands towards a channel's complement, against the mean of the other two.
fn towards_complement(channel: usize, px: V3) -> f32 {
    let others: Vec<f32> = (0..3).filter(|&c| c != channel).map(|c| px[c]).collect();
    (others[0] + others[1]) / 2.0 - px[channel]
}

#[test]
fn each_gain_row_names_the_end_the_hand_reaches_in_both_senses() {
    let Ok(mut g) = Graph::new() else {
        println!("SKIPPED: no GPU");
        return;
    };
    let rows = ["filtration.red", "filtration.green", "filtration.blue"];
    for mode in [ConversionMode::Negative, ConversionMode::Positive] {
        let rest = render(&mut g, mode, false, |_| {});
        for (channel, (hue, complement)) in NAMES.iter().enumerate() {
            let moved = render(&mut g, mode, false, |s| s.gains.stops[channel] = 1.0);
            let gap = towards_complement(channel, moved) - towards_complement(channel, rest);
            let (right, shown) = right_end(rows[channel], mode);
            assert_eq!(shown, !mode.is_slide(), "{mode:?}: a negative's rows, a slide's cast");
            let reached = if gap > 0.0 { complement } else { hue };
            assert!(gap.abs() > 1e-4 && right == *reached, "{mode:?} {hue}: +1 stop moves {gap:+.5} towards the complement, the track ends on {right}");
        }
    }
    // A slide's temperature and tint, one unit along each knob's axis, reach their right ends.
    let rest = render(&mut g, ConversionMode::Positive, false, |_| {});
    let warm = render(&mut g, ConversionMode::Positive, false, |s| s.gains.stops = [1.0, 0.0, -1.0]);
    let tinted = render(&mut g, ConversionMode::Positive, false, |s| s.gains.stops = [-1.0 / 3.0, 2.0 / 3.0, -1.0 / 3.0]);
    let (amber, green) = (|p: V3| p[0] - p[2], |p: V3| p[1] - (p[0] + p[2]) / 2.0);
    let slide = |id| right_end(id, ConversionMode::Positive);
    assert_eq!(slide("filtration.temperature"), ((if amber(warm) > amber(rest) { "Amber" } else { "Blue" }).to_string(), true));
    assert_eq!(slide("filtration.tint"), ((if green(tinted) > green(rest) { "Green" } else { "Magenta" }).to_string(), true));
    assert!(!right_end("filtration.temperature", ConversionMode::Negative).1, "a negative shows its three rows alone");
    // Twin: every row's two ends swap with the sense, so a label read in the wrong mode names the opposite.
    assert!(rows.iter().all(|r| right_end(r, ConversionMode::Negative).0 != right_end(r, ConversionMode::Positive).0));
    let flat = render(&mut g, ConversionMode::Monochrome, false, |s| s.gains.stops[1] = 1.0);
    let grey = flat.iter().copied().fold(f32::MIN, f32::max) - flat.iter().copied().fold(f32::MAX, f32::min);
    assert!(grey < 1e-6, "the rows in monochrome land grey: {grey:.2e} of spread");
}

#[test]
fn temperature_and_tint_reach_the_colours_their_tracks_end_on() {
    let Ok(mut g) = Graph::new() else {
        println!("SKIPPED: no GPU");
        return;
    };
    // Warmth's track runs blue to yellow, Tint's green to magenta: the right end warm, then magenta.
    let axis = |id| param(id).slider().and_then(|k| k.axis);
    assert_eq!((axis("colour.temperature"), axis("colour.tint")), (Some(Axis::Warmth), Some(Axis::Tint)));
    let lay = |s: &mut PipelineSettings, axis: V3| {
        let now = s.print.filters();
        s.print.set_filters(std::array::from_fn(|c| now[c] + axis[c]));
    };
    let warmth = |v: V3| v[0] - v[2];
    let magenta = |v: V3| (v[0] + v[2]) / 2.0 - v[1];
    for mode in [ConversionMode::Negative, ConversionMode::Positive] {
        let rest = render(&mut g, mode, true, |_| {});
        let warmed = render(&mut g, mode, true, |s| lay(s, Print::TEMPERATURE_AXIS));
        let tinted = render(&mut g, mode, true, |s| lay(s, Print::TINT_AXIS));
        let (warm, tint) = (warmth(warmed) - warmth(rest), magenta(tinted) - magenta(rest));
        assert!(warm > 1e-3 && tint > 1e-3, "{mode:?}: Temperature right warms by {warm:.4}, Tint right adds magenta by {tint:.4}");
        // Twin: Temperature left cools.
        let cooled = render(&mut g, mode, true, |s| lay(s, Print::TEMPERATURE_AXIS.map(|a| -a)));
        assert!(warmth(cooled) < warmth(rest) - 1e-3, "{mode:?}: Temperature left does not cool");
    }
}
