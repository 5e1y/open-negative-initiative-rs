//! The questions that guard a write to the person's folders, library and projects, asked on ONI's own sheet: each
//! answered Cancel writes nothing, and answered by its key writes what that key names.

use crate::common::{self, Root};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The question standing in a state: its title as the sheet shows it and its keys, Cancel first where it has one.
fn asked(state: &Value) -> (String, Value) {
    (state["ask"]["title"].as_str().unwrap_or_default().to_string(), state["ask"]["keys"].clone())
}

/// Whether the library column lists a folder of that name.
fn lists(state: &Value, name: &str) -> bool {
    state["library"].as_array().is_some_and(|rows| rows.contains(&json!(name)))
}

/// A folder beside the scans holding one prepared photo, opened once so the library lists it and the index knows it.
fn listed_beside(root: &Root, name: &str) -> PathBuf {
    common::roll(root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    let other = root.scans().parent().unwrap().join(name);
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[other.join("C.tif")]);
    let (into, back) = (format!("folder {}", other.display()), format!("folder {}", root.scans().display()));
    common::run(root, &["wait 2000", &into, "wait 1200", &back, "wait 800"], &[]);
    other
}

/// The roll each frame's sidecar stands on.
fn rolls(frames: &[PathBuf]) -> Vec<Option<oni_settings::Id>> {
    frames.iter().map(|f| oni_settings::sidecar::read(f, false).ok().and_then(|l| l.settings.roll_reference).map(|r| r.id)).collect()
}

/// Locate… on a folder where no photo is recognised asks first: Cancel leaves the library as it was, Follow Anyway
/// moves the folder's row there.
#[test]
fn locate_where_no_photo_is_recognised_follows_only_on_its_key() {
    let root = Root::new("ask-locate");
    let other = listed_beside(&root, "Other");
    std::fs::remove_dir_all(&other).unwrap();
    let empty = other.parent().unwrap().join("Empty");
    std::fs::create_dir(&empty).unwrap();
    let locate = format!("context locate {} {}", other.display(), empty.display());
    let steps = ["wait 2000", &locate, "wait 1200", "state asked", "keys escape", "wait 300", "state kept"];
    let follows = [locate.as_str(), "wait 1200", "click ask-key-0 0.5 0.5", "wait 1200", "state followed"];
    common::run(&root, &steps.into_iter().chain(follows).collect::<Vec<_>>(), &[]);

    let (title, keys) = asked(&root.state("asked"));
    assert_eq!((title.as_str(), keys), ("No Photo Recognised", json!(["Cancel", "Follow Anyway"])), "{}", root.said());
    let kept = root.state("kept");
    assert!(kept["ask"].is_null() && lists(&kept, "Other") && !lists(&kept, "Empty"), "twin: Cancel follows nothing: {}", kept["library"]);
    let followed = root.state("followed");
    assert!(lists(&followed, "Empty") && !lists(&followed, "Other"), "Follow Anyway moves the row: {}\n{}", followed["library"], root.said());
}

/// Remove from Library… asks first on a destructive key Return never presses: Cancel keeps the folder listed, the key
/// forgets it and touches no file.
#[test]
fn remove_from_library_forgets_the_folder_only_on_its_key() {
    let root = Root::new("ask-forget");
    let other = listed_beside(&root, "Other");
    std::fs::remove_dir_all(&other).unwrap();
    let asking = ["wait 2000", "context folder Other", "state menu", "context pick 6", "wait 1000", "state asked", "keys enter", "wait 300", "state entered"];
    let forgets = ["keys escape", "wait 300", "state kept", "context folder Other", "context pick 6", "wait 1000", "click ask-key-0 0.5 0.5", "wait 1500", "state forgotten"];
    common::run(&root, &asking.into_iter().chain(forgets).collect::<Vec<_>>(), &[]);

    assert_eq!(root.state("menu")["popup"][6], "Remove from Library…", "the menu's line picked\n{}", root.said());
    let (title, keys) = asked(&root.state("asked"));
    assert_eq!((title.as_str(), keys), ("Remove “Other” from the Library?", json!(["Cancel", "Remove from Library"])), "{}", root.said());
    assert_eq!(asked(&root.state("entered")).0, title, "Return never presses a destructive key");
    let kept = root.state("kept");
    assert!(kept["ask"].is_null() && lists(&kept, "Other"), "twin: Cancel keeps the folder listed: {}", kept["library"]);
    assert!(!lists(&root.state("forgotten"), "Other"), "the key forgets the folder\n{}", root.said());
    assert!(root.scans().join("A.tif").exists(), "no file touched");
}

/// The home opened asks first, as every folder on it is read: Cancel opens nothing, Return shows its photos.
#[test]
fn a_whole_home_opens_only_once_show_every_photo_says_so() {
    let root = Root::new("ask-wide");
    common::roll(&root, &["A.tif"]);
    let home = root.scans().parent().unwrap().join("Home");
    std::fs::create_dir_all(&home).unwrap();
    oni_fixtures::tiff::linear_tiff(&home.join("H.tif"), 96, 64, 0.5);
    let open = format!("context open {}", home.display());
    let steps = ["wait 2000", &open, "wait 800", "state asked", "keys escape", "wait 300", "state kept", &open, "wait 800", "keys enter", "wait 1500", "state opened"];
    common::run(&root, &steps, &[]);

    let (title, keys) = asked(&root.state("asked"));
    assert!(title.starts_with("Show Every Photo on “"), "{title}\n{}", root.said());
    assert_eq!(keys, json!(["Cancel", "Show Every Photo"]));
    assert_eq!(root.state("kept")["shown_photos"], json!(["A.tif"]), "twin: Cancel opens nothing");
    assert_eq!(root.state("opened")["shown_photos"], json!(["H.tif"]), "Return shows the home's photos\n{}", root.said());
}

/// Move into a New Roll… asks first: Cancel leaves the photos where they are, Move Photos makes the folder and moves them.
#[test]
fn a_new_roll_moves_the_photos_only_on_its_key() {
    let root = Root::new("ask-new-roll");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0 1", "menu NewRoll", "wait 1200", "state asked", "keys escape", "wait 300", "state kept"];
    let moves = ["menu NewRoll", "wait 1200", "click ask-key-0 0.5 0.5", "wait 2500", "state made"];
    common::run(&root, &steps.into_iter().chain(moves).collect::<Vec<_>>(), &[]);

    let (title, keys) = asked(&root.state("asked"));
    assert_eq!((title.as_str(), keys), ("Move 2 Photos into a New Roll?", json!(["Cancel", "Move 2 Photos"])), "{}", root.said());
    assert!(root.state("kept")["ask"].is_null(), "Escape answers Cancel");
    let rolls: Vec<PathBuf> = std::fs::read_dir(root.scans()).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    assert_eq!(rolls.len(), 1, "one roll's folder made: {rolls:?}\n{}", root.said());
    assert!(["A.tif", "B.tif"].iter().all(|n| rolls[0].join(n).exists() && !root.scans().join(n).exists()), "both photos moved into it");
    // Twin: Cancel alone, nothing moves.
    let still = Root::new("ask-new-roll-cancelled");
    common::roll(&still, &["A.tif", "B.tif"]);
    common::run(&still, &steps, &[]);
    assert!(still.scans().join("A.tif").exists() && still.scans().join("B.tif").exists(), "Cancel moves nothing");
}

/// Reset the Roll… asks first on a destructive key: Return and Cancel keep the roll, the key takes it away.
#[test]
fn reset_the_roll_resets_only_on_its_key() {
    let root = Root::new("ask-reset-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let before = rolls(&frames);
    let steps = ["wait 2000", "select 0", "menu ResetRoll", "wait 1000", "state asked", "keys enter", "wait 300", "state entered", "keys escape", "wait 300"];
    let resets = ["state kept", "menu ResetRoll", "wait 1000", "click ask-key-0 0.5 0.5", "wait 1500", "state reset"];
    common::run(&root, &steps.into_iter().chain(["wait 600"]).collect::<Vec<_>>(), &[]);
    assert_eq!(rolls(&frames), before, "twin: Return and Cancel leave the roll on every frame\n{}", root.said());
    common::run(&root, &steps.into_iter().chain(resets).collect::<Vec<_>>(), &[]);

    let (title, keys) = asked(&root.state("asked"));
    assert_eq!((title.as_str(), keys), ("Reset the Roll of 2 Photos?", json!(["Cancel", "Reset 2 Photos"])), "{}", root.said());
    assert_eq!(asked(&root.state("entered")).0, title, "Return never presses a destructive key");
    assert!(before.iter().all(Option::is_some) && rolls(&frames).iter().all(Option::is_none), "the key resets both frames: {:?}", rolls(&frames));
}

/// Restore All… asks first: Cancel keeps the photos in the ONI Trash, Return puts every one back.
#[test]
fn restore_all_restores_only_on_its_key() {
    let root = Root::new("ask-restore-all");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let trashed = ["wait 2000", "select 0 2", "keys cmd-backspace", "wait 800", "trash-view", "wait 400", "click trash-restore-all 0.5 0.5", "wait 400"];
    let answered = ["state asked", "keys escape", "wait 300", "state kept", "click trash-restore-all 0.5 0.5", "wait 400", "keys enter", "wait 1200", "state restored"];
    common::run(&root, &trashed.into_iter().chain(answered).collect::<Vec<_>>(), &[]);

    let (title, keys) = asked(&root.state("asked"));
    assert_eq!((title.as_str(), keys), ("Restore 2 Photos?", json!(["Cancel", "Restore 2 Photos"])), "{}", root.said());
    assert_eq!(root.state("kept")["trashed"], json!(["A.tif", "C.tif"]), "twin: Cancel restores nothing");
    assert_eq!(root.state("restored")["trashed"], json!([]), "Return puts every photo back\n{}", root.said());
}

/// The members of each project the file holds, by photo name, in the file's order.
fn members(root: &Root) -> Vec<Vec<String>> {
    let name = |p: &str| Path::new(p).file_name().unwrap().to_string_lossy().into_owned();
    let file = oni_library::project::load(&root.support());
    file.projects.iter().map(|p| p.members.iter().filter_map(|m| m.path.as_deref()).map(name).collect()).collect()
}

/// A photo of one project dropped on another asks before it moves, and Delete Project asks on a destructive key: Cancel
/// changes no project, each key does what it names.
#[test]
fn a_move_between_projects_and_a_deletion_happen_only_on_their_keys() {
    let made = ["wait 2500", "select 0", "project new", "wait 300", "select 1", "project new", "wait 300", "select 0", "wait 300"];
    let dropped = ["drop tile-0 project-1", "wait 600", "state asked", "keys escape", "wait 300"];
    let cancelled = Root::new("ask-project-kept");
    common::roll(&cancelled, &["A.tif", "B.tif"]);
    common::run(&cancelled, &made.into_iter().chain(dropped).collect::<Vec<_>>(), &[]);
    assert_eq!(members(&cancelled), [vec!["A.tif"], vec!["B.tif"]], "twin: Cancel moves no photo\n{}", cancelled.said());
    let (title, keys) = asked(&cancelled.state("asked"));
    assert_eq!((title.as_str(), keys), ("Move to “Project 2”?", json!(["Cancel", "Move"])), "{}", cancelled.said());

    let root = Root::new("ask-project-moved");
    common::roll(&root, &["A.tif", "B.tif"]);
    let moved = ["drop tile-0 project-1", "wait 600", "click ask-key-0 0.5 0.5", "wait 600", "project open 1", "wait 600"];
    let deleting = ["menu DeleteProject", "wait 300", "state delete", "keys enter", "wait 300", "keys escape", "wait 300", "state kept"];
    let deleted = ["menu DeleteProject", "wait 300", "click ask-key-0 0.5 0.5", "wait 600", "state deleted"];
    let steps: Vec<&str> = made.into_iter().chain(moved).chain(deleting).chain(deleted).collect();
    common::run(&root, &steps, &[]);
    let (title, keys) = asked(&root.state("delete"));
    assert_eq!((title.as_str(), keys), ("Delete “Project 2”?", json!(["Cancel", "Delete Project"])), "{}", root.said());
    assert_eq!(root.state("kept")["projects"], json!(["Project 1", "Project 2"]), "Return and Cancel delete nothing");
    assert_eq!(root.state("deleted")["projects"], json!(["Project 1"]), "the key deletes the project shown\n{}", root.said());
    assert_eq!(members(&root), [Vec::<String>::new()], "Move took A out of Project 1, left empty, before Project 2 went");
}

/// A preset write the disk refuses is told on a sheet its OK closes, no longer in the bar.
#[test]
fn a_preset_write_refused_is_told_on_a_sheet() {
    let root = Root::new("ask-advice");
    common::roll(&root, &["A.tif"]);
    let folder = oni_core::presets::directory(&root.support());
    let rest = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Negative, false);
    let preset = oni_core::presets::Preset::new("Warm", Default::default(), Default::default(), rest);
    oni_core::presets::save(&preset, &folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let steps = ["wait 2000", "context card 0", "state menu", "context pick 2", "wait 400", "state advised", "keys enter", "wait 300", "state closed"];
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(root.state("menu")["ask"].is_null(), "twin: no sheet before the copy\n{}", root.said());
    let advised = root.state("advised");
    let (title, keys) = asked(&advised);
    assert!(title.contains("Permission denied") && keys == json!(["OK"]), "the refusal on a sheet: {title} {keys}\n{}", root.said());
    assert!(!advised["notice"].as_str().unwrap_or_default().contains("Permission denied"), "and no longer in the bar: {}", advised["notice"]);
    assert!(root.state("closed")["ask"].is_null(), "Return is its OK");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "nothing written");
}
