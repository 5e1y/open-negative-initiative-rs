//! What the studio says when the disk or a name refuses a gesture: a path not found, a name holding a slash, a folder
//! that cannot be written to, a read-only photo; the name said as it is, unmarked; Escape closing what it says.

use crate::common::{self, Root};
use std::os::unix::fs::PermissionsExt;

/// The keys typing `name` over a field's text.
fn typed(name: &str) -> Vec<String> {
    ["stroke cmd-a".to_string()].into_iter().chain(name.chars().map(|c| format!("stroke {c}"))).collect()
}

fn notice(root: &Root, n: &str) -> String {
    root.state(n)["notice"].as_str().unwrap_or_default().to_string()
}

#[test]
fn a_path_not_found_shows_its_banner_and_an_empty_folder_its_empty_gallery() {
    let root = Root::new("told-path");
    common::roll(&root, &["A.tif"]);
    let (gone, empty) = (root.scans().parent().unwrap().join("Gone"), root.scans().parent().unwrap().join("Empty"));
    std::fs::create_dir(&empty).unwrap();
    let (to_gone, to_empty) = (format!("folder {}", gone.display()), format!("folder {}", empty.display()));
    common::run(&root, &["wait 2000", &to_gone, "wait 300", "state gone", &to_empty, "wait 300", "state empty"], &[]);

    let gone_state = root.state("gone");
    assert_eq!(gone_state["banner"]["title"], "Folder Not Found", "{gone_state}\n{}", root.said());
    assert!(gone_state["banner"]["message"].as_str().is_some_and(|m| m.starts_with("“Gone” is no longer in")), "its name said as it is, its marks gone");
    assert_eq!(gone_state["photos"], serde_json::json!([]), "the gallery shows what is left of it: nothing");
    let empty_state = root.state("empty");
    assert_eq!(empty_state["empty"], "No Photos", "twin: a folder there, holding no photo, shows it in the grid");
    assert!(empty_state["banner"].is_null() && notice(&root, "empty").is_empty(), "{empty_state}");
}

#[test]
fn a_folder_s_name_holding_a_slash_is_refused_and_says_why() {
    let root = Root::new("told-slash");
    common::roll(&root, &["A.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "context folder Scans", "context pick 1"].map(String::from).into();
    steps.extend(typed("12/06"));
    steps.extend(["stroke enter", "wait 800", "state slash", "context folder Scans", "context pick 1"].map(String::from));
    steps.extend(typed("Juin"));
    steps.extend(["stroke enter", "wait 1200", "state named"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert_eq!(notice(&root, "slash"), "Rename\nA folder's name cannot hold “/”, which separates folders.");
    let parent = root.scans().parent().unwrap().to_path_buf();
    assert!(!parent.join("12").exists(), "no folder is made of the name's first half");
    assert!(parent.join("Juin").join("A.tif").exists(), "twin: a plain name renames the folder: {}", root.said());
}

#[test]
fn a_new_folder_inside_a_folder_that_cannot_be_written_to_is_said() {
    let root = Root::new("told-read-only");
    common::roll(&root, &["A.tif"]);
    let scans = root.scans();
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &["wait 2000", "context folder Scans", "context pick 3", "wait 1200", "state refused"], &[]);
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(notice(&root, "refused"), "New Folder\nThe folder could not be made inside “Scans”: it cannot be written to.");
    assert!(!scans.join("New Folder").exists(), "nothing is made");
    common::run(&root, &["wait 2000", "context folder Scans", "context pick 3", "wait 1200", "keys escape", "wait 400", "state made"], &[]);
    assert!(scans.join("New Folder").is_dir(), "twin: the folder writable, it is made");
}

#[test]
fn paste_to_roll_on_a_read_only_photo_says_why_and_a_paste_laid_counts_its_photos() {
    let root = Root::new("paste-refused");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let c = root.scans().join("C.tif");
    oni_fixtures::tiff::linear_tiff(&c, 96, 64, 0.5);
    std::fs::write(oni_settings::sidecar::url_for(&c), r#"{"version": 999}"#).unwrap();
    let open = |i: &str| ["back", "wait 500", i, "edit", "until shown 4000", "wait 500"].map(String::from);
    let mut steps: Vec<String> = ["wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.5", "wait 600", "copy"].map(String::from).to_vec();
    steps.extend(open("select 2"));
    steps.extend(["state c", "menu PasteToRoll", "wait 800", "state refused"].map(String::from));
    steps.extend(open("select 0"));
    steps.extend(["menu PasteToRoll", "wait 1500", "state pasted"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert_eq!(root.state("c")["editing"], true, "the read-only photo opens");
    assert_eq!(notice(&root, "refused"), "Paste to Roll\nNothing was changed: the open photo is read-only.", "the refusal says why");
    assert!(root.state("refused")["notice_key"].is_null(), "nothing laid, nothing to undo");
    let pasted = notice(&root, "pasted");
    assert!(pasted.starts_with("Paste to Roll\nSettings pasted on"), "twin: a photo taking edits lays it and counts: {pasted}");
    assert_eq!(root.state("pasted")["notice_key"], "Undo", "with the Undo that walks it back");
    assert_eq!(common::kept(&frames[1], "lighting.exposure"), 0.5, "B takes the paste laid from A");
}

#[test]
fn escape_closes_a_notice_before_the_view_under_it() {
    let root = Root::new("notice-escape");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.5", "wait 300", "copy", "menu PasteToRoll", "wait 1500"];
    let steps: Vec<&str> = steps.into_iter().chain(["state said", "keys escape", "wait 300", "state closed", "keys escape", "wait 500", "state left"]).collect();
    common::run(&root, &steps, &[]);

    assert!(notice(&root, "said").starts_with("Paste to Roll\nSettings pasted on"), "the paste says what it did: {}", notice(&root, "said"));
    let closed = root.state("closed");
    assert!(closed["notice"].is_null() && closed["editing"] == true, "Escape closes the notice, the editor kept: {closed}");
    assert_eq!(root.state("left")["editing"], false, "twin: with no notice, Escape leaves the editor");
}

#[test]
fn command_z_in_a_field_steps_its_typing_never_the_photos_history() {
    let root = Root::new("field-undo");
    common::roll(&root, &["A.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "select 0", "medal 1", "wait 500", "context folder Scans", "context pick 1"].map(String::from).into();
    steps.extend(typed("Juin"));
    steps.extend(["stroke cmd-z", "wait 300", "stroke enter", "wait 1200", "state typed", "keys cmd-z", "wait 800", "state undone"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let parent = root.scans().parent().unwrap().to_path_buf();
    assert!(!parent.join("Juin").exists() && root.scans().exists(), "⌘Z in the field took its typing back: {}", root.said());
    assert_eq!(root.state("typed")["medals"]["A.tif"], "Gold", "and left the photos' history alone");
    assert_ne!(root.state("undone")["medals"]["A.tif"], "Gold", "twin: outside a field, ⌘Z takes the medal back");
}

#[test]
fn a_support_folder_used_before_is_told_the_new_format_once() {
    let root = Root::new("told-format");
    common::roll(&root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    std::fs::write(root.support().join("preferences.json"), "{}").unwrap();
    common::run(&root, &["wait 1500", "state told", "click migration-commit 0.5 0.5", "wait 400", "state read"], &[]);
    assert_eq!(root.state("told")["migration"]["sheet"], "upgraded", "a folder an earlier version used is told\n{}", root.said());
    assert!(root.state("read")["migration"]["sheet"].is_null(), "GOT IT puts the sheet away");
    common::run(&root, &["wait 1500", "state again"], &[]);
    assert!(root.state("again")["migration"]["sheet"].is_null(), "said once, never at the next launch");

    let fresh = Root::new("told-none");
    common::roll(&fresh, &["A.tif"]);
    common::run(&fresh, &["wait 1500", "state fresh"], &[]);
    assert!(fresh.state("fresh")["migration"]["sheet"].is_null(), "twin: a support folder that held nothing is told nothing");
}

#[test]
fn the_files_a_sweep_left_are_said_once_at_its_end() {
    use oni_engine::migration::ledger::{self, Left, Why};
    let root = Root::new("told-left");
    common::roll(&root, &["A.tif"]);
    let away = "/nowhere/Roll/X.NEF".to_string();
    ledger::update(&root.support(), |l| {
        l.left.insert(away.clone(), Left { why: Why::Unreadable, stamp: None, said: false });
    })
    .unwrap();
    common::run(&root, &["wait 3000", "state left"], &[]);
    let left = root.state("left");
    assert_eq!(left["notice_title"], "1 photo keeps its earlier settings file", "the file left is said at the sweep's end\n{}", root.said());
    assert!(left["migration"]["sheet"].is_null(), "in a notice, no sheet over the window");
    assert!(ledger::read(&root.support()).unwrap().left[&away].said, "twin: written said, so it is said only once");
}

#[test]
fn edits_a_refused_write_kept_are_asked_about_and_discarded_at_the_hand_s_word() {
    let root = Root::new("unsaved");
    common::roll(&root, &["A.tif", "B.tif"]);
    let scans = root.scans();
    let mut steps: Vec<String> = ["wait 2000", "select 0", "edit", "until shown 4000", "set lighting.exposure 0.5", "wait 600", "state edited"].map(String::from).to_vec();
    steps.extend(["walk 1", "until shown 4000", "wait 300", "state asked", "click unsaved-retry 0.5 0.5", "wait 400", "state retried"].map(String::from));
    steps.extend(["click unsaved-discard 0.5 0.5", "wait 400", "state discarded"].map(String::from));
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(root.state("edited")["unsaved"]["sheet"], false, "twin: no sheet while the photo is open\n{}", root.said());
    let asked = root.state("asked");
    assert_eq!(asked["unsaved"], serde_json::json!({ "sheet": true, "kept": ["A.tif"] }), "leaving it keeps its edits and asks");
    assert_eq!(root.state("retried")["unsaved"]["sheet"], true, "a retry the disk refuses again asks again");
    assert_eq!(root.state("discarded")["unsaved"], serde_json::json!({ "sheet": false, "kept": [] }), "Discard lets them go");
}
