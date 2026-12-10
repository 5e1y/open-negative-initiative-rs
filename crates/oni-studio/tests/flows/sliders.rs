//! The editor's hands: a slider's − and + keys, Lighting's Auto key, De-dust's corrections through a mirror, and the
//! trash pressed on the open photo.

use crate::common::{self, Root, number};

#[test]
fn a_slider_s_keys_step_three_shown_units_each_one_undo_step() {
    let root = Root::new("slider-keys");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "state rest",
        "click key-lighting.exposure-+ 0.5 0.5",
        "wait 400",
        "state up",
        "click key-lighting.exposure-+ 0.5 0.5",
        "wait 400",
        "state twice",
        "keys cmd-z",
        "wait 400",
        "state undone",
        "click key-lighting.exposure-− 0.5 0.5",
        "wait 400",
        "state down",
    ];
    common::run(&root, &steps, &[]);

    let exposure = |n: &str| number(&root.state(n)["values"]["lighting.exposure"]);
    let rest = exposure("rest");
    assert!((exposure("up") - rest - 0.03).abs() < 1e-4, "+ moves three hundredths of a stop: {} from {rest}", exposure("up"));
    assert!((exposure("twice") - rest - 0.06).abs() < 1e-4, "twin: a second press moves as much again");
    assert!((exposure("undone") - exposure("up")).abs() < 1e-6, "one ⌘Z takes back one press");
    assert!((exposure("down") - rest).abs() < 1e-4, "− moves the same way back");
}

#[test]
fn lighting_s_auto_key_lays_the_white_point_alone_in_one_undo_step() {
    let root = Root::new("auto-lighting");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "state opened",
        "set lighting.white 0.6",
        "set lighting.exposure 0.5",
        "wait 600",
        "state hand",
        "click auto-lighting.auto-white 0.5 0.5",
        "wait 2000",
        "state auto",
        "keys cmd-z",
        "wait 400",
        "state undone",
    ];
    common::run(&root, &steps, &[]);

    let value = |n: &str, id: &str| number(&root.state(n)["values"][id]);
    let white = |n: &str| value(n, "lighting.white");
    assert!((white("hand") - white("opened")).abs() > 1e-3, "twin: the hand moved the White point off the frame's own");
    assert!((white("auto") - white("hand")).abs() > 1e-3, "the press lays the frame's reading: {} from {}", white("auto"), white("hand"));
    assert!((value("auto", "lighting.exposure") - 0.5).abs() < 1e-6, "Exposure stays where the hand left it");
    assert!((white("undone") - white("hand")).abs() < 1e-6, "one ⌘Z takes the reading back");
}

#[test]
fn a_correction_stays_on_its_scan_point_through_a_mirror_and_one_taken_off_leaves_the_others() {
    let root = Root::new("dedust-mirror");
    let frames = common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "tab de-dust",
        "wait 600",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "stroke 0.6 0.6 0.7 0.65",
        "wait 800",
        "keys enter",
        "wait 600",
        "state painted",
        "menu Mirror",
        "wait 800",
        "state mirrored",
        "tab de-dust",
        "wait 600",
        "unlay 0",
        "wait 800",
        "keys enter",
        "wait 600",
        "back",
        "wait 1000",
    ];
    let laid = |photo: &std::path::Path| -> Vec<serde_json::Value> { common::sidecar(photo).corrections.iter().map(|c| serde_json::to_value(c).unwrap()).collect() };
    common::run(&root, &steps[..12], &[]);
    let painted = laid(&frames[0]);
    let reopened: Vec<&str> = ["wait 2000", "edit", "until shown 4000"].into_iter().chain(steps[12..].iter().copied()).collect();
    common::run(&root, &reopened, &[]);

    assert_eq!(painted.len(), 2, "two strokes, two corrections");
    assert_eq!(root.state("mirrored")["geometry"]["mirrored"], true, "twin: Mirror turns the frame");
    assert_eq!(laid(&frames[0]), painted[1..], "the first taken off, the second stays on the scan point it was laid on, the mirror moving none");
}

#[test]
fn the_trash_pressed_on_the_open_photo_opens_the_next() {
    let root = Root::new("trash-editor");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "edit", "until shown 4000", "state opened", "keys cmd-backspace", "wait 1200", "state trashed"];
    common::run(&root, &steps, &[]);

    let photo = |n: &str| root.state(n)["photo"].as_str().map(String::from).unwrap_or_default();
    assert!(photo("opened").ends_with("A.tif"), "twin: A is the photo open");
    let trashed = root.state("trashed");
    assert!(trashed["editing"] == true && photo("trashed").ends_with("B.tif"), "the editor hands over to B: {trashed}");
    assert_eq!(trashed["shown_photos"], serde_json::json!(["B.tif", "C.tif"]), "A leaves the roll");
    assert!(frames[0].exists(), "its original stays where it is");
}
