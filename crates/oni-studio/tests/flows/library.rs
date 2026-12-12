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
    assert!(prepared["bands"].is_array(), "the Prepare leaves the folder of rolls listed: {}", prepared["bands"]);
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

/// Where `photo`, a roll's title and a name, lies among the photos the folder of rolls lays, as state `n` read it.
fn index_of(root: &Root, n: &str, photo: &str) -> usize {
    let bands = root.state(n)["bands"].as_array().cloned().unwrap_or_default();
    let named = |b: &serde_json::Value| b["photos"].as_array().unwrap().iter().map(|p| format!("{}/{}", b["title"].as_str().unwrap(), p.as_str().unwrap())).collect::<Vec<_>>();
    let order: Vec<String> = bands.iter().flat_map(named).collect();
    order.iter().position(|p| p == photo).unwrap_or_else(|| panic!("{photo} among {order:?}\n{}", root.said()))
}

/// A Prepare among rolls leaves them listed, keeps the frame taken as its flat-field, and measures the photo's roll
/// whatever folder is asked meanwhile: its frames and its film land in its own folder, and no other.
#[test]
fn a_prepare_among_rolls_keeps_its_choices_and_lands_on_its_own_roll() {
    let root = Root::new("rolls-prepare");
    let other = roll(&root, "2024/Other", 2, false);
    let frames = roll(&root, "2024/Roll", 4, false);
    // The flat-field's frame a blank, the others darker one after the other, so the measure finds a window's range.
    frames.iter().enumerate().for_each(|(i, f)| oni_fixtures::tiff::linear_tiff(f, 96, 64, 1.0 - 0.2 * i as f32));
    common::run(&root, &["wait 2000", "state rolls"], &[]);
    let mask = format!("select {}", index_of(&root, "rolls", "Roll/F0.tif"));
    let lead = format!("select {}", index_of(&root, "rolls", "Roll/F1.tif"));
    let elsewhere = format!("folder {}", other[0].parent().unwrap().display());
    let steps = ["wait 2000", &mask, "flat camera", "flat take", "wait 1500", &lead, "prepare negative", "wait 800", "state window"];
    let steps: Vec<&str> = steps.into_iter().chain([&elsewhere, "prepare negative", "until editing 30000", "wait 500", "state prepared"]).collect();
    common::run(&root, &steps, &[]);

    let window = root.state("window");
    assert!(window["bands"].is_array(), "the Prepare leaves the folder of rolls listed: {}", window["bands"]);
    assert_eq!(window["window_step"], true, "and goes on to the window\n{}", root.said());
    assert_eq!(window["mask_frame"], "F0.tif", "the frame taken as the flat-field is kept out of the measure");
    let prepared = |f: &PathBuf| oni_settings::sidecar::read(f, false).is_ok_and(|l| l.settings.roll_reference.is_some());
    assert!(frames[1..].iter().all(prepared), "the roll's frames are measured\n{}", root.said());
    assert!(!prepared(&frames[0]), "twin: the flat-field's frame is not");
    assert!(!other.iter().any(prepared), "the folder asked during the window step is left as it was");
    let film = |f: &str| oni_library::folders::roll(&root.scans().join(f).to_string_lossy()).is_some();
    assert!(film("2024/Roll"), "the roll's folder is marked a roll\n{}", root.said());
    assert!(!film("2024/Other") && !film("2024"), "and no other folder");
    let landed = root.state("prepared");
    assert_eq!((landed["editing"].clone(), landed["photo"].clone()), (true.into(), "F1.tif".into()), "the editor opens on the roll measured");
}

/// A measure landing after a project was opened over its roll drops the roll's draft whole, the frame taken as its
/// flat-field included, as the measure carries that frame from its start.
#[test]
fn a_measure_landing_under_a_project_drops_its_roll_s_whole_draft() {
    let root = Root::new("rolls-mask-draft");
    let frames = roll(&root, "2024/Roll", 4, false);
    frames.iter().enumerate().for_each(|(i, f)| oni_fixtures::tiff::linear_tiff(f, 96, 64, 1.0 - 0.2 * i as f32));
    roll(&root, "2024/Other", 1, true);
    common::run(&root, &["wait 2000", "state rolls"], &[]);
    let mask = format!("select {}", index_of(&root, "rolls", "Roll/F0.tif"));
    let lead = format!("select {}", index_of(&root, "rolls", "Roll/F1.tif"));
    let other = format!("select {}", index_of(&root, "rolls", "Other/F0.tif"));
    let steps = ["wait 2000", &mask, "flat camera", "flat take", "wait 1500", &lead, "prepare negative", "wait 800", "state window", "slow-drive 1500"];
    let during = ["prepare negative", "wait 300", &other, "project new", "wait 300", "project open 0", "wait 300", "state project", "slow-drive 0"];
    let steps: Vec<&str> = steps.into_iter().chain(during).chain(["wait 8000", "state landed"]).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("window")["mask_frame"], "F0.tif", "the frame taken as the flat-field\n{}", root.said());
    assert_eq!(root.state("project")["project"], true, "a project shown over the roll as it is measured\n{}", root.said());
    let prepared = |f: &PathBuf| oni_settings::sidecar::read(f, false).is_ok_and(|l| l.settings.roll_reference.is_some());
    assert!(frames[1..].iter().all(prepared), "the roll's frames are measured\n{}", root.said());
    let draft = oni_settings::prepare::read(&root.scans().join("2024/Roll"));
    assert!(draft.is_empty(), "the roll's draft dropped whole: {} left\n{}", draft.len(), root.said());
    // Twin: the flat-field's frame was kept out of the measure, so its draft entry stood apart from the frames measured.
    assert!(!prepared(&frames[0]));
}

/// A roll renamed among rolls keeps every roll in the gallery, the renamed one under its new name.
#[test]
fn a_roll_renamed_among_rolls_keeps_every_roll_shown() {
    let root = Root::new("rolls-rename");
    roll(&root, "2024/Roll A", 2, true);
    roll(&root, "2024/Roll B", 1, true);
    let typed = ["stroke cmd-a", "stroke R", "stroke o", "stroke l", "stroke l", "stroke space", "stroke C", "stroke enter"];
    let opening = ["wait 2000", "state before", "nav-fold Scans", "wait 300", "nav-fold 2024", "wait 300", "state unfolded", "context folder Roll B", "context pick 1"];
    let steps: Vec<&str> = opening.into_iter().chain(typed).chain(["wait 2000", "state after"]).collect();
    common::run(&root, &steps, &[]);
    let titles = |n: &str| -> Vec<String> {
        let mut t: Vec<String> = root.state(n)["bands"].as_array().map(|b| b.iter().map(|b| b["title"].as_str().unwrap().to_string()).collect()).unwrap_or_default();
        t.sort();
        t
    };
    assert_eq!(titles("before"), ["Roll A", "Roll B"], "twin: both rolls shown first");
    assert!(root.scans().join("2024/Roll C/F0.tif").exists(), "the roll's folder is renamed {}\n{}", root.state("unfolded")["library"], root.said());
    assert_eq!(titles("after"), ["Roll A", "Roll C"], "every roll stays shown, the renamed one under its new name\n{}", root.said());
    assert_eq!(root.state("after")["photos"].as_array().map(Vec::len), Some(3), "with all their photos");
}

/// A band's heading renames the folder it shows, and none in the ONI Trash, whose photos lie anywhere.
#[test]
fn a_heading_in_the_trash_renames_no_folder() {
    let root = Root::new("heading-renames");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "keys cmd-backspace", "wait 800", "state folder", "trash-view", "wait 400", "state trash"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("folder")["heading_renames"], serde_json::json!(["Scans"]), "twin: a folder's heading renames it");
    assert_eq!(root.state("trash")["heading_renames"], serde_json::json!([null]), "the ONI Trash's renames nothing\n{}", root.said());
}

/// A project opened while a folder is read stays shown: the read under way is left, never laid over it.
#[test]
fn a_project_opened_while_a_folder_is_read_stays_shown() {
    let root = Root::new("rolls-project");
    roll(&root, "2024/Roll A", 2, true);
    roll(&root, "2024/Roll B", 1, true);
    let again = format!("folder {}", root.scans().display());
    let steps = ["wait 2000", "select 0", "project new", "wait 600", &again, "project open 0", "wait 1500", "state project", &again, "wait 1500", "state folder"];
    common::run(&root, &steps, &[]);
    let (project, folder) = (root.state("project"), root.state("folder"));
    assert_eq!(project["project"], true, "the project stays shown\n{}", root.said());
    assert_eq!(project["photos"].as_array().map(Vec::len), Some(1), "with its own photo alone: {}", project["photos"]);
    assert_eq!((folder["project"].clone(), folder["photos"].as_array().map(Vec::len)), (false.into(), Some(3)), "twin: a read left alone lands");
}

/// A photo of a roll never prepared opens nothing at launch, before the gallery has read what its sidecars mark.
#[test]
fn a_photo_waiting_on_its_prepare_opens_nothing_before_its_marks_are_read() {
    let root = Root::new("launch-unprepared");
    roll(&root, "Roll", 2, false);
    common::run(&root, &["edit", "state opened"], &[]);
    let opened = root.state("opened");
    assert_eq!(opened["editing"], false, "the editor does not open\n{}", root.said());
    assert_eq!(opened["notice"], "Prepare the Roll\nTo edit this photograph, prepare the roll first", "under the gesture's name");
    let root = Root::new("launch-prepared");
    roll(&root, "Roll", 2, true);
    common::run(&root, &["edit", "state opened"], &[]);
    assert_eq!(root.state("opened")["editing"], true, "twin: a prepared roll's photo opens\n{}", root.said());
}
