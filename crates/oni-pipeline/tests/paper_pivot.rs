//! Lighting turns about the share the frame's paper prints a scene grey at, one constant a paper read on its baked
//! curves; with no paper, about the share the pure inversion shows it at, as before. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use frames::*;
use oni_pipeline::{conversion, paper};
use oni_render::cpu;
use oni_settings::{PaperStock, PipelineSettings};

fn on(paper: Option<PaperStock>) -> PipelineSettings {
    PipelineSettings { print_paper: paper, ..prepared_negative() }
}

#[test]
fn contrast_holds_the_share_the_paper_prints_a_scene_grey_at() {
    let code = 1.055 * 0.184f32.powf(1.0 / 2.4) - 0.055;
    let default = paper::printed_grey(PaperStock::ONI_DEFAULT).expect("ONI Default ships");
    println!("ONI Default prints a scene grey at the share {default:.4}; the pure inversion at {code:.4}");
    assert!((0.28..0.34).contains(&default), "{default}");
    // With no paper the pivot is the pure inversion's, to the bit.
    assert_eq!(paper::grey_share(&on(None)), code);
    assert_eq!(paper::grey_share(&on(Some(PaperStock::ONI_DEFAULT))), default);
    // Contrast +100 % on ONI Default leaves the pixel at that share where it prints.
    let s = on(Some(PaperStock::ONI_DEFAULT));
    let lit = PipelineSettings { print: oni_settings::tone::Print { contrast: 1.0, ..s.print }, ..s.clone() };
    let shown = |t: &PipelineSettings, d: [f32; 3]| cpu::stage47(scan_at(t, d), &conversion::stage47(t));
    let grey = paper::reference_grey(&s);
    let (rest, moved) = (shown(&s, grey), shown(&lit, grey));
    let held = (0..3).map(|c| (rest[c] - moved[c]).abs()).fold(0.0f32, f32::max);
    println!("the paper's grey under Contrast +100 %: {rest:?} then {moved:?}");
    assert!(held < 1e-4, "{held}");
    // Twin: the pure inversion's grey, the former pivot, moves under the same Contrast on the paper.
    let (bare, densest) = paper::film_ends(&s);
    let at = |u: f32| std::array::from_fn(|c| bare[c] + u * (densest[c] - bare[c]));
    let former = (0..3).map(|c| (shown(&s, at(code))[c] - shown(&lit, at(code))[c]).abs()).fold(0.0f32, f32::max);
    assert!(former > 1e-2, "{former}");
}
