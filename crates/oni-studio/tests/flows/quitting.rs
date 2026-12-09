//! What a quit keeps: an edit made the instant before it and a body typed in Info, never committed by a key.

use crate::common::{self, Root};

#[test]
fn an_edit_made_as_the_app_quits_is_written() {
    let root = Root::new("quit-edit");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "edit", "wait 2500", "set lighting.exposure 0.5", "quit"], &[]);
    let kept = common::kept(&frames[0], "lighting.exposure");
    assert!((kept - 0.5).abs() < 1e-6, "the exposure set an instant before the quit is in the sidecar: {kept}");
}

#[test]
fn a_body_typed_as_the_app_quits_reaches_the_roll() {
    let root = Root::new("quit-info");
    common::roll(&root, &["A.tif", "B.tif"]);
    let typed = ["stroke L", "stroke e", "stroke i", "stroke c", "stroke a"];
    let steps: Vec<&str> = ["wait 2000", "select 0", "focus-info body", "wait 200"].into_iter().chain(typed).chain(["quit"]).collect();
    common::run(&root, &steps, &[]);
    common::run(&root, &["wait 2000", "select 1", "state again"], &[]);
    let again = root.state("again");
    assert_eq!(again["roll"]["body"], "Leica", "the body typed, never committed by Return, is kept: {}", again["roll"]);
}
