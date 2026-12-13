//! The menus a right click lays: a tile's on the selection, the open photo's on the canvas, a library folder's on its row,
//! Escape or a line closing it.

use crate::common::{self, Root};

#[test]
fn a_tile_s_menu_acts_on_the_tile_and_escape_closes_it() {
    let root = Root::new("tile-menu");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0", "context tile 1", "state menu", "keys escape", "state closed", "context tile 1", "context pick 9", "wait 800", "state trashed"];
    common::run(&root, &steps, &[]);

    let menu = root.state("menu");
    assert_eq!(menu["selected"], serde_json::json!([1]), "a tile outside the selection is selected alone");
    let lines: Vec<&str> = menu["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    let expected = ["Edit", "Copy Settings…", "Paste Settings", "Move into a New Roll…", "Ungroup", "New Project from This Photo"];
    assert_eq!(lines, [&expected[..], &["Export…", "Show in Finder", "Reset Settings", "Move to ONI Trash"]].concat());
    assert!(root.state("closed")["popup"].is_null(), "Escape closes the menu");
    let trashed = root.state("trashed");
    assert_eq!(trashed["trashed"], serde_json::json!(["B.tif"]), "its last line sends the tile it was asked on to the ONI Trash");
    assert!(trashed["popup"].is_null(), "a line chosen closes the menu");
}

#[test]
fn the_canvas_s_menu_is_the_open_photo_s_without_edit() {
    let root = Root::new("canvas-menu");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "edit", "until shown 20000", "context canvas", "state menu", "context pick 8", "wait 1200", "state trashed"];
    common::run(&root, &steps, &[]);
    let lines: Vec<String> = root.state("menu")["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str().map(str::to_string)).collect();
    assert_eq!(lines.first().map(String::as_str), Some("Copy Settings…"), "the photo shown is not offered to Edit again: {lines:?}");
    assert_eq!(lines.last().map(String::as_str), Some("Move to ONI Trash"), "twin: the rest of the photo's menu is there");
    assert_eq!(root.state("trashed")["trashed"], serde_json::json!(["A.tif"]), "its lines act on the photo shown\n{}", root.said());
}

/// In the editor, a row's menu on a photo other than the open one acts on that photo alone, the open one left open:
/// Reset lays the row's photo at rest and leaves the open one untouched.
#[test]
fn a_row_s_menu_in_the_editor_acts_on_its_own_photo() {
    let root = Root::new("row-menu-editor");
    let photos = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 0.5", "walk 1", "until shown 20000", "set lighting.exposure 0.5",
        "walk -1", "until shown 20000", "context tile 1", "state menu", "context pick 8", "wait 1500", "state reset",
    ];
    common::run(&root, &steps, &[]);
    let menu = root.state("menu");
    assert_eq!((&menu["editing"], &menu["photo"]), (&true.into(), &"A.tif".into()), "the open photo stays open\n{}", root.said());
    let lines: Vec<&str> = menu["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    assert_eq!((lines.first().copied(), lines.get(8).copied()), (Some("Edit"), Some("Reset Settings")), "{lines:?}");
    assert_eq!(common::kept(&photos[1], "lighting.exposure"), 0.0, "the photo asked on is reset\n{}", root.said());
    // Twin: the open photo keeps its edit, in the editor and on its sidecar.
    assert_eq!(common::kept(&photos[0], "lighting.exposure"), 0.5, "{}", root.said());
    assert_eq!(root.state("reset")["values"]["lighting.exposure"], 0.5);
}

/// In the editor, a row's menu counts the photos its lines act on: a selection left from photos edited together before
/// is neither counted nor sent to the ONI Trash in the open photo's place.
#[test]
fn a_row_s_menu_in_the_editor_counts_what_it_acts_on() {
    let root = Root::new("row-menu-stale");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "keys shift-right", "edit", "until shown 20000", "walk 2", "until shown 20000", "state walked", "context tile 0",
        "state menu", "context pick 9", "wait 1500", "state trashed",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("walked")["selected"], serde_json::json!([2]), "the walk off the sheet picks the photo walked to\n{}", root.said());
    let menu = root.state("menu");
    let lines: Vec<&str> = menu["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    assert_eq!(lines.last().copied(), Some("Move to ONI Trash"), "one photo counted: {lines:?}");
    assert_eq!(root.state("trashed")["trashed"], serde_json::json!(["A.tif"]), "the photo asked on goes\n{}", root.said());
    // Twin: another photo was open as the menu was asked, so a menu acting on the open photo fails the check above.
    assert_eq!(root.state("walked")["photo"], "C.tif");
}

#[test]
fn a_folder_taken_off_the_library_keeps_its_files() {
    let root = Root::new("folder-menu");
    common::roll(&root, &["A.tif", "B.tif"]);
    let listing = |root: &Root| {
        let mut names: Vec<_> = std::fs::read_dir(root.scans()).unwrap().flatten().map(|e| e.file_name()).collect();
        names.sort();
        names
    };
    let before = listing(&root);
    let steps = ["wait 2000", "context folder Scans", "state menu", "context pick 5", "wait 400", "state unlisted"];
    common::run(&root, &steps, &[]);

    let lines = root.state("menu")["popup"].clone();
    assert_eq!(lines, serde_json::json!(["Open", "Rename…", "Make a Roll", "New Folder Inside", "Show in Finder", "Remove from Library"]), "the folder the library lists can leave it");
    assert_eq!(root.state("menu")["library"], serde_json::json!(["Scans"]), "twin: its row is there before");
    let unlisted = root.state("unlisted");
    let notice = unlisted["notice"].as_str().unwrap_or_default();
    assert!(notice.contains("no longer in the library") && notice.contains("No file was touched"), "said as it goes: {notice}");
    assert_eq!(unlisted["library"], serde_json::json!([]), "its row leaves the column");
    assert_eq!(listing(&root), before, "no file of the folder touched");
}

/// The keys typing `name` in the field that has the focus, after selecting what it holds.
fn typed(name: &str) -> Vec<String> {
    let keys = name.chars().map(|c| if c == ' ' { "stroke space".to_string() } else { format!("stroke {c}") });
    ["stroke cmd-a".to_string()].into_iter().chain(keys).collect()
}

#[test]
fn a_folder_renamed_from_the_library_carries_its_photos_and_the_edits_left_unwritten() {
    let root = Root::new("folder-rename");
    common::roll(&root, &["A.tif", "B.tif"]);
    let opening = ["wait 2000", "edit", "until shown 4000", "set lighting.contrast 0.3", "back", "wait 300", "context folder Scans", "context pick 1"];
    let closing = ["stroke enter", "wait 1500", "state after"];
    let name = typed("Portra 400");
    let steps: Vec<&str> = opening.into_iter().chain(name.iter().map(String::as_str)).chain(closing).collect();
    common::run(&root, &steps, &[]);

    let moved = root.scans().parent().unwrap().join("Portra 400");
    assert!(!root.scans().exists() && moved.join("A.tif").exists() && moved.join("B.tif").exists(), "the folder renamed, its photos in it: {}", root.said());
    assert!((common::kept(&moved.join("A.tif"), "lighting.contrast") - 0.3).abs() < 1e-6, "the edit made before is written and moved with A");
    let after = root.state("after");
    let folder = after["folder"].as_str().unwrap_or_default();
    assert!(folder.ends_with("Portra 400"), "the gallery follows the folder: {folder}");
    assert_eq!(after["library"], serde_json::json!(["Portra 400"]), "the library's row follows it");
}

#[test]
fn a_folder_s_name_left_by_escape_or_taken_renames_nothing() {
    let root = Root::new("folder-rename-refused");
    common::roll(&root, &["A.tif"]);
    std::fs::create_dir(root.scans().parent().unwrap().join("Taken")).unwrap();
    let mut steps: Vec<String> = ["wait 2000", "context folder Scans", "context pick 1"].map(String::from).into();
    steps.extend(typed("Kept"));
    steps.extend(["stroke escape", "wait 300", "state escaped", "context folder Scans", "context pick 1"].map(String::from));
    steps.extend(typed("Taken"));
    steps.extend(["stroke enter", "wait 1200", "state taken"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert!(root.scans().join("A.tif").exists(), "the folder keeps its name and its photo");
    assert!(!root.scans().parent().unwrap().join("Kept").exists(), "Escape renames nothing");
    let taken = std::fs::read_dir(root.scans().parent().unwrap().join("Taken")).unwrap().count();
    assert_eq!(taken, 0, "the folder already there is left as it was");
    let notice = root.state("taken")["notice"].as_str().unwrap_or_default().to_string();
    assert!(notice.contains("could not be renamed"), "a name taken says why: {notice}");
    assert!(root.state("escaped")["notice"].is_null(), "twin: Escape says nothing");
}

#[test]
fn a_new_folder_is_made_inside_and_named_as_typed() {
    let root = Root::new("new-folder");
    common::roll(&root, &["A.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "context folder Scans", "context pick 3", "until renaming 5000", "state made"].map(String::from).into();
    steps.extend(typed("Contact"));
    steps.extend(["stroke enter", "wait 1200", "state named"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let folders: Vec<String> = std::fs::read_dir(root.scans()).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(folders, ["Contact"], "the folder made, then named as typed: {}", root.said());
    assert!(root.state("made")["library"].as_array().is_some_and(|r| r.iter().any(|n| n == "New Folder")), "twin: its row shows as it is made");
    assert!(root.scans().join("A.tif").exists(), "the photo beside it untouched");
}

#[test]
fn a_folder_renamed_keeps_its_photos_history_and_projects() {
    let root = Root::new("folder-rename-follows");
    common::roll(&root, &["A.tif", "B.tif"]);
    let rest = common::kept(&root.scans().join("A.tif"), "lighting.contrast");
    // The project made first, so the one ⌘Z after the rename reaches the edit.
    let mut steps: Vec<String> = ["wait 2000", "select 0", "project new", "wait 300", "edit", "until shown 4000", "set lighting.contrast 0.3", "back"]
        .map(String::from)
        .into();
    steps.extend(["wait 300", "context folder Scans", "context pick 1"].map(String::from));
    steps.extend(typed("Portra"));
    steps.extend(["stroke enter", "wait 1500", "keys cmd-z", "wait 800", "project open 0", "wait 800", "state shown"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let moved = root.scans().parent().unwrap().join("Portra");
    assert!(moved.join("A.tif").exists(), "the folder renamed: {}", root.said());
    let contrast = common::kept(&moved.join("A.tif"), "lighting.contrast");
    assert!((contrast - rest).abs() < 1e-6, "⌘Z after the rename takes the edit back off A where it now lies: {contrast}");
    let shown = root.state("shown");
    assert_eq!(shown["photos"], serde_json::json!(["A.tif"]), "the project still shows A");
    assert!(shown["folder"].as_str().unwrap_or_default().ends_with("Portra"), "found in its new folder: {}", shown["folder"]);
    let members = format!("{:?}", oni_library::project::load(&root.support()).projects);
    assert!(members.contains("Portra/A.tif") && !members.contains("Scans/A.tif"), "the projects file follows: {members}");
}

#[test]
fn a_folder_renamed_in_its_case_alone_takes_it_and_a_rename_waits_for_a_move_under_way() {
    let root = Root::new("folder-rename-case");
    common::roll(&root, &["A.tif", "B.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "context folder Scans", "context pick 1"].map(String::from).into();
    steps.extend(typed("scans"));
    steps.extend(["stroke enter", "wait 1500", "state cased", "select 0", "slow-drive 1500", "menu Remove", "wait 100"].map(String::from));
    steps.extend(["context folder scans", "context pick 1"].map(String::from));
    steps.extend(typed("Portra"));
    steps.extend(["stroke enter", "wait 200", "state busy", "slow-drive 0", "wait 3000"].map(String::from));
    steps.extend(["context folder scans", "context pick 1"].map(String::from));
    steps.extend(typed("Portra"));
    steps.extend(["stroke enter", "wait 1500", "state renamed"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let parent = root.scans().parent().unwrap().to_path_buf();
    let cased = root.state("cased");
    assert!(cased["notice"].is_null(), "a case-only rename is no collision: {}", cased["notice"]);
    assert_eq!(cased["library"], serde_json::json!(["scans"]), "the library's row takes the new case");
    let busy = root.state("busy")["notice"].as_str().unwrap_or_default().to_string();
    assert!(busy.contains("still under way"), "a rename asked while the move runs waits, said so: {busy}");
    assert_eq!(root.state("busy")["notice_title"], "Rename", "under the name of the gesture asked, as 2.0.5 told it");
    assert!(parent.join("Portra").join("B.tif").exists(), "twin: the move landed, the same rename goes through: {}", root.said());
    let names: Vec<String> = std::fs::read_dir(&parent).unwrap().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n == "Scans" || n == "scans"), "the folder renamed, no other left: {names:?}");
}

#[test]
fn ungroup_takes_the_selection_out_of_its_roll_s_group() {
    let root = Root::new("ungroup");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let film = oni_settings::Film::new("Trip");
    for f in &frames {
        let mut s = common::sidecar(f);
        s.film = Some(film.clone());
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    let grouped = common::sidecar(&frames[0]).film.is_some();
    common::run(&root, &["wait 2000", "select 0", "context tile 0", "state menu", "context pick 4", "wait 1200", "back"], &[]);
    let lines = root.state("menu")["popup"].clone();
    assert_eq!(lines[4], "Ungroup", "{lines}");
    assert!(grouped, "a prepared photo stands in its roll's group");
    assert!(common::sidecar(&frames[0]).film.is_none(), "Ungroup takes the photo out of it");
    assert!(common::sidecar(&frames[1]).film.is_some(), "twin: the photo not selected stays in it");
}

#[test]
fn the_trash_s_column_restores_the_photos_picked() {
    let root = Root::new("trash-column");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "keys cmd-backspace", "wait 800", "trash-view", "wait 400", "select 0", "state trashed", "click trash-restore 0.5 0.5", "wait 800", "state restored"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("trashed")["trashed"], serde_json::json!(["A.tif"]), "twin: the photo lies in the ONI Trash first\n{}", root.said());
    assert_eq!(root.state("restored")["trashed"], serde_json::json!([]), "the column's Restore puts the photo picked back");
}

#[test]
fn the_trash_lists_the_photos_every_folder_holds_in_it() {
    let root = Root::new("trash-library");
    common::roll(&root, &["A.tif", "B.tif"]);
    let other = root.scans().join("Other");
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[other.join("C.tif")]);
    let (into, back) = (format!("folder {}", other.display()), format!("folder {}", root.scans().display()));
    let steps = ["wait 2000", &into, "wait 800", "select 0", "keys cmd-backspace", "wait 1200", &back, "wait 800", "select 0", "keys cmd-backspace", "wait 1200"];
    let steps: Vec<&str> = steps.into_iter().chain(["trash-view", "wait 600", "state trash", "trash-view", "wait 400", "state folder"]).collect();
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("trash")["shown_photos"], serde_json::json!(["A.tif", "C.tif"]), "the other folder's photo in the trash too\n{}", root.said());
    assert_eq!(root.state("folder")["shown_photos"], serde_json::json!(["B.tif"]), "twin: closed, the folder shows its own photos left");
}

#[test]
fn restore_all_puts_every_photo_of_the_trash_back() {
    let root = Root::new("trash-all");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0 2", "keys cmd-backspace", "wait 800", "trash-view", "wait 400", "state trashed", "restore-all", "wait 800", "state restored"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("trashed")["trashed"], serde_json::json!(["A.tif", "C.tif"]), "twin: two photos lie in the ONI Trash first\n{}", root.said());
    assert_eq!(root.state("restored")["trashed"], serde_json::json!([]), "Restore All puts them all back, none picked");
}

#[test]
fn the_folder_menu_makes_a_roll_and_a_folder_again() {
    let root = Root::new("make-roll");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "context folder Scans", "state folder", "context pick 2", "wait 600", "context folder Scans", "state roll", "context pick 2", "wait 600"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("folder")["popup"][2], "Make a Roll", "twin: a plain folder offers to become a roll\n{}", root.said());
    assert_eq!(root.state("roll")["popup"][2], "Back to a Folder", "the folder made a roll offers to go back");
    let marker = oni_library::folders::roll(&root.scans().to_string_lossy());
    assert!(marker.is_none(), "Back to a Folder takes the roll's marker away: {marker:?}");
}

/// A folder beside the scans holding one prepared photo, opened once so the library lists it and the index knows it.
fn listed_beside(root: &Root, name: &str) -> std::path::PathBuf {
    common::roll(root, &["A.tif"]);
    // A library read from its file is the one written back, as a person's is.
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    let other = root.scans().parent().unwrap().join(name);
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[other.join("C.tif")]);
    let (into, back) = (format!("folder {}", other.display()), format!("folder {}", root.scans().display()));
    common::run(root, &["wait 2000", &into, "wait 1200", &back, "wait 800", "state listed"], &[]);
    other
}

#[test]
fn a_folder_gone_is_located_where_its_photos_went() {
    let root = Root::new("locate");
    let other = listed_beside(&root, "Other");
    let moved = other.parent().unwrap().join("Moved");
    std::fs::rename(&other, &moved).unwrap();
    let locate = format!("context locate {} {}", other.display(), moved.display());
    let steps = ["wait 2000", "context folder Other", "state gone", "keys escape", "context folder Scans", "state here", "keys escape", &locate, "wait 1500", "state located"];
    common::run(&root, &steps, &[]);
    let menu = |name: &str| root.state(name)["popup"].clone();
    let off = |name: &str| root.state(name)["popup_off"].clone();
    let gone = ["Open", "Locate…", "Rename…", "Make a Roll", "New Folder Inside", "Show the Parent Folder", "Remove from Library…"];
    assert_eq!(menu("gone"), serde_json::json!(gone), "a folder gone offers Locate\n{}", root.said());
    // What would write in it is shown out of reach while it is gone, Locate… within it.
    assert_eq!(off("gone"), serde_json::json!(["Rename…", "Make a Roll", "New Folder Inside"]), "its writing lines greyed");
    assert!(!menu("here").as_array().unwrap().contains(&serde_json::json!("Locate…")), "twin: a folder there offers none");
    assert_eq!(off("here"), serde_json::json!([]), "twin: a folder there greys no line");
    let located = root.state("located");
    assert!(located["notice"].as_str().unwrap_or_default().contains("1 photo of 1 recognised"), "said as it follows: {}", located["notice"]);
    let library = located["library"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(library.contains(&"Moved".into()) && !library.contains(&"Other".into()), "the library follows the folder: {library:?}");
}

#[test]
fn a_folder_gone_leaves_the_library_once_forgotten() {
    let root = Root::new("forget");
    let other = listed_beside(&root, "Other");
    std::fs::remove_dir_all(&other).unwrap();
    let forget = format!("context forget {}", other.display());
    common::run(&root, &["wait 2000", "state before", &forget, "wait 1200", "state forgotten"], &[]);
    assert!(root.state("before")["library"].as_array().unwrap().contains(&serde_json::json!("Other")), "twin: the library lists it gone first\n{}", root.said());
    let forgotten = root.state("forgotten");
    assert!(!forgotten["library"].as_array().unwrap().contains(&serde_json::json!("Other")), "the folder gone leaves the library: {}\n{}", forgotten["library"], root.said());
    assert!(root.scans().join("A.tif").exists(), "no other file touched");
}
