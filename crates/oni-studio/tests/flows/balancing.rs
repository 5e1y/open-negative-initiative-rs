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
        "wait 2000", "select 0 1 2 3 4 5 6 7", "edit", "until shown 6000", "wait 1500", "state before",
        // A card's pace, so the run reads its eight photos well past the walk.
        "slow-drive 150", "balance neutral 0", "walk 1", "state walked", "balance warm 0",
        "until balanced 40000", "until written 40000", "slow-drive 0", "wait 1000", "state landed", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(reading(&root, "walked"), "balance", "the run keeps the keys out of reach on the photo walked to\n{}", root.said());
    assert!(!root.state("walked")["load_bar"].is_null(), "and its bar runs on");
    // Twins: no reading before the press, none once it landed.
    assert!(reading(&root, "before").is_null() && reading(&root, "landed").is_null());
    // Warm, pressed while the run read, was refused: every photo ends on the run's Neutral.
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    assert!(modes.iter().all(|m| *m == Some(Auto::Neutral)), "{modes:?}");
}

#[test]
fn a_balance_landing_while_another_gesture_writes_waits_for_it_then_lands() {
    let root = Root::new("balance-disk");
    let frames = graded(&root, &["A.tif", "B.tif"]);
    // B's own flat-field, which Apply to Selection rewrites from A's.
    let mut b = common::sidecar(&frames[1]);
    b.flat_field.amount = 0.5;
    oni_settings::sidecar::write(&b, &frames[1], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = [
        "wait 2000", "select 0 1", "edit", "until shown 6000", "wait 4000", "state before",
        // Both readings kept ahead, the run reads B's sidecar alone, in 3 s; the flat-field's rewrite of B takes 6.
        "slow-drive 3000", "balance neutral 0", "flat-apply", "wait 4500", "state held",
        "until written 40000", "slow-drive 0", "wait 1500", "state landed", "back", "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(reading(&root, "held"), "balance", "the readings in, the run waits for the disk, its keys held\n{}", root.said());
    assert!(reading(&root, "before").is_null() && reading(&root, "landed").is_null(), "twins: none before the press, none once laid");
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    assert_eq!(modes, vec![Some(Auto::Neutral); 2], "the balance lands on both once the writes end\n{}", root.said());
    assert_eq!(common::sidecar(&frames[1]).flat_field.amount, 1.0, "and the flat-field written before it holds");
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
        "wait 2000", "select 0 1 2", "edit", "until shown 6000", "wait 1500", "walk 1", "until shown 6000", "wait 1500",
        "tab colour", "wait 800", "state walked", "click auto-balance.neutral 0.5 0.5", "wait 300", "state pressed",
        "until written 40000", "wait 1000", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let walked = root.state("walked");
    assert_eq!(walked["together"], false, "the walk leaves the sheet: {}", root.said());
    assert_eq!(walked["selected"], serde_json::json!([1]), "and the photo walked to is all that is picked");
    assert!(root.state("pressed")["ask"].is_null(), "one photo asks no Each or Average: {}", root.state("pressed")["ask"]);
    let modes: Vec<_> = frames.iter().map(|f| common::sidecar(f).balance_mode).collect();
    // Twin: the frames left behind keep their own balance, so the press reached the open photo alone.
    assert_eq!(modes[1], Some(Auto::Neutral), "{modes:?}");
    assert!(modes[0] != Some(Auto::Neutral) && modes[2] != Some(Auto::Neutral), "{modes:?}");
}
