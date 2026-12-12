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

/// A close during a gesture on the disk waits for it, and asks once it outlasts a disk's answer, never quitting it
/// halfway unasked.
#[test]
fn a_close_waits_for_a_gesture_on_the_disk_and_asks_once_it_outlasts_an_answer() {
    let root = Root::new("quit-flying");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "slow-drive 5000", "menu Remove", "wait 2500", "close", "state flying", "slow-drive 0"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("flying")["close_asked"], "A disk is not answering", "{}", root.said());
    // Twin: the gesture landed, the close asks nothing.
    let root = Root::new("quit-landed");
    common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "select 0", "menu Remove", "wait 2500", "close", "state landed"], &[]);
    assert_eq!(root.state("landed")["close_asked"], serde_json::Value::Null, "{}", root.said());
}

/// Two rolls under the scans, A's and B's photo each prepared, A's roll's folder returned.
fn two_rolls(root: &Root) -> std::path::PathBuf {
    let frames = [root.scans().join("Roll A/A.tif"), root.scans().join("Roll B/B.tif")];
    for f in &frames {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8);
    }
    common::prepared(&frames);
    root.scans().join("Roll A")
}

/// `select` of the photo `name` among those the gallery lists, as a first launch reads them.
fn select(root: &Root, name: &str) -> String {
    common::run(root, &["wait 1500", "state listed"], &[]);
    let listed = root.state("listed")["photos"].as_array().cloned().unwrap_or_default();
    format!("select {}", listed.iter().position(|p| p == name).unwrap_or_else(|| panic!("{name} among {listed:?}")))
}

/// A close past a disk that does not answer names the settings a quit would lose besides, and asks again after a
/// Cancel; with nothing lost, the Cancel quits on its own once the gesture lands.
#[test]
fn a_close_on_a_disk_not_answering_names_what_it_loses_and_asks_again_after_cancel() {
    use std::os::unix::fs::PermissionsExt;
    let root = Root::new("quit-lost-flying");
    let a = two_rolls(&root);
    let (on_a, on_b) = (select(&root, "A.tif"), select(&root, "B.tif"));
    // A's roll takes no file: its sidecar's write is refused.
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o555)).unwrap();
    // The sheet naming A's kept edits holds every key until it is answered: Keep for Now leaves them unsaved.
    let edit = ["wait 2000", &on_a, "edit", "until shown 4000", "set lighting.exposure 1", "wait 1500", "back", "wait 300", "click unsaved-keep 0.5 0.5", "wait 300"];
    let flying = [&on_b, "slow-drive 5000", "menu Remove", "wait 2500", "close", "state flying", "close cancel", "close", "state again", "slow-drive 0"];
    let steps: Vec<&str> = edit.into_iter().chain(flying).collect();
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o755)).unwrap();
    let flying = root.state("flying");
    assert_eq!(flying["close_asked"], "A disk is not answering", "{}", root.said());
    let message = flying["close_message"].as_str().unwrap_or_default();
    assert!(message.contains("latest settings"), "the question names the settings a quit loses besides: {message}");
    assert_eq!(root.state("again")["close_asked"], "A disk is not answering", "a close after Cancel asks again\n{}", root.said());

    // Twin: nothing lost, the question names none, and its Cancel quits once the gesture lands.
    let root = Root::new("quit-calm-flying");
    two_rolls(&root);
    let on_b = select(&root, "B.tif");
    let steps = ["wait 2000", &on_b, "slow-drive 5000", "menu Remove", "wait 2500", "close", "state flying", "close cancel", "slow-drive 0", "wait 8000", "state stayed"];
    common::run(&root, &steps, &[]);
    let message = root.state("flying")["close_message"].as_str().unwrap_or_default().to_string();
    assert!(!message.is_empty() && !message.contains("latest settings"), "{message}");
    assert!(!root.state_file("stayed").exists(), "the app quits on its own once the gesture lands\n{}", root.said());
}

/// A Paste to Roll on a disk that does not answer is a gesture a close waits for and asks about, never left halfway
/// unasked.
#[test]
fn a_close_during_a_paste_on_the_roll_asks_as_for_any_gesture_on_the_disk() {
    let root = Root::new("quit-paste-roll");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let opening = ["wait 2000", "edit", "until shown 4000", "set lighting.exposure 0.6", "wait 1500", "copy"];
    let steps: Vec<&str> = opening.into_iter().chain(["slow-drive 5000", "keys cmd-alt-v", "wait 2500", "close", "state flying", "slow-drive 0"]).collect();
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("flying")["close_asked"], "A disk is not answering", "{}", root.said());
    // Twin: the paste landed, the close asks nothing.
    let root = Root::new("quit-paste-landed");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps: Vec<&str> = opening.into_iter().chain(["keys cmd-alt-v", "wait 2500", "close", "state landed"]).collect();
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("landed")["close_asked"], serde_json::Value::Null, "{}", root.said());
}
