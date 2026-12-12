//! What a veil holds back: no key under a sheet the menus count reaches a photo, Escape answering the sheet as its
//! cancel; the bar's history as dark as the menus' on Prepare's window step; a preset's refused write said on the line.

use crate::common::{self, Root};
use std::os::unix::fs::PermissionsExt;

/// The medal `name` wears in state `n`.
fn medal(root: &Root, n: &str, name: &str) -> String {
    root.state(n)["medals"][name].as_str().unwrap_or_default().to_string()
}

#[test]
fn keys_under_the_new_format_s_sheet_reach_no_photo_until_escape_reads_it() {
    let root = Root::new("veiled-format");
    common::roll(&root, &["A.tif", "B.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    std::fs::write(root.support().join("preferences.json"), "{}").unwrap();
    let steps = ["wait 1500", "state told", "stroke right", "stroke 2", "wait 400", "state keyed", "stroke escape", "wait 400", "state read", "stroke right", "wait 400", "state walked"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("told")["migration"]["sheet"], "upgraded", "the sheet stands over the gallery\n{}", root.said());
    let keyed = root.state("keyed");
    assert_eq!(keyed["index"], 0, "an arrow under the sheet moves nothing: {}", keyed["selected"]);
    assert_ne!(medal(&root, "keyed", "A.tif"), "Silver", "and a digit lays no medal behind it");
    assert!(root.state("read")["migration"]["sheet"].is_null(), "Escape reads the sheet, as GOT IT does");
    // Twin: the veil gone, the same arrow moves the selection.
    assert_eq!(root.state("walked")["index"], 1, "{}", root.said());
}

#[test]
fn keys_under_the_kept_edits_sheet_walk_to_no_photo_until_escape_keeps_them() {
    let root = Root::new("veiled-unsaved");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let scans = root.scans();
    let mut steps: Vec<&str> = vec!["wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.5", "wait 600", "walk 1", "until shown 4000"];
    steps.extend(["wait 300", "state asked", "stroke right", "wait 800", "state keyed", "stroke escape", "wait 400", "state kept", "stroke right", "wait 800", "state walked"]);
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();
    let asked = root.state("asked");
    assert_eq!((asked["index"].clone(), asked["unsaved"]["sheet"].clone()), (1.into(), true.into()), "leaving A asks\n{}", root.said());
    let keyed = root.state("keyed");
    assert_eq!(keyed["index"], 1, "an arrow under the sheet opens no photo behind it");
    assert_eq!(keyed["unsaved"]["kept"], serde_json::json!(["A.tif"]), "and keeps no other photo's edits");
    assert_eq!(root.state("kept")["unsaved"], serde_json::json!({ "sheet": false, "kept": ["A.tif"] }), "Escape keeps them for now");
    // Twin: the sheet answered, the same arrow walks on.
    assert_eq!(root.state("walked")["index"], 2, "{}", root.said());
}

#[test]
fn the_bar_s_undo_stays_dark_and_still_on_prepare_s_window_step() {
    let graded = |root: &Root| {
        for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
            oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.9 - 0.1 * i as f32);
        }
    };
    let root = Root::new("veiled-window-undo");
    graded(&root);
    let placing = ["wait 2000", "select 0", "medal 1", "wait 400", "prepare negative", "wait 800", "state window", "click undo 0.5 0.5", "wait 600", "live Undo", "state clicked"];
    common::run(&root, &placing, &[]);
    assert_eq!(root.state("window")["window_step"], true, "{}", root.said());
    let clicked = root.state("clicked");
    assert_eq!(medal(&root, "clicked", "A.tif"), "Gold", "a press on the bar's Undo takes nothing back behind the step");
    assert_eq!(clicked["live"], serde_json::json!([["Undo", false]]), "and ⌘Z stands as dark as the key");

    let free = Root::new("veiled-gallery-undo");
    graded(&free);
    common::run(&free, &["wait 2000", "select 0", "medal 1", "wait 400", "live Undo", "click undo 0.5 0.5", "wait 600", "state undone"], &[]);
    // Twin: in the gallery the same press takes the medal back.
    assert_ne!(medal(&free, "undone", "A.tif"), "Gold", "{}", free.said());
    assert_eq!(free.state("undone")["live"], serde_json::json!([["Undo", true]]));
}

#[test]
fn a_preset_s_duplicate_the_disk_refuses_is_said_on_the_status_line() {
    let saving = ["wait 2000", "edit", "until shown 4000", "set lighting.contrast 0.4", "preset-save", "wait 400", "keys enter", "wait 400"];
    let duplicating = ["wait 2000", "select 1", "edit", "until shown 4000", "click presets-tab 0.5 0.5", "wait 600", "context card 0", "wait 300", "context pick 2", "wait 400", "state duplicated"];
    let root = Root::new("veiled-preset-refused");
    common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &saving, &[]);
    let presets = root.support().join("Presets");
    std::fs::set_permissions(&presets, std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &duplicating, &[]);
    std::fs::set_permissions(&presets, std::fs::Permissions::from_mode(0o755)).unwrap();
    let refused = root.state("duplicated");
    assert_eq!(refused["presets"].as_array().map(Vec::len), Some(1), "no copy written\n{}", root.said());
    assert!(refused["said"].as_str().is_some_and(|w| !w.is_empty()), "the refusal is said on the line: {}", refused["said"]);
    assert!(refused["ask"].is_null(), "and no sheet asks for an OK: {}", refused["ask"]);

    let written = Root::new("veiled-preset-written");
    common::roll(&written, &["A.tif", "B.tif"]);
    common::run(&written, &saving, &[]);
    common::run(&written, &duplicating, &[]);
    // Twin: a copy the disk takes says nothing.
    let copied = written.state("duplicated");
    assert_eq!(copied["presets"].as_array().map(Vec::len), Some(2), "{}", written.said());
    assert!(copied["said"].is_null(), "nothing said: {}", copied["said"]);
}
