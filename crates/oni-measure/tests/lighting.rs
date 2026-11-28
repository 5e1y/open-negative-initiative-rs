//! Auto Lighting on the graph: the White point laying a frame's lights on white, a speck alone never moving it, and the
//! Exposure printing its highlights where a printer prints them; each claim beside its twin.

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
    let source = scene(&mut graph, &[]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let rest = settings();
    let white = lighting::white_point(&mut r, copy, &rest).unwrap();
    let stops = lighting::exposure(&mut r, copy, &rest, white).unwrap();
    let at = |stops: f32| PipelineSettings { print: oni_settings::tone::Print { white_point: white, exposure: stops, ..rest.print }, ..rest.clone() };
    let printed = lighting::highlights(&mut r, copy, &at(stops)).unwrap();
    println!("Exposure {stops:+.2}: the highlights at {printed:.4}");
    assert!(stops.abs() < 3.9 && (printed - HIGHLIGHTS).abs() < 0.01, "{printed} at {stops}");
    // Twin: the same frame unexposed prints them elsewhere, so the landing is the Exposure's.
    let bare = lighting::highlights(&mut r, copy, &at(0.0)).unwrap();
    assert!((bare - HIGHLIGHTS).abs() > 0.02, "{bare}");
}
