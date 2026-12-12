//! The menu bar's keys and titles, the report's cap, Settings' Sharing switch, and a tree row's menu in the editor
//! acting on its own photo alone, the open one left as it was.

use crate::common::{self, Root};
use serde_json::{Value, json};
use std::path::Path;

const EXPOSURE: &str = "lighting.exposure";

/// The item `name` of the menu `menu` as the bar lays it.
fn item<'a>(state: &'a Value, menu: &str, name: &str) -> Option<&'a Value> {
    let items = state["menus"].as_array()?.iter().find(|m| m["name"] == menu)?["items"].as_array()?;
    items.iter().find(|i| i["name"] == name)
}

/// Each `live` step's answer, in turn.
fn lived(state: &Value) -> Vec<(String, bool)> {
    serde_json::from_value(state["live"].clone()).unwrap_or_default()
}

/// The open photo as the editor shows it.
fn open(state: &Value) -> (bool, String) {
    (state["editing"] == true, state["photo"].as_str().unwrap_or_default().to_string())
}

/// The photos of `frames` set in one roll's group, as a roll prepared together stands.
fn grouped(frames: &[std::path::PathBuf]) {
    let film = oni_settings::Film::new("Trip");
    for f in frames {
        let mut s = common::sidecar(f);
        s.film = Some(film.clone());
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
}

#[test]
fn a_plain_key_lays_its_medal_once_and_none_while_a_field_is_typed_in() {
    let root = Root::new("menus-plain-keys");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "live Silver", "stroke 1", "wait 800", "state gold", "menu ReportProblem", "wait 500", "live Silver", "stroke 2", "wait 800", "state typed"];
    common::run(&root, &steps, &[]);

    let gold = root.state("gold");
    assert_eq!(gold["medals"]["A.tif"], "Gold", "1 lays Gold on the selection: {}\n{}", gold["medals"], root.said());
    assert_eq!(gold["claimed"], json!([true]), "the window claims the key, so the menu item printing it never acts on it again");
    assert_eq!(item(&gold, "Labels", "Gold").map(|i| i["key"].clone()), Some(json!("1")), "the menu prints the key: {}", gold["menus"]);
    assert_eq!(item(&gold, "Labels", "None").map(|i| i["key"].clone()), Some(json!("0")), "twin: each item prints its own key");
    let typed = root.state("typed");
    assert_eq!(typed["report_message"], "2", "the field typed in takes the key");
    assert_eq!(typed["medals"]["A.tif"], "Gold", "and no medal is laid: {}", typed["medals"]);
    let live = lived(&typed);
    assert_eq!(live, [("Silver".to_string(), true), ("Silver".to_string(), false)], "the item stands live until a field is typed in");
}

#[test]
fn paste_to_roll_counts_the_photos_it_reaches_and_waits_for_a_copy() {
    let root = Root::new("menus-paste-roll");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "live PasteToRoll", "state bare", "keys cmd-c", "wait 600", "click copy-commit 0.5 0.5", "wait 600",
        "live PasteToRoll", "state copied",
    ];
    common::run(&root, &steps, &[]);

    let bare = root.state("bare");
    assert!(item(&bare, "Settings", "Paste to Roll").is_some(), "nothing copied, the item names no count: {}\n{}", bare["menus"], root.said());
    let copied = root.state("copied");
    assert!(item(&copied, "Settings", "Paste to 3 Photos of the Roll").is_some(), "the open photo and the two of its roll: {}", copied["menus"]);
    assert!(item(&copied, "Settings", "Paste to Roll").is_none(), "twin: the bare title is gone");
    assert_eq!(lived(&copied), [("PasteToRoll".to_string(), false), ("PasteToRoll".to_string(), true)], "live once a copy lies on the board");
}

#[test]
fn the_report_s_message_stops_at_its_cap_while_typed() {
    let root = Root::new("menus-report-cap");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 1500", "menu ReportProblem", "wait 500", "stroke x 5001", "wait 500", "state capped"], &[]);
    let message = root.state("capped")["report_message"].as_str().map(|m| m.chars().count());
    assert_eq!(message, Some(5000), "the field takes 5000 characters and no more\n{}", root.said());
    assert_ne!(message, Some(5001), "twin: the last key is refused");
}

#[test]
fn settings_sharing_switch_shows_the_choice_its_invitation_writes() {
    let root = Root::new("menus-sharing");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 1500", "menu OpenSettings", "wait 400", "state before", "setting invite 0", "wait 300", "state flipped"], &[]);
    let before = root.state("before")["sharing"].as_bool();
    let flipped = root.state("flipped")["sharing"].as_bool();
    assert!(before.is_some(), "the sheet shows the switch\n{}", root.said());
    assert_eq!(flipped, before.map(|b| !b), "the switch shows the choice just written");
    assert_eq!(flipped, root.state("flipped")["invite"].as_bool(), "twin: the invitation reads the same preference");
}

/// Copy Settings… on a row reads that row's photo, Paste Settings… on another lays it there alone.
#[test]
fn a_row_s_copy_and_paste_in_the_editor_leave_the_open_photo_as_it_was() {
    let root = Root::new("menus-row-paste");
    let photos = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 0.5", "walk 1", "until shown 20000", "set lighting.exposure 0.75", "walk -1",
        "until shown 20000", "context tile 1", "context pick 1", "wait 600", "state asked", "click copy-commit 0.5 0.5", "wait 600", "context tile 2", "state menu",
        "context pick 2", "wait 1500", "state pasted",
    ];
    common::run(&root, &steps, &[]);

    let asked = root.state("asked");
    assert_eq!(open(&asked), (true, "A.tif".into()), "the row's menu opens nothing\n{}", root.said());
    assert!(!asked["copying"]["asked"].is_null(), "Copy Settings… asks its boxes: {}", asked["copying"]);
    let menu = root.state("menu");
    let lines: Vec<&str> = menu["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    assert_eq!((lines.first().copied(), lines.get(2).copied()), (Some("Edit"), Some("Paste Settings")), "{lines:?}");
    let pasted = root.state("pasted");
    assert_eq!(open(&pasted), (true, "A.tif".into()), "the open photo stays open");
    assert_eq!(pasted["values"][EXPOSURE], 0.5, "and as it was");
    assert_eq!(common::kept(&photos[2], EXPOSURE), 0.75, "C takes the row's copy, B's\n{}", root.said());
    assert_ne!(common::kept(&photos[2], EXPOSURE), 0.5, "twin: never the open photo's");
    assert_eq!((common::kept(&photos[0], EXPOSURE), common::kept(&photos[1], EXPOSURE)), (0.5, 0.75), "A and B keep theirs");
}

/// Ungroup, Move to ONI Trash, New Project, Add to Project and Remove from Project on a row land on its photo alone.
#[test]
fn a_row_s_menu_in_the_editor_groups_trashes_and_files_its_own_photo() {
    let root = Root::new("menus-row-file");
    let photos = common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    grouped(&photos);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "context tile 1", "context pick 4", "wait 1200", "state ungrouped", "context tile 3", "context pick 9",
        "wait 1500", "state trashed", "context tile 2", "context pick 5", "wait 600", "context tile 1", "context pick 6", "context sub 0", "wait 600",
        "project fold 0", "wait 300", "state added", "context tile 2", "context pick 7", "context sub 0", "wait 600", "state removed",
    ];
    common::run(&root, &steps, &[]);

    assert!(common::sidecar(&photos[1]).film.is_none(), "Ungroup takes the row's photo out of its group\n{}", root.said());
    assert!(common::sidecar(&photos[0]).film.is_some() && common::sidecar(&photos[2]).film.is_some(), "twin: the open photo and the others stay in it");
    let trashed = root.state("trashed");
    assert_eq!(trashed["trashed"], json!(["D.tif"]), "the row's photo goes to the ONI Trash\n{}", root.said());
    assert_eq!(open(&trashed), (true, "A.tif".into()), "the editor stays on the open photo");
    let tree = |n: &str| -> Vec<String> {
        let mut rows: Vec<String> = root.state(n)["project_tree"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect();
        rows.sort();
        rows
    };
    assert_eq!(tree("added"), ["B.tif", "C.tif", "Project 1"], "New Project takes C, Add to Project B, never the open A");
    assert_eq!(tree("removed"), ["B.tif", "Project 1"], "Remove from Project takes C out alone");
    let members = oni_library::project::load(&root.support()).projects[0].members.clone();
    let names: Vec<String> = members.iter().filter_map(|m| m.path.as_deref()).map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["B.tif"], "the file holds what the column shows");
    assert_eq!(open(&root.state("removed")), (true, "A.tif".into()), "twin: A was open through every line");
}

/// Export… on a row opens the sheet on its photo, the open one left open; Move into a New Roll… moves the row's photo
/// alone.
#[test]
fn a_row_s_export_and_new_roll_in_the_editor_reach_its_own_photo() {
    let root = Root::new("menus-row-roll");
    let photos = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "context tile 2", "context pick 6", "wait 800", "state exported", "export-sheet", "wait 400",
        "context tile 1", "context pick 3", "wait 1200", "state asked", "click ask-key-0 0.5 0.5", "wait 2500", "state moved",
    ];
    common::run(&root, &steps, &[]);

    let exported = root.state("exported");
    assert_eq!((open(&exported), exported["sheets"]["export"].clone()), ((true, "A.tif".into()), json!(true)), "Export… opens the sheet alone\n{}", root.said());
    let made: Vec<_> = std::fs::read_dir(root.scans()).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    assert_eq!(made.len(), 1, "one roll folder made: {made:?}\n{}", root.said());
    assert!(made[0].join("B.tif").exists() && !photos[1].exists(), "the row's photo moved into it");
    assert!(photos[0].exists() && photos[2].exists(), "twin: the open photo and the other stay");
    let moved = root.state("moved");
    assert_eq!(open(&moved), (true, "A.tif".into()), "the editor keeps the open photo\n{}", root.said());
    assert_eq!(moved["shown_photos"], json!(["A.tif", "C.tif"]), "its folder shown, the moved photo gone from it");
}

/// A row's Copy Settings… sheet with no box ticked takes no press on Copy, holds the keys and the menus while it
/// stands, closes on Escape, and holds no photo after it: the next gesture reaches the open photo, never the row's.
#[test]
fn a_row_s_copy_sheet_holds_the_keys_and_no_photo_once_closed() {
    let root = Root::new("menus-row-copy-bare");
    common::roll(&root, &["A.tif", "B.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_engine::preferences::Preferences::load(&root.support()).set(oni_engine::preferences::COPY_CARRIES, json!(["levelsGlobal"])).unwrap();
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", "select 0", "edit", "until shown 20000", "context tile 1", "context pick 1", "wait 600",
        "click copy-carry-lighting 0.03 0.5", "wait 300",
        "click copy-commit 0.5 0.5", "wait 400", "live Remove", "keys cmd-backspace", "wait 800", "state pressed", "stroke escape", "wait 400", "live Remove",
        "state closed", "menu Remove", "wait 1500", "state trashed",
    ];
    common::run(&root, &steps, &[]);

    let pressed = root.state("pressed");
    assert_eq!(pressed["copying"]["asked"], json!([]), "Copy greyed takes no press, the sheet stays\n{}", root.said());
    assert_eq!((open(&pressed), pressed["trashed"].clone()), ((true, "A.tif".into()), json!([])), "⌘⌫ under the sheet moves nothing");
    let closed = root.state("closed");
    assert!(closed["copying"]["asked"].is_null(), "Escape closes the sheet: {}", closed["copying"]);
    assert_eq!(open(&closed), (true, "A.tif".into()), "and leaves the editor where it stood");
    assert_eq!(lived(&closed), [("Remove".to_string(), false), ("Remove".to_string(), true)], "the menus dark under the sheet alone");
    let trashed = root.state("trashed");
    assert_eq!(trashed["trashed"], json!(["A.tif"]), "Move to ONI Trash reaches the open photo\n{}", root.said());
    assert_ne!(trashed["trashed"], json!(["B.tif"]), "twin: never the row's the sheet was asked on");
}

/// Once a photo's menu goes, by Escape or by a line, the window holds the keys again: an arrow walks, ⌘Z stands live.
#[test]
fn the_keys_come_back_to_the_window_once_a_menu_goes() {
    let root = Root::new("menus-keys-back");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 0.5", "wait 400", "context canvas", "wait 300", "context key escape",
        "wait 300", "live Undo", "stroke right", "until shown 20000", "state escaped", "context canvas", "wait 300", "context pick 7", "wait 600", "live Undo",
        "stroke right", "until shown 20000", "state chosen",
    ];
    common::run(&root, &steps, &[]);

    let escaped = root.state("escaped");
    assert_eq!(open(&escaped), (true, "B.tif".into()), "→ walks once Escape closed the menu\n{}", root.said());
    let chosen = root.state("chosen");
    assert_eq!(open(&chosen), (true, "C.tif".into()), "and once a line was chosen\n{}", root.said());
    assert_eq!(chosen["claimed"], json!([true, true]), "the window claims both arrows");
    assert_eq!(lived(&chosen), [("Undo".to_string(), true), ("Undo".to_string(), true)], "⌘Z's item stands live after each");
    assert_ne!(open(&escaped).1, "A.tif", "twin: the photo moved");
}

/// A copy laid in an earlier launch is the board's in the next: Paste Settings and Paste to Roll stand live, counted.
#[test]
fn a_copy_from_an_earlier_launch_pastes_in_the_next() {
    let root = Root::new("menus-board-relaunch");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    common::run(&root, &["wait 2000", "select 0", "edit", "until shown 20000", "keys cmd-c", "wait 600", "click copy-commit 0.5 0.5", "wait 600", "state first"], &[]);
    assert_eq!(root.state("first")["copying"]["board"], true, "the copy lies on the board\n{}", root.said());
    common::run(&root, &["wait 2000", "select 1", "live PasteSettings", "edit", "until shown 20000", "wait 300", "live PasteToRoll", "state second"], &[]);

    let second = root.state("second");
    assert_eq!(lived(&second), [("PasteSettings".to_string(), true), ("PasteToRoll".to_string(), true)], "both live\n{}", root.said());
    assert!(item(&second, "Settings", "Paste to 3 Photos of the Roll").is_some(), "counted: {}", second["menus"]);
    assert!(item(&second, "Settings", "Paste to Roll").is_none(), "twin: the bare title is gone");
    let app: Vec<&str> = second["menus"][0]["items"].as_array().unwrap().iter().filter_map(|i| i["name"].as_str()).collect();
    assert_eq!(app, ["About ONI", "Settings…", "Services", "Hide ONI", "Hide Others", "Show All", "Quit ONI"], "the app's menu, the system's lines with it");
    assert_eq!(item(&second, "ONI", "Hide Others").map(|i| i["key"].clone()), Some(json!("alt-cmd-h")), "⌥⌘H hides the others");
}

/// Undo, Redo and Paste Settings stand greyed with nothing done and nothing copied; a step and a copy light them, and a
/// field typed in greys every item that acts on the photos behind it.
#[test]
fn the_items_on_the_photos_wait_for_a_step_a_copy_and_the_keys() {
    let root = Root::new("menus-history-board");
    common::roll(&root, &["A.tif", "B.tif"]);
    let lives = ["live Undo", "live Redo", "live PasteSettings", "live Remove", "live CopySettings"];
    let steps = [&["wait 2000", "select 0"][..], &lives, &["stroke 1", "wait 600", "keys cmd-c", "wait 600", "click copy-commit 0.5 0.5", "wait 600"], &lives,
        &["focus-info body", "wait 300"], &lives, &["state lived"]].concat();
    common::run(&root, &steps, &[]);

    let names = ["Undo", "Redo", "PasteSettings", "Remove", "CopySettings"];
    let row = |on: [bool; 5]| names.iter().zip(on).map(|(n, on)| (n.to_string(), on)).collect::<Vec<_>>();
    let lived = lived(&root.state("lived"));
    assert_eq!(lived.len(), 15, "{lived:?}\n{}", root.said());
    assert_eq!(lived[..5], row([false, false, false, true, true]), "nothing done nor copied");
    assert_eq!(lived[5..10], row([true, false, true, true, true]), "a medal laid and a copy made");
    assert_eq!(lived[10..], row([false; 5]), "a field typed in holds them all");
    assert_ne!(lived[5..10], row([false, false, false, true, true]), "twin: the step and the copy light Undo and Paste");
}

/// Edit on a row's menu in the editor opens that row's photo; the open photo's own row offers none.
#[test]
fn a_row_s_edit_in_the_editor_opens_its_photo() {
    let root = Root::new("menus-row-edit");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "context tile 0", "state own", "context key escape", "context tile 2", "state row", "context pick 0",
        "until shown 20000", "wait 300", "state opened",
    ];
    common::run(&root, &steps, &[]);

    let first = |n: &str| root.state(n)["popup"][0].as_str().map(String::from);
    assert_eq!(first("own").as_deref(), Some("Copy Settings…"), "the open photo's row has nothing to open\n{}", root.said());
    assert_eq!(first("row").as_deref(), Some("Edit"), "another row's menu opens with Edit");
    let opened = root.state("opened");
    assert_eq!(open(&opened), (true, "C.tif".into()), "Edit opens the row's photo\n{}", root.said());
    assert_ne!(open(&opened).1, "A.tif", "twin: the photo open before is left");
}

/// Export… on a row writes that row's photo as its sidecar keeps it, the open photo left open as it was.
#[test]
fn a_row_s_export_in_the_editor_writes_its_photo_without_opening_it() {
    let root = Root::new("menus-row-export");
    common::roll(&root, &["A.tif", "B.tif"]);
    let into = format!("export {}", root.scans().join("Out").join("B.tif").display());
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 0.5", "wait 300", "context tile 1", "context pick 6", "wait 1500",
        "state sheet", &into, "until exported 8000", "wait 400", "state written",
    ];
    common::run(&root, &steps, &[]);

    let sheet = root.state("sheet");
    assert_eq!(open(&sheet), (true, "A.tif".into()), "the row's Export… opens nothing\n{}", root.said());
    assert_eq!(sheet["export"]["lines"]["rows"][0]["name"], "B", "the sheet stands on the row's photo: {}", sheet["export"]["lines"]);
    assert!(root.scans().join("Out").join("B.tif").exists(), "the row's photo is written\n{}", root.said());
    // Twin: the open photo is neither written nor moved.
    assert!(!root.scans().join("Out").join("A.tif").exists());
    let written = root.state("written");
    assert_eq!((open(&written), written["values"][EXPOSURE].clone()), ((true, "A.tif".into()), json!(0.5)), "A stays open as it was");
}
