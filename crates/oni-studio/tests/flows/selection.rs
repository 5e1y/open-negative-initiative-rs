//! The flows on several photos and on the roll: two photos edited together, a photo moved to the ONI Trash and back,
//! the roll named and its body typed in the Info column, kept for the next launch.

use crate::common::{self, Root};

fn exposure(photo: &std::path::Path) -> f64 {
    oni_params::get("lighting.exposure").and_then(|p| p.slider()).unwrap().knob.get(&common::sidecar(photo)) as f64
}

#[test]
fn two_photos_edited_together_both_take_the_move() {
    let root = Root::new("together");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0 1", "edit", "wait 3000", "state together", "set lighting.exposure 0.45", "wait 1500", "back", "wait 1500"];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("together")["together"], true, "the selection is edited together");
    assert!((exposure(&frames[0]) - 0.45).abs() < 1e-6, "the open photo takes the move");
    assert!((exposure(&frames[1]) - 0.45).abs() < 1e-6, "the other selected photo takes it too");
    assert!((exposure(&frames[2]) - 0.45).abs() > 1e-3, "twin: the photo left out keeps its own");
}

#[test]
fn a_photo_goes_to_the_oni_trash_and_comes_back() {
    let root = Root::new("trash");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "select 1",
        "keys cmd-backspace",
        "wait 800",
        "state removed",
        "menu ToggleTrash",
        "wait 600",
        "state trash",
        "select 1",
        "keys cmd-shift-backspace",
        "wait 800",
        "menu ToggleTrash",
        "wait 600",
        "state restored",
    ];
    common::run(&root, &steps, &[]);

    let removed = root.state("removed");
    assert_eq!(removed["shown_photos"], serde_json::json!(["A.tif", "C.tif"]), "B leaves the gallery: {}", removed["shown_photos"]);
    assert!(frames[1].exists(), "its original stays where it is");
    let trash = root.state("trash");
    assert_eq!((trash["trash_open"].clone(), trash["shown_photos"].clone()), (true.into(), serde_json::json!(["B.tif"])), "the trash shows B alone");
    let restored = root.state("restored");
    assert_eq!(restored["shown_photos"], serde_json::json!(["A.tif", "B.tif", "C.tif"]), "Restore puts B back");
    assert!(common::loaded(&frames[1]).trashed_at.is_none(), "its sidecar no longer marks it");
}

#[test]
fn the_roll_is_named_and_its_body_kept() {
    let root = Root::new("info");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "state before", "info name Summer", "wait 400", "info body Nikon FM2", "wait 800", "state typed"];
    common::run(&root, &steps, &[]);
    common::run(&root, &["wait 2000", "select 1", "state again"], &[]);

    assert_ne!(root.state("before")["roll"]["name"], "Summer", "twin: the roll has another name at first");
    let typed = root.state("typed");
    assert_eq!((typed["roll"]["name"].clone(), typed["roll"]["body"].clone()), ("Summer".into(), "Nikon FM2".into()), "{}", typed["roll"]);
    let again = root.state("again");
    assert_eq!((again["roll"]["name"].clone(), again["roll"]["body"].clone()), ("Summer".into(), "Nikon FM2".into()), "kept for the next launch: {}", again["roll"]);
}
