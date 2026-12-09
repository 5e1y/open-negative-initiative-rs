//! The editor's history: ⌘Z and ⇧⌘Z step one move back and forth, the History column's key lays an older step, and
//! the sidecar keeps the step laid last. Moves are 600 ms apart, past the 0.4 s in which one field's moves join.

use crate::common::{self, Root, number};

#[test]
fn undo_redo_and_a_history_step_lay_the_moves_back() {
    let root = Root::new("history");
    let frames = common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 1500",
        "edit",
        "until shown 20000",
        "set lighting.exposure 0.5",
        "wait 600",
        "set lighting.exposure 1",
        "wait 600",
        "set lighting.exposure 1.5",
        "wait 600",
        "keys cmd-z",
        "wait 300",
        "state undone",
        "keys cmd-shift-z",
        "wait 300",
        "state redone",
        "history-column",
        "wait 300",
        "step 2",
        "wait 600",
        "state stepped",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    let exposure = |n: &str| number(&root.state(n)["values"]["lighting.exposure"]);
    assert!((exposure("undone") - 1.0).abs() < 1e-6, "⌘Z takes the last move back: {}", exposure("undone"));
    assert!((exposure("redone") - 1.5).abs() < 1e-6, "⇧⌘Z lays it again: {}", exposure("redone"));
    let stepped = root.state("stepped");
    assert_eq!(stepped["history_shown"], true, "the History column shows");
    assert!((exposure("stepped") - 0.5).abs() < 1e-6, "the third step from the top lays the first move: {}", exposure("stepped"));
    assert!((common::kept(&frames[0], "lighting.exposure") - 0.5).abs() < 1e-6, "the sidecar keeps the step laid");
}
