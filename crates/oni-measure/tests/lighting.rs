//! Auto White Point on the graph: the Highlights laying a frame's lights on a paper's white, read before any Lighting, a
//! speck alone never moving it, read on one render of the frame or on the reading a roll's measure kept; each claim beside its twin.

use oni_graph::{Graph, Source};
use oni_measure::lighting;
use oni_measure::reader::{Copy, Laying, Reader};
use oni_pipeline::Pipeline;
use oni_render::HyperTone;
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
    let window = Levels { black: 0.1, white: 1.88, mid: 0.5, ..Levels::default() };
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
fn the_reading_lays_the_frame_s_lights_on_the_paper_s_white_and_a_speck_alone_never_moves_it() {
    let Some(mut graph) = graph("lighting::white") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let rest = settings();
    let white = lighting::white_point(&mut r, copy, &rest).unwrap();
    let lights = lighting::lights(&mut r, copy, &rest).unwrap();
    println!("Highlights {white:+.3}: the lights at {lights:.4}");
    // The frame darkens evenly, so its large lights, under their top, ask for nothing: its brightest alone are laid.
    let whole = oni_settings::tone::Print::QUARTER_RANGE.1;
    assert!((white - whole * HyperTone::taking(lights, lighting::PRINTED_WHITE)).abs() < 1e-5, "{white}");
    // Twin: aimed at the screen's white, the same lights ask for another.
    assert!((white - whole * HyperTone::taking(lights, 1.0)).abs() > 0.05);
    // Read before Lighting, whatever the hand laid there.
    let mut lit = rest.clone();
    (lit.print.exposure, lit.print.contrast, lit.print.highlights, lit.print.shadows) = (0.8, 0.3, -0.3, 0.2);
    assert_eq!(lighting::white_point(&mut r, copy, &lit), Some(white));
    assert!((lighting::lights(&mut r, copy, &lit).unwrap() - lights).abs() > 0.01, "twin: as shown, they move");
    drop(r);

    let alone = white_on(&mut graph, &mut pipeline, &[(48, 30, 1)]);
    assert!((alone - white).abs() < 1e-3, "a speck alone leaves the lights at {white}: {alone}");
    // Twin: a patch of the same film, three pixels a side, is a light, and Highlights comes down to it.
    let patch = white_on(&mut graph, &mut pipeline, &[(48, 30, 3)]);
    assert!(patch < white - 0.05, "the patch lowers Highlights from {white}: {patch}");
}

#[test]
fn one_press_reads_the_frame_on_one_render() {
    let Some(mut graph) = graph("lighting::once") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    let before = lighting::reads();
    lighting::white_point(&mut r, copy, &settings()).unwrap();
    assert_eq!(lighting::reads() - before, 1, "Auto renders the frame once");
    // Twin: the white then the lights apart render it twice, so the count sees every render.
    let before = lighting::reads();
    lighting::white_point(&mut r, copy, &settings()).unwrap();
    lighting::lights(&mut r, copy, &settings()).unwrap();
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
    let carried = oni_measure::lighting_kept::white_point(&mut r, &kept, &roll).unwrap();
    assert_eq!(lighting::reads(), reads, "the frame kept is never rendered again");
    let read = lighting::white_point(&mut r, copy, &roll).unwrap();
    println!("carried White point {carried:+.4}, read {read:+.4}");
    assert!((carried - read).abs() < 1e-3, "{carried} {read}");
    // Twin: the shares kept read as they stood, not carried onto the roll, land elsewhere.
    let unmoved = oni_measure::lighting_kept::white_point(&mut r, &kept, &before).unwrap();
    assert!((unmoved - read).abs() > 0.01, "{unmoved} {read}");
}

/// Auto White Point and Auto White Balance each read the frame before Lighting, never through the other: the white reads
/// no filter the balance lays, the balance no light the white lays. Twins: read through a White point or the filters, each moves.
#[test]
fn the_white_point_and_the_balance_never_read_each_other() {
    use oni_measure::filter_balance::{self, filtered, witness};
    let Some(mut graph) = graph("lighting::independent") else { return };
    let mut pipeline = Pipeline::new();
    let source = scene(&mut graph, &[(40, 20, 8)]);
    let copy = Copy { source: &source, full_width: None };
    let mut r = Reader { graph: &mut graph, pipeline: &mut pipeline, laying: Laying::Nothing };
    // A window wide enough that the patch lies short of the curve's end, where every filter shows the same light.
    let mut s = settings();
    for window in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue] {
        window.white = 2.3;
    }
    let mut balanced = s.clone();
    filtered(&mut balanced, [0.4, 0.0, -0.4]);
    let white = lighting::white_point(&mut r, copy, &s).expect("the frame reads");
    assert_eq!(lighting::white_point(&mut r, copy, &balanced), Some(white), "the white reads no filter of the balance");
    let (seen, filtered_seen) = (lighting::lights(&mut r, copy, &s).unwrap(), lighting::lights(&mut r, copy, &balanced).unwrap());
    assert!((seen - filtered_seen).abs() > 1e-3, "twin: the frame's lights as shown move with the filters: {seen} {filtered_seen}");

    let mut whitened = oni_core::auto::whitened(&s, -0.3);
    whitened.print.white_point = -0.3;
    let walk = oni_measure::key::filters(&mut r, copy, &s, witness).expect("the frame balances");
    assert_eq!(oni_measure::key::filters(&mut r, copy, &whitened, witness), Some(walk), "the balance reads no point of the white");
    let through = filter_balance::filters(false, |f| oni_measure::key::light(&mut r, copy, &whitened, f, witness)).unwrap();
    let bare = filter_balance::filters(false, |f| oni_measure::key::light(&mut r, copy, &s, f, witness)).unwrap();
    let gap = (0..3).map(|c| (through[c] - bare[c]).abs()).fold(0.0, f32::max);
    assert!(gap > 1e-4, "twin: walked on the frame as the white shows it, the balance moves: {through:?} {bare:?}");
}
