//! The editor's flow: a photo opened from the gallery renders, a slider moved is kept in its sidecar, undone and
//! redone, the next photo walked to, settings copied onto it and reset, and the gallery shown again.

use crate::common::{self, Root, number};
use serde_json::Value;

const EXPOSURE: &str = "lighting.exposure";

fn exposure(state: &Value) -> f64 {
    number(&state["values"][EXPOSURE])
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

    assert!((common::kept(&frames[0], EXPOSURE) - 0.5).abs() < 1e-6, "A's sidecar keeps the move");
    assert!((common::kept(&frames[1], EXPOSURE) - rest).abs() < 1e-6, "twin: B's sidecar holds no move");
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
    assert!((common::kept(&frames[0], EXPOSURE) - 0.75).abs() < 1e-6, "A keeps its move");
}

#[test]
fn an_open_photo_s_neighbours_are_decoded_ahead_into_the_disk_cache() {
    let root = Root::new("decode-ahead");
    let frames: Vec<_> = ["A", "B", "C", "D", "E", "F"].iter().map(|n| root.scans().join(format!("{n}.dng"))).collect();
    for f in &frames {
        oni_fixtures::dng::mosaic_dng(f);
    }
    common::prepared(&frames);
    common::run(&root, &["wait 1500", "edit", "until shown 8000", "wait 3000", "state open"], &[]);
    assert_eq!(root.state("open")["index"], 0);
    // The half-size decodes share one length; the open photo's whole decode, made for a view past its preview, another.
    let mut sizes = std::collections::HashMap::new();
    for e in std::fs::read_dir(root.caches().join("Decodes")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "decode")) {
        *sizes.entry(e.metadata().unwrap().len()).or_insert(0) += 1;
    }
    let halves = sizes.values().copied().max().unwrap_or(0);
    assert_eq!(halves, 3, "twin: the open photo alone, or the whole roll, when its two next are not the ones decoded ahead: {sizes:?}");
}

#[test]
fn walking_back_to_the_photo_left_decodes_nothing() {
    let root = Root::new("walk-back");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 1500", "edit", "wait 2500", "walk 1", "wait 2500", "state walked", "walk -1", "wait 2500", "state back"];
    common::run(&root, &steps, &[]);
    let decoded = |n: &str| number(&root.state(n)["decoded"]);
    assert_eq!(root.state("back")["index"], 0);
    assert!(decoded("walked") >= 2.0, "twin: each photo walked to is decoded once: {}", decoded("walked"));
    assert_eq!(decoded("back"), decoded("walked"), "the photo left is still on the GPU");
}
