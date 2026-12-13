//! Photos open together holding values of their own: a slider reads Mixed with no knob, a drag moves each from its
//! own value, a typed value sets them all, a double click rests each on its own rest, and a choice held apart lights
//! none until a pick sets it on every photo.

use crate::common::{self, Root, number};
use oni_settings::SourceEncoding;
use std::path::{Path, PathBuf};

const EXPOSURE: &str = "lighting.exposure";
/// A and B opened together, the editor shown.
const TOGETHER: [&str; 5] = ["wait 2000", "select 0 1", "edit", "until shown 6000", "wait 800"];

fn write(frame: &Path, s: &oni_settings::PipelineSettings) {
    oni_settings::sidecar::write(s, frame, oni_settings::sidecar::WriteOptions::default()).unwrap();
}

/// A, B and C at 0.2, 0.5 and 0.2 stops of Exposure.
fn apart(root: &Root) -> Vec<PathBuf> {
    let frames = common::roll(root, &["A.tif", "B.tif", "C.tif"]);
    let knob = oni_params::get(EXPOSURE).and_then(|p| p.slider()).expect("a slider").knob;
    for (f, v) in frames.iter().zip([0.2, 0.5, 0.2]) {
        write(f, &knob.set(&common::sidecar(f), v));
    }
    frames
}

fn run(root: &Root, steps: &[&str]) {
    common::run(root, &[&TOGETHER[..], steps, &["back", "wait 1200"]].concat(), &[]);
}

fn mixed(state: &serde_json::Value, id: &str) -> bool {
    state["mixed"].as_array().is_some_and(|m| m.iter().any(|v| v == id))
}

#[test]
fn photos_apart_read_mixed_and_a_drag_moves_each_from_its_own_value() {
    let root = Root::new("mixed-drag");
    let frames = apart(&root);
    let slide = format!("slide {EXPOSURE} 40");
    run(&root, &["state apart", &slide, "wait 800", "state dragged", "back", "wait 1200", "select 2", "edit", "until shown 6000", "wait 800", "state alone"]);

    let (apart, dragged, alone) = (root.state("apart"), root.state("dragged"), root.state("alone"));
    assert_eq!(apart["values"][EXPOSURE], "mixed", "two photos apart read Mixed\n{}", root.said());
    assert!(mixed(&apart, EXPOSURE) && !mixed(&apart, "lighting.contrast"), "twin: a value both share is no mix: {}", apart["mixed"]);
    assert!(apart["values"]["lighting.contrast"].is_number());
    assert_eq!(dragged["values"][EXPOSURE], "mixed", "moved alike, they still stand apart");
    let (a, b) = (common::kept(&frames[0], EXPOSURE), common::kept(&frames[1], EXPOSURE));
    assert!(a - 0.2 > 0.05 && ((a - 0.2) - (b - 0.5)).abs() < 1e-3, "each moved as far from its own: {a} {b}");
    assert!((a - b).abs() > 0.2, "twin: neither took the other's value");
    assert!((number(&alone["values"][EXPOSURE]) - 0.2).abs() < 1e-6, "twin: one photo reads its number: {}", alone["values"][EXPOSURE]);
}

#[test]
fn a_typed_value_sets_every_photo_and_a_double_click_rests_each_on_its_own() {
    let root = Root::new("mixed-typed");
    let frames = apart(&root);
    let (typed, double) = (format!("value {EXPOSURE} 0.7"), format!("click track:{EXPOSURE} 0.5 0.5 2"));
    run(&root, &["state apart", &typed, "wait 600", "state typed", &double, "wait 600", "state rested"]);

    assert_eq!(root.state("apart")["values"][EXPOSURE], "mixed", "they stand apart before the number");
    assert!((number(&root.state("typed")["values"][EXPOSURE]) - 0.7).abs() < 1e-4, "both read 0.7\n{}", root.said());
    let p = oni_params::get(EXPOSURE).expect("Exposure");
    for f in &frames[..2] {
        let rest = p.rest(&common::sidecar(f), oni_core::auto::Modes::current()).expect("a rest");
        assert!((common::kept(f, EXPOSURE) - f64::from(rest)).abs() < 1e-6, "{} back on its rest", f.display());
        assert!((f64::from(rest) - 0.7).abs() > 0.1, "twin: the rest is not the number typed");
    }
    assert!((common::kept(&frames[2], EXPOSURE) - 0.2).abs() < 1e-6, "twin: C, left out, keeps its own");
}

#[test]
fn a_choice_held_apart_lights_none_and_a_pick_sets_every_photo() {
    let root = Root::new("mixed-choice");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    for (f, e) in frames.iter().zip([SourceEncoding::Linear, SourceEncoding::Srgb]) {
        oni_fixtures::tiff::plain_tiff(f, 96, 64, 1.0);
        write(f, &oni_settings::PipelineSettings { source_encoding: Some(e), ..common::sidecar(f) });
    }
    run(&root, &["tab roll", "fold Scan Profile", "wait 300", "state apart", "click choice-scan.encoding-linear 0.5 0.5", "wait 600", "state picked"]);

    let (apart, picked) = (root.state("apart"), root.state("picked"));
    assert!(apart["panel"].as_array().is_some_and(|p| p.iter().any(|v| v == "scan.encoding")), "the encoding is offered\n{}", root.said());
    assert!(mixed(&apart, "scan.encoding"), "the photos read on encodings apart light none: {}", apart["mixed"]);
    assert!(!mixed(&picked, "scan.encoding"), "twin: once picked they share it");
    for f in &frames {
        assert_eq!(common::sidecar(f).source_encoding, Some(SourceEncoding::Linear), "{} reads Linear", f.display());
    }
}
