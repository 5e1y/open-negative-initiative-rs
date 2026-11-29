//! Auto Lighting on the graph: the White point laying a frame's lights on white, a speck alone never moving it, the
//! Exposure lifting its highlights where a printer prints them and never lowering highlights that lie by its lights, all
//! read on one render of the frame; each claim beside its twin.

use oni_graph::{Graph, Source};
use oni_measure::lighting::{self, HIGHLIGHTS};
use oni_measure::reader::{Copy, Laying, Reader};
use oni_pipeline::Pipeline;
use oni_settings::PipelineSettings;
use oni_settings::levels::{Levels, LevelsSet};

const W: u32 = 96;
const H: u32 = 64;

fn graph(check: &str) -> Option<Graph> {
    if !oni_fixtures::heavy(check) {
        return None;
    }
    Graph::new().map_err(|e| println!("SKIPPED {check}: {e}")).ok()
}

/// A negative's scan, denser to the right, with `dense` laid as `(x, y, side)` squares of near-opaque film: a light
/// past the rest of the frame once inverted.
fn scene(graph: &mut Graph, dense: &[(u32, u32, u32)]) -> Source {
    let mut pixels = vec![[0.0f32; 4]; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            let v = 0.20 - 0.14 * x as f32 / W as f32;
            let mut p = [0.9 * v, v, 1.2 * v, 1.0];
            if dense.iter().any(|&(sx, sy, side)| (sx..sx + side).contains(&x) && (sy..sy + side).contains(&y)) {
                p = [0.003, 0.004, 0.005, 1.0];
            }
            pixels[(y * W + x) as usize] = p;
        }
    }
    graph.upload(W, H, &pixels).unwrap()
}

fn settings() -> PipelineSettings {
    let mut s = PipelineSettings::default();
    let window = Levels { black: 0.1, white: 2.3, mid: 0.5, ..Levels::default() };
    s.levels = LevelsSet { red: window, green: window, blue: window };
    s
}

fn white_on(graph: &mut Graph, pipeline: &mut Pipeline, dense: &[(u32, u32, u32)]) -> f32 {
    let source = scene(graph, dense);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph, pipeline, laying: Laying::Nothing };
    lighting::white_point(&mut r, copy, &settings()).expect("the frame reads")
}

#[test]
fn the_white_lays_the_frame_s_lights_on_white_and_a_speck_alone_never_moves_it() {
    let Some(mut graph) = graph("lighting::white") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let rest = settings();
    let white = lighting::white_point(&mut r, copy, &rest).unwrap();
    let placed = PipelineSettings { print: oni_settings::tone::Print { white_point: white, ..rest.print }, ..rest.clone() };
    let lit = lighting::lights(&mut r, copy, &placed).unwrap();
    println!("White point {white:+.3}: the lights at {lit:.4}");
    assert!((lit - 1.0).abs() < 0.02, "the lights land on white: {lit}");
    // Twin: at rest the same lights stand well under white, so the landing is the White point's.
    assert!(lighting::lights(&mut r, copy, &rest).unwrap() < 0.9);
    drop(r);

    let alone = white_on(&mut graph, &mut pipeline, &[(48, 30, 1)]);
    assert!((alone - white).abs() < 1e-3, "a speck alone leaves the white at {white}: {alone}");
    // Twin: a patch of the same film, three pixels a side, is a light, and the white comes down to it.
    let patch = white_on(&mut graph, &mut pipeline, &[(48, 30, 3)]);
    assert!(patch < white - 0.1, "the patch lowers the white from {white}: {patch}");
}

#[test]
fn the_exposure_prints_the_frame_s_highlights_where_a_printer_prints_them() {
    let Some(mut graph) = graph("lighting::exposure") else { return };
    let mut pipeline = Pipeline::new();
    // A lamp, four pixels a side, past the frame's own highlights.
    let source = scene(&mut graph, &[(48, 30, 4)]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let rest = settings();
    let (white, stops) = lighting::auto(&mut r, copy, &rest).unwrap();
    let at = |stops: f32| PipelineSettings { print: oni_settings::tone::Print { white_point: white, exposure: stops, ..rest.print }, ..rest.clone() };
    let printed = lighting::highlights(&mut r, copy, &at(stops)).unwrap();
    println!("Exposure {stops:+.2}: the highlights at {printed:.4}");
    assert!(stops > 0.0 && stops < 3.9 && (printed - HIGHLIGHTS).abs() < 0.01, "the solve lands where the render prints: {printed} at {stops}");
    // Twin: the same frame unexposed prints them elsewhere, so the landing is the Exposure's.
    let bare = lighting::highlights(&mut r, copy, &at(0.0)).unwrap();
    assert!((bare - HIGHLIGHTS).abs() > 0.02, "{bare}");
}

#[test]
fn highlights_lying_by_the_lights_keep_the_exposure_at_rest_where_lower_ones_are_lifted() {
    let Some(mut graph) = graph("lighting::bright") else { return };
    let mut pipeline = Pipeline::new();
    // A sky: an eighth of the frame as dense as the lights, so its highlights and its lights are one tone.
    let source = scene(&mut graph, &[(0, 0, 28)]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let rest = settings();
    let (white, stops) = lighting::auto(&mut r, copy, &rest).unwrap();
    let placed = PipelineSettings { print: oni_settings::tone::Print { white_point: white, ..rest.print }, ..rest.clone() };
    let printed = lighting::highlights(&mut r, copy, &placed).unwrap();
    println!("White point {white:+.3}: the highlights at {printed:.4}, Exposure {stops:+.2}");
    assert!(printed > HIGHLIGHTS && stops == 0.0, "highlights by the lights keep Exposure at rest: {printed}, {stops}");
    // Twins: lowering them onto `HIGHLIGHTS` through odds held at the white takes over half a stop off the whole frame,
    // and highlights under `HIGHLIGHTS` are lifted.
    let per_stop = lighting::per_stop(&placed);
    let odds = |u: f32| (u / (1.0 - u)).ln();
    let share = printed * (1.0 - white);
    assert!((odds(HIGHLIGHTS * (1.0 - white)) - odds(share)) / per_stop < -0.5, "{share} at {per_stop} a stop");
    assert!(lighting::lifted(0.6, white, per_stop) > 0.5);
}

#[test]
fn one_press_reads_the_frame_on_one_render() {
    let Some(mut graph) = graph("lighting::once") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let before = lighting::reads();
    lighting::auto(&mut r, copy, &settings()).unwrap();
    assert_eq!(lighting::reads() - before, 1, "Auto renders the frame once");
    // Twin: the white then the highlights apart render it twice, so the count sees every render.
    let before = lighting::reads();
    lighting::white_point(&mut r, copy, &settings()).unwrap();
    lighting::highlights(&mut r, copy, &settings()).unwrap();
    assert_eq!(lighting::reads() - before, 2);
}

#[test]
fn a_frame_kept_from_its_roll_s_reading_lands_where_a_reading_on_its_roll_does() {
    let Some(mut graph) = graph("lighting::kept") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[(48, 30, 4)]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    // Read before the roll, carried onto the roll's own gains and windows.
    let before = settings();
    let mut roll = settings();
    roll.gains.stops = [0.3, 0.0, -0.4];
    for (c, w) in [&mut roll.levels.red, &mut roll.levels.green, &mut roll.levels.blue].into_iter().enumerate() {
        (w.black, w.white) = (0.15 + 0.05 * c as f32, 2.0 + 0.1 * c as f32);
    }
    let kept = oni_measure::lighting_kept::kept(&mut r, copy, &before).unwrap();
    let reads = lighting::reads();
    let carried = oni_measure::lighting_kept::auto(&mut r, &kept, &roll).unwrap();
    assert_eq!(lighting::reads(), reads, "the frame kept is never rendered again");
    let read = lighting::auto(&mut r, copy, &roll).unwrap();
    println!("carried White point {:+.4} Exposure {:+.3}, read {:+.4} {:+.3}", carried.0, carried.1, read.0, read.1);
    assert!((carried.0 - read.0).abs() < 1e-3 && (carried.1 - read.1).abs() < 0.01, "{carried:?} {read:?}");
    // Twin: the shares kept read as they stood, not carried onto the roll, land elsewhere.
    let unmoved = oni_measure::lighting_kept::auto(&mut r, &kept, &before).unwrap();
    assert!((unmoved.0 - read.0).abs() > 0.01, "{unmoved:?} {read:?}");
}
