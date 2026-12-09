//! The editor's flow: a photo opened from the gallery renders, a slider moved is kept in its sidecar, undone and
//! redone, the next photo walked to, settings copied onto it and reset, and the gallery shown again.

use crate::common::{self, Root, number};
use serde_json::Value;

const EXPOSURE: &str = "lighting.exposure";

fn exposure(state: &Value) -> f64 {
    number(&state["values"][EXPOSURE])
}

fn on_disk(photo: &std::path::Path) -> f64 {
    let knob = oni_params::get(EXPOSURE).and_then(|p| p.slider()).expect("Exposure's slider").knob;
    knob.get(&common::sidecar(photo)) as f64
}

#[test]
fn a_photo_opens_edits_undoes_and_is_kept() {
    let root = Root::new("editing");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "state gallery",
        "edit",
        "wait 3000",
        "state opened",
        "set lighting.exposure 0.5",
        "wait 1500",
        "state set",
        "keys cmd-z",
        "wait 600",
        "state undone",
        "keys cmd-shift-z",
        "wait 600",
        "state redone",
        "walk 1",
        "wait 2500",
        "state walked",
        "back",
        "wait 1500",
        "state back",
    ];
    common::run(&root, &steps, &[]);

    let gallery = root.state("gallery");
    assert_eq!(gallery["editing"], false, "the studio opens on the gallery");
    assert_eq!(gallery["photos"], serde_json::json!(["A.tif", "B.tif", "C.tif"]));
    let opened = root.state("opened");
    assert_eq!((opened["editing"].clone(), opened["photo"].clone()), (Value::Bool(true), Value::from("A.tif")));
    assert!(number(&opened["renders"]) >= 1.0 && opened["shown"] == true, "the photo opened renders: {opened}");
    let rest = exposure(&opened);
    assert!((rest - 0.5).abs() > 1e-3, "twin: the photo opens off the value the hand lays");
    let set = root.state("set");
    assert!((exposure(&set) - 0.5).abs() < 1e-6 && set["can_undo"] == true, "Exposure laid: {}", set["values"][EXPOSURE]);
    assert!(number(&set["renders"]) > number(&opened["renders"]), "the move renders again");
    assert!((exposure(&root.state("undone")) - rest).abs() < 1e-6, "⌘Z takes the move back");
    assert!((exposure(&root.state("redone")) - 0.5).abs() < 1e-6, "⇧⌘Z lays it again");
    let walked = root.state("walked");
    assert_eq!(walked["photo"], "B.tif");
    assert!((exposure(&walked) - rest).abs() < 1e-6, "the next photo keeps its own value");
    assert_eq!(root.state("back")["editing"], false, "Back shows the gallery");

    assert!((on_disk(&frames[0]) - 0.5).abs() < 1e-6, "A's sidecar keeps the move");
    assert!((on_disk(&frames[1]) - rest).abs() < 1e-6, "twin: B's sidecar holds no move");
}

#[test]
fn settings_copied_land_on_the_next_photo_and_reset_takes_them_away() {
    let root = Root::new("pasting");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "set lighting.exposure 0.75",
        "wait 800",
        "copy",
        "walk 1",
        "wait 2000",
        "state before",
        "paste",
        "wait 1200",
        "state pasted",
        "reset",
        "wait 1200",
        "state reset",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let before = root.state("before");
    assert_eq!(before["photo"], "B.tif");
    assert!((exposure(&before) - 0.75).abs() > 1e-3, "twin: B opens on its own value");
    assert!((exposure(&root.state("pasted")) - 0.75).abs() < 1e-6, "the paste lays A's Exposure on B");
    assert!((exposure(&root.state("reset")) - exposure(&before)).abs() < 1e-6, "Reset lays B's rest again");
    assert!((on_disk(&frames[0]) - 0.75).abs() < 1e-6, "A keeps its move");
}
