//! Auto White Balance over the selection: its keys out of reach from the press to the landing wherever the editor
//! walks, and a landing another gesture's writes hold laid once they end, never dropped.

use crate::common::{self, Root};
use oni_settings::blocks::filter_balance::Auto;
use std::path::PathBuf;

/// `names` as graded negatives prepared on one roll, so each has a balance to read.
fn graded(root: &Root, names: &[&str]) -> Vec<PathBuf> {
    let frames: Vec<PathBuf> = names.iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 150, 100, 0.3 + 0.05 * i as f32);
    }
    common::prepared(&frames);
    frames
}

fn reading(root: &Root, n: &str) -> serde_json::Value {
    root.state(n)["reading"].clone()
}

#[test]
fn a_balance_over_the_selection_keeps_its_keys_out_of_reach_across_a_walk() {
    let root = Root::new("balance-walk");
    let frames = graded(&root, &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif", "F.tif", "G.tif", "H.tif"]);
    let steps = [
        // A card's pace from the opening, so the photos' first readings are still under way and the run makes those left
        // itself, well past the walk.
        "wait 2000", "slow-drive 300", "select 0 1 2 3 4 5 6", "edit", "until shown 20000", "state before",
        "balance neutral", "walk 1", "state walked", "balance warm",
        "until balanced 60000", "until written 60000", "slow-drive 0", "wait 1000", "state landed", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(reading(&root, "walked"), "balance", "the run keeps the keys out of reach on the photo walked to\n{}", root.said());
    assert!(!root.state("walked")["load_bar"].is_null(), "and its bar runs on");
    // Twins: no reading before the press, none once it landed.
    assert!(reading(&root, "before").is_null() && reading(&root, "landed").is_null());
    // Warm, pressed on H while the run read, was refused: every photo run ends on its Neutral, H on none of the two.
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    assert!(modes[..7].iter().all(|m| *m == Some(Auto::Neutral)), "{modes:?}");
    assert!(modes[7] != Some(Auto::Warm) && modes[7] != Some(Auto::Neutral), "{modes:?}");
}

#[test]
fn a_balance_landing_while_another_gesture_writes_waits_for_it_then_lands() {
    let root = Root::new("balance-disk");
    let frames = graded(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let steps = [
        "wait 2000", "select 2", "edit", "until shown 6000", "set lighting.exposure 0.5", "wait 600", "copy", "back", "wait 1500",
        "select 0 1", "edit", "until shown 6000", "wait 1500", "state before",
        // The paste lays C's exposure on A and B as the run reads them, and writes the roll's others off this thread, each
        // file's read and write held 3 s: the readings come in while the roll is written, and land once it is.
        "slow-drive 3000", "balance neutral", "menu PasteToRoll", "wait 4000", "state held",
        "until balanced 40000", "slow-drive 0", "until written 40000", "wait 1500", "state landed", "back", "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(reading(&root, "held"), "balance", "the readings in, the run waits for the disk, its keys held\n{}", root.said());
    assert!(reading(&root, "before").is_null() && reading(&root, "landed").is_null(), "twins: none before the press, none once laid");
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    assert_eq!(modes[..2], [Some(Auto::Neutral); 2], "the balance lands on both once the writes end\n{}", root.said());
    assert_ne!(modes[3], Some(Auto::Neutral), "twin: D, which the run never read, takes none");
    let exposure = |f: &PathBuf| common::kept(f, "lighting.exposure");
    assert_eq!([exposure(&frames[0]), exposure(&frames[1]), exposure(&frames[3])], [0.5; 3], "the paste laid as the run read holds\n{}", root.said());
    assert_ne!(root.state("before")["values"]["lighting.exposure"], 0.5, "twin: the paste moved A and B");
}

#[test]
fn a_balance_pressed_on_a_contact_sheet_takes_its_frames_mean_unasked() {
    let root = Root::new("balance-sheet");
    let frames = graded(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "edit", "until shown 6000", "wait 1500", "tab colour", "wait 800", "state before",
        "click auto-balance.neutral 0.5 0.5", "wait 300", "state pressed", "until written 40000", "wait 1000", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let (before, pressed) = (root.state("before"), root.state("pressed"));
    assert_eq!(before["together"], true, "the three frames open as a contact sheet: {}", root.said());
    assert!(pressed["ask"].is_null(), "a sheet asks no Each or Average: {}", pressed["ask"]);
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    assert!(modes.iter().all(|m| *m == Some(Auto::Neutral)), "every frame of the sheet takes the press: {modes:?}");
}

#[test]
fn a_photo_walked_to_off_a_contact_sheet_balances_alone() {
    let root = Root::new("balance-off-sheet");
    let frames = graded(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "edit", "until shown 6000", "wait 1500", "walk 1", "until shown 6000", "wait 1500",
        "tab colour", "wait 800", "state walked", "click auto-balance.neutral 0.5 0.5", "wait 300", "state pressed",
        "until written 40000", "wait 1000", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let walked = root.state("walked");
    assert_eq!(walked["together"], false, "the walk leaves the sheet: {}", root.said());
    assert_eq!(walked["selected"], serde_json::json!([2]), "and the photo past the last open is all that is picked");
    assert!(root.state("pressed")["ask"].is_null(), "one photo asks no Each or Average: {}", root.state("pressed")["ask"]);
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    // Twin: the frames left behind keep their own balance, so the press reached the open photo alone.
    assert_eq!(modes[2], Some(Auto::Neutral), "{modes:?}");
    assert!(modes[0] != Some(Auto::Neutral) && modes[1] != Some(Auto::Neutral), "{modes:?}");
}
