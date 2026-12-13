//! A contact sheet's photos open together, every one alike: Reset, a medal, Paste, a menu's choice and a double click
//! reach each frame, each on its own settings, and outside a sheet the open photo alone.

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

/// `frames` each written on its own exposure, in order.
fn exposed_apart(frames: &[PathBuf], values: &[f32]) {
    frames.iter().zip(values).for_each(|(f, v)| exposed(std::slice::from_ref(f), *v));
}

#[test]
fn a_paper_chosen_on_a_sheet_lays_on_every_frame_and_keeps_each_one_s_exposure() {
    let root = Root::new("sheet-paper");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    exposed_apart(&frames, &[0.3, -0.4, 0.5]);
    let paper = |f: &Path| common::sidecar(f).print_paper.map(|p| p.key().to_string());
    let rested = paper(&frames[2]);
    let steps = ["wait 2000", "select 0 1", "edit", "until shown 6000", "wait 800", "state sheet", "pick tone.paper kodak-endura-premier", "wait 600"];
    common::run(&root, &[&steps[..], &["back", "wait 1200"]].concat(), &[]);
    assert_eq!(root.state("sheet")["together"], true, "A and B open together: {}", root.said());
    let endura = Some("kodak-endura-premier".to_string());
    assert_eq!((paper(&frames[0]), paper(&frames[1])), (endura.clone(), endura), "both print on the paper chosen");
    let (a, b) = (exposure(&frames[0]), exposure(&frames[1]));
    assert!((a - 0.3).abs() < 1e-6 && (b + 0.4).abs() < 1e-6, "each keeps its own exposure: {a} {b}");
    // Twin: C, off the sheet, keeps its own paper, so the sheet's reach is what laid B's.
    assert_eq!(paper(&frames[2]), rested);
}

#[test]
fn a_double_click_on_a_sheet_rests_each_frame_on_its_own_rest() {
    use oni_settings::{ConversionMode, PipelineSettings};
    const CEILING: &str = "highlights.ceiling";
    let root = Root::new("sheet-rest");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let knob = oni_params::get(CEILING).and_then(|p| p.slider()).expect("a slider").knob;
    let rest = |s: &PipelineSettings| knob.get(&PipelineSettings::rest(s.mode, s.decoded_from_mosaic));
    // B a digital photo, on no roll: its Ceiling rests on a mosaic's, A's, a scanned negative's, on the bare film.
    let digital = PipelineSettings::rest(ConversionMode::Digital, false);
    let (a, b) = (common::sidecar(&frames[0]), knob.set(&digital, rest(&digital) - 0.3));
    let a = knob.set(&a, rest(&a) + 0.4);
    for (s, f) in [(&a, &frames[0]), (&b, &frames[1])] {
        oni_settings::sidecar::write(s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    assert!((rest(&a) - rest(&b)).abs() > 0.1, "the two rest apart: {} {}", rest(&a), rest(&b));
    // Photos of two kinds show both kinds' blocks: Highlight Detail lies at the panel's foot.
    let steps = ["wait 2000", "select 0 1", "edit", "until shown 6000", "tab roll", "fold Highlight Detail", "wait 800", "scroll blocks-Roll 4000", "wait 600"];
    let steps = [&steps[..], &["state sheet", "click track:highlights.ceiling 0.5 0.5 2", "wait 600"]].concat();
    common::run(&root, &[&steps[..], &["back", "wait 1200"]].concat(), &[]);
    assert_eq!(root.state("sheet")["together"], true, "A and B open together: {}", root.said());
    let ceiling = |f: &Path| common::kept(f, CEILING) as f32;
    assert!((ceiling(&frames[0]) - rest(&a)).abs() < 1e-5, "A on its own rest: {}\n{}", ceiling(&frames[0]), root.said());
    // Twin: the open photo's rest laid as one value would stand B on A's.
    assert!((ceiling(&frames[1]) - rest(&b)).abs() < 1e-5, "B on its own rest, not A's {}: {}", rest(&a), ceiling(&frames[1]));
}

#[test]
fn auto_white_on_a_sheet_lays_each_frame_its_own_reading() {
    // A and B prepared, `select` opened, Auto White Point pressed: each frame's White point after.
    let press = |name: &str, select: &str| -> Vec<f64> {
        let root = Root::new(name);
        let frames = common::roll(&root, &["A.tif", "B.tif"]);
        let steps = ["wait 2000", select, "edit", "until shown 6000", "tab colour", "wait 800", "auto lighting.auto-white", "wait 2500", "back", "wait 1200"];
        common::run(&root, &steps, &[]);
        frames.iter().map(|f| common::kept(f, "lighting.white")).collect()
    };
    let (sheet, alone) = (press("sheet-white", "select 0 1"), press("sheet-white-alone", "select 1"));
    assert!((sheet[1] - alone[1]).abs() < 1e-4, "B takes on the sheet the reading it takes alone: {sheet:?} {alone:?}");
    // Twin: A's reading laid on B would stand it apart from its own.
    assert!((sheet[0] - alone[1]).abs() > 1e-3, "{sheet:?} {alone:?}");
}
