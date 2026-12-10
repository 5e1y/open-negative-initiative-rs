//! What a quit keeps: an edit made the instant before it and a body typed in Info, never committed by a key; and a
//! second launch on the same folders, which leaves at once.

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

#[test]
fn a_second_launch_on_the_same_support_folder_leaves_and_says_so() {
    let root = Root::new("second-launch");
    common::roll(&root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    let lock = std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(root.support().join("instance.lock")).unwrap();
    lock.try_lock().expect("the check holds the folder as a first launch does");
    let status = common::launched(&root, &["state refused"]);
    assert_eq!(status.code(), Some(2), "the second launch leaves on its own code\n{}", root.said());
    assert!(!root.state_file("refused").exists(), "it runs no step");
    assert!(root.said().contains("already open"), "and says why: {}", root.said());
    // Twin: the folder let go, the same launch runs.
    drop(lock);
    common::run(&root, &["wait 1000", "state ran"], &[]);
    assert_eq!(root.state("ran")["photos"], serde_json::json!(["A.tif"]));
}

#[test]
fn a_quit_that_would_lose_settings_asks_first() {
    use std::os::unix::fs::PermissionsExt;
    let root = Root::new("quit-asks");
    common::roll(&root, &["A.tif"]);
    let steps = |set, n| ["wait 2000", "edit", "until shown 4000", set, "wait 1500", "close", n];
    common::run(&root, &steps("set lighting.exposure 0.5", "state calm"), &[]);
    // The roll's folder takes no file: the sidecar's write is refused.
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps("set lighting.exposure 1", "state refused"), &[]);
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(root.state("calm")["close_asked"], serde_json::Value::Null, "twin: a close losing nothing asks nothing");
    assert_eq!(root.state("refused")["close_asked"], "Your latest settings could not be saved", "{}", root.said());
}
