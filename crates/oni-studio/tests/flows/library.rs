//! The library's flows: a folder of rolls laid in the gallery, each roll under its heading, a Prepare acting on the
//! roll of the photo shown alone.

use crate::common::{self, Root};
use std::path::PathBuf;

/// A roll of `n` frames in `folder` under the scans, prepared as a negative roll when `prepared`.
fn roll(root: &Root, folder: &str, n: usize, prepared: bool) -> Vec<PathBuf> {
    let at = root.scans().join(folder);
    std::fs::create_dir_all(&at).unwrap();
    let frames: Vec<PathBuf> = (0..n).map(|i| at.join(format!("F{i}.tif"))).collect();
    frames.iter().for_each(|f| oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8));
    if prepared {
        common::prepared(&frames);
    }
    frames
}

#[test]
fn a_folder_of_rolls_lays_each_roll_under_its_heading_and_prepares_the_photo_s_roll_alone() {
    let root = Root::new("rolls");
    let kept = roll(&root, "2024/Roll A", 2, true);
    let waiting = roll(&root, "2024/Roll B", 1, false);
    common::run(&root, &["wait 2000", "state rolls"], &[]);
    let rolls = root.state("rolls");
    let bands = rolls["bands"].as_array().unwrap_or_else(|| panic!("the folder of rolls is laid in bands: {rolls}\n{}", root.said())).clone();
    let mut titles: Vec<(String, String, usize)> = bands.iter().map(|b| (b["title"].as_str().unwrap().into(), b["trail"].as_str().unwrap().into(), b["photos"].as_array().unwrap().len())).collect();
    titles.sort();
    assert_eq!(titles, [("Roll A".into(), "2024".into(), 2), ("Roll B".into(), "2024".into(), 1)], "each roll under its heading");
    let order: Vec<String> = bands.iter().flat_map(|b| b["photos"].as_array().unwrap().iter().map(|p| format!("{}/{}", b["title"].as_str().unwrap(), p.as_str().unwrap()))).collect();
    let at = |name: &str| order.iter().position(|p| p == name).unwrap().to_string();

    let (a, b) = (format!("select {}", at("Roll A/F0.tif")), format!("select {}", at("Roll B/F0.tif")));
    let steps = ["wait 2000", &a, "wait 300", "state on-a", &b, "wait 300", "state on-b", "prepare digital", "wait 2500", "state prepared"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("on-b")["roll_waits"], true, "the roll of the photo shown waits on its Prepare");
    assert_eq!(root.state("on-a")["roll_waits"], false, "twin: a prepared roll's photo waits on none");
    let prepared = root.state("prepared");
    assert!(prepared["bands"].is_null(), "the Prepare opens its roll alone: {}", prepared["bands"]);
    assert_eq!(common::sidecar(&waiting[0]).mode, oni_settings::ConversionMode::Digital, "the photo's roll is prepared\n{}", root.said());
    assert!(kept.iter().all(|f| common::sidecar(f).mode == oni_settings::ConversionMode::Negative), "twin: the other roll is left as it was");
}

#[test]
fn the_library_s_rows_show_their_roll_and_their_reach_and_keep_their_folds_across_launches() {
    let root = Root::new("tree-states");
    roll(&root, "2024/Roll A", 1, true);
    let denied = root.scans().join("Denied");
    std::fs::create_dir_all(&denied).unwrap();
    std::fs::set_permissions(&denied, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    let steps = ["wait 2000", "state first", "nav-fold Scans", "wait 600", "nav-fold 2024", "wait 600", "state unfolded"];
    common::run(&root, &steps, &[]);
    common::run(&root, &["wait 2000", "wait 600", "state again"], &[]);
    std::fs::set_permissions(&denied, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let rows = |state: &str| root.state(state)["tree"]["rows"].as_array().cloned().unwrap_or_default();
    let row = |state: &str, name: &str| rows(state).into_iter().find(|r| r["name"] == name);
    let tree = root.state("unfolded")["tree"].clone();
    let roll_a = row("unfolded", "Roll A").unwrap_or_else(|| panic!("the roll's row shows once its folders unfold: {tree}\n{}", root.said()));
    assert_eq!(roll_a["roll"], "generic-color-negative", "a roll's row carries its canister: {roll_a}");
    assert!(row("unfolded", "2024").is_some_and(|r| r["roll"].is_null()), "twin: a folder of rolls is no roll: {tree}");
    assert_eq!(row("unfolded", "Denied").map(|r| r["away"].clone()), Some(serde_json::json!("Access denied")), "a folder refused says so: {tree}");
    assert!(row("first", "Roll A").is_none(), "twin: folded, the roll's row is not shown");
    assert!(row("again", "Roll A").is_some(), "the folds are kept for the next launch: {}", root.state("again")["tree"]);
}
