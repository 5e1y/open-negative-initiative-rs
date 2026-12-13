//! A contact sheet's photos open together, every one alike: Reset, a medal and Paste reach each frame, and outside a
//! sheet the open photo alone.

use crate::common::{self, Root};
use oni_settings::Medal;
use std::path::{Path, PathBuf};

const EXPOSURE: &str = "lighting.exposure";

/// Exposure `value` written in each of `frames`' sidecars.
fn exposed(frames: &[PathBuf], value: f32) {
    let knob = oni_params::get(EXPOSURE).and_then(|p| p.slider()).expect("a slider").knob;
    for f in frames {
        oni_settings::sidecar::write(&knob.set(&common::sidecar(f), value), f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
}

fn exposure(frame: &Path) -> f64 {
    common::kept(frame, EXPOSURE)
}

/// A sheet of A, B and C opened, `gesture` laid, the editor left.
fn on_sheet(root: &Root, gesture: &str) {
    let steps = ["wait 2000", "select 0 1 2", "edit", "until shown 6000", "wait 800", "state sheet", gesture, "wait 600", "back", "wait 1200"];
    common::run(root, &steps, &[]);
    assert_eq!(root.state("sheet")["together"], true, "the three open together: {}", root.said());
}

/// D opened alone, `gesture` laid, the editor left.
fn alone(root: &Root, gesture: &str) {
    common::run(root, &["wait 2000", "select 3", "edit", "until shown 6000", "wait 800", gesture, "wait 600", "back", "wait 1200"], &[]);
}

#[test]
fn reset_on_a_sheet_brings_every_frame_to_rest_and_outside_one_the_open_photo_alone() {
    let root = Root::new("sheet-reset");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let rest = exposure(&frames[0]);
    // A rests, so a reset of it alone moves nothing the sheet could carry.
    exposed(&frames[1..], 0.6);
    on_sheet(&root, "menu ResetSettings");
    for f in &frames[1..3] {
        assert!((exposure(f) - rest).abs() < 1e-6, "{} back at rest: {}", f.display(), exposure(f));
    }
    exposed(&frames[2..3], 0.6);
    alone(&root, "menu ResetSettings");
    assert!((exposure(&frames[3]) - rest).abs() < 1e-6, "D, open alone, back at rest");
    // Twin: a reset reaching past the open photo would take C's exposure too.
    assert!((exposure(&frames[2]) - 0.6).abs() < 1e-6, "C keeps its own");
}

#[test]
fn a_medal_on_a_sheet_marks_every_frame_and_outside_one_the_open_photo_alone() {
    let root = Root::new("sheet-medal");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    on_sheet(&root, "menu Gold");
    let medal = |f: &Path| common::loaded(f).label;
    for f in &frames[..3] {
        assert_eq!(medal(f), Medal::Gold, "{} wears the medal", f.display());
    }
    alone(&root, "menu Silver");
    assert_eq!(medal(&frames[3]), Medal::Silver, "D, open alone, wears its own");
    // Twin: a medal reaching past the open photo would mark C too.
    assert_eq!(medal(&frames[2]), Medal::Gold, "C keeps its own");
}

#[test]
fn paste_on_a_sheet_lays_the_copy_on_every_frame_and_outside_one_on_the_open_photo_alone() {
    let root = Root::new("sheet-paste");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let rest = exposure(&frames[1]);
    // A already holds the copy's exposure, so a paste on it alone moves nothing the sheet could carry.
    exposed(&[frames[0].clone(), frames[3].clone()], 0.7);
    let steps = ["wait 2000", "select 3", "edit", "until shown 6000", "copy", "wait 300", "back", "wait 800", "select 2", "edit", "until shown 6000"];
    common::run(&root, &[&steps[..], &["keys cmd-v", "wait 600", "back", "wait 1200"]].concat(), &[]);
    assert!((exposure(&frames[2]) - 0.7).abs() < 1e-6, "C, open alone, takes the copy: {}", root.said());
    // Twin: a paste reaching past the open photo would lay it on B too.
    assert!((exposure(&frames[1]) - rest).abs() < 1e-6, "B keeps its own");
    on_sheet(&root, "keys cmd-v");
    assert!((exposure(&frames[1]) - 0.7).abs() < 1e-6, "B, on the sheet, takes the copy: {}", exposure(&frames[1]));
}
