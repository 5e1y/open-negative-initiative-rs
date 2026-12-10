//! Copy Settings…: the sheet asks which boxes a copy carries, remembers them and stops asking once told; the copy lies
//! on the system's board, so another launch pastes it.

use crate::common::{self, Root};

const EXPOSURE: &str = "lighting.exposure";
const VIGNETTE: &str = "effects.vignette";

fn value(state: &serde_json::Value, id: &str) -> f64 {
    state["values"][id].as_f64().unwrap_or(f64::NAN)
}

#[test]
fn the_copy_sheet_carries_the_boxes_ticked_and_stops_asking_once_told() {
    let root = Root::new("copy-sheet");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "set lighting.exposure 0.75",
        "set effects.vignette -1",
        "wait 800",
        "keys cmd-c",
        "wait 600",
        "state asked",
        "click copy-carry-vignette 0.5 0.5",
        "wait 300",
        "click copy-at-once 0.5 0.5",
        "wait 300",
        "click copy-commit 0.5 0.5",
        "wait 600",
        "state copied",
        "walk 1",
        "wait 2000",
        "keys cmd-v",
        "wait 1200",
        "state pasted",
        "keys cmd-c",
        "wait 600",
        "state again",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);
    let asked = root.state("asked");
    assert!(asked["copying"]["asked"].as_array().is_some_and(|r| r.iter().any(|r| r == "vignette")), "⌘C asks, the look's boxes ticked: {asked}");
    let copied = root.state("copied");
    assert!(copied["copying"]["asked"].is_null() && copied["copying"]["at_once"] == true, "the commit closes the sheet: {copied}");
    let pasted = root.state("pasted");
    assert_eq!(pasted["photo"], "B.tif");
    assert!((value(&pasted, EXPOSURE) - 0.75).abs() < 1e-6, "the box left ticked is carried: {}", pasted["values"]);
    assert!(value(&pasted, VIGNETTE).abs() < 1e-6, "twin: the box unticked is not: {}", pasted["values"]);
    assert!(root.state("again")["copying"]["asked"].is_null(), "told not to ask again, the next ⌘C copies at once");
    assert!((common::kept(&frames[0], VIGNETTE) + 1.0).abs() < 1e-6, "A keeps its vignette");
}

#[test]
fn a_copy_crosses_to_another_launch_through_the_system_board() {
    let root = Root::new("copy-board");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "edit", "wait 2500", "set lighting.exposure 0.75", "wait 800", "copy", "wait 300", "back", "wait 1200"], &[]);
    common::run(&root, &["wait 2000", "walk 1", "edit", "wait 2500", "state opened", "paste", "wait 1200", "back", "wait 1200"], &[]);
    assert_eq!(root.state("opened")["photo"], "B.tif");
    assert!((common::kept(&frames[1], EXPOSURE) - 0.75).abs() < 1e-6, "the second launch pastes the first one's copy");
    // Twin: a launch on another support folder reads another board, so it pastes nothing.
    let other = Root::new("copy-board-other");
    let theirs = common::roll(&other, &["C.tif"]);
    common::run(&other, &["wait 2000", "edit", "wait 2500", "paste", "wait 1200", "back", "wait 1200"], &[]);
    assert!((common::kept(&theirs[0], EXPOSURE) - 0.75).abs() > 1e-3, "no copy reaches another board");
}
