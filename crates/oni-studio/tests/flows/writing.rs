//! The open photo's sidecar written off the interface thread: under a slow drive a slider's write waits on its own
//! thread while the window answers, two writes of one photo land in order, a quit writes the one under way, and `saved`
//! means the sidecar holds what the photo shows.

use crate::common::{self, Root, number};
use serde_json::Value;
use std::time::Duration;

const EXPOSURE: &str = "lighting.exposure";

/// The time between two states, as the window wrote them.
fn between(root: &Root, from: &str, to: &str) -> Duration {
    let at = |n: &str| std::fs::metadata(root.state_file(n)).and_then(|m| m.modified()).unwrap_or_else(|e| panic!("state {n}: {e}\n{}", root.said()));
    at(to).duration_since(at(from)).unwrap_or_default()
}

/// The exposure the open photo's sidecar file held as the state was written, none without a file.
fn filed(state: &Value) -> Option<f64> {
    state["writes"]["filed"][EXPOSURE].as_f64()
}

/// A slider's write at rest waits on the slow drive on its own thread: the window answers meanwhile, the sidecar holding
/// the value only once `saved` says so.
#[test]
fn a_write_at_rest_waits_on_its_own_thread_while_the_window_answers() {
    let root = Root::new("writing-off");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 4000", "slow-drive 3000", "set lighting.exposure 0.5", "state set", "wait 800", "state posted",
        "until saved 10000", "state saved", "walk 1", "state walked", "slow-drive 0",
    ];
    common::run(&root, &steps, &[]);
    let (posted, saved) = (root.state("posted"), root.state("saved"));
    assert!(between(&root, "set", "posted") < Duration::from_millis(1800), "the window answered while the write waited\n{}", root.said());
    assert_eq!((&posted["writes"]["saved"], &posted["writes"]["waiting"]), (&Value::Bool(false), &Value::Bool(true)), "{}", posted["writes"]);
    assert_ne!(filed(&posted), Some(0.5), "the disk holds nothing yet: {}", posted["writes"]);
    assert_eq!(number(&posted["values"][EXPOSURE]), 0.5, "the photo shows its value meanwhile");
    assert_eq!(saved["writes"]["saved"], true, "{}", root.said());
    assert_eq!(filed(&saved), Some(0.5), "saved, the sidecar holds what the photo shows: {}", saved["writes"]);
    assert!(between(&root, "posted", "saved") >= Duration::from_millis(1500), "the write took the drive's time");
    // Twin: an opening reads the next photo's sidecar on the interface thread, and the same probe sees the drive hold it.
    assert!(between(&root, "saved", "walked") >= Duration::from_millis(2500), "{}", root.said());
}

/// Two writes of one photo made while the first is laid land in the order they were made: the newest stays.
#[test]
fn two_quick_writes_of_one_photo_land_in_order() {
    let mut landed = Vec::new();
    for (first, second) in [("0.5", "0.8"), ("0.8", "0.5")] {
        let root = Root::new(&format!("writing-order-{second}"));
        let frames = common::roll(&root, &["A.tif"]);
        let (set_first, set_second) = (format!("set {EXPOSURE} {first}"), format!("set {EXPOSURE} {second}"));
        let steps = [
            "wait 2000", "edit", "until shown 4000", "slow-drive 1500", &set_first, "wait 700", &set_second, "wait 700", "until saved 10000",
            "state saved", "slow-drive 0",
        ];
        common::run(&root, &steps, &[]);
        let kept = common::kept(&frames[0], EXPOSURE);
        assert_eq!(filed(&root.state("saved")), Some(kept), "{}", root.said());
        landed.push((second.parse::<f64>().unwrap(), kept));
    }
    // Twin: the order reversed leaves the other value, so the order alone decides which stays.
    assert!(landed.iter().all(|(second, kept)| (second - kept).abs() < 1e-6), "the newer write stays: {landed:?}");
    assert_ne!(landed[0].1, landed[1].1);
}

/// A quit with a write under way waits for it, its disk answering; one silent past the close's patience is let go.
#[test]
fn a_quit_writes_the_write_under_way_first() {
    let mut kept = Vec::new();
    for slow in ["1500", "6000"] {
        let root = Root::new(&format!("writing-quit-{slow}"));
        let frames = common::roll(&root, &["A.tif"]);
        let drive = format!("slow-drive {slow}");
        common::run(&root, &["wait 2000", "edit", "until shown 4000", &drive, "set lighting.exposure 0.5", "wait 600", "state under-way", "quit"], &[]);
        assert_eq!(root.state("under-way")["writes"]["waiting"], true, "the write was under way as the quit came");
        let sidecar = oni_settings::sidecar::url_for(&frames[0]).exists();
        kept.push(sidecar.then(|| common::kept(&frames[0], EXPOSURE)));
    }
    assert_eq!(kept[0], Some(0.5), "the quit waited for the write");
    // Twin: a disk silent past the close's patience keeps the quit from waiting, the write lost.
    assert_ne!(kept[1], Some(0.5), "{kept:?}");
}
