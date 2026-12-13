//! The library column's trees: beside a photo the archive's, following the photo open and holding its roll at the top,
//! its layout picked and kept; the ONI Trash folding onto its folders and restoring one; the folders taking the keys.

use crate::common::{self, Root};
use serde_json::Value;
use std::path::PathBuf;

/// A roll of `n` prepared frames in `folder` under the scans.
fn roll(root: &Root, folder: &str, n: usize) -> Vec<PathBuf> {
    let at = root.scans().join(folder);
    std::fs::create_dir_all(&at).unwrap();
    let frames: Vec<PathBuf> = (0..n).map(|i| at.join(format!("F{i}.tif"))).collect();
    frames.iter().for_each(|f| oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8));
    common::prepared(&frames);
    frames
}

fn rows(tree: &Value) -> Vec<Value> {
    tree["rows"].as_array().cloned().unwrap_or_default()
}

#[test]
fn beside_a_photo_the_archive_follows_it_holds_its_roll_and_keeps_its_layout() {
    let root = Root::new("column-archive");
    // Rolls longer than the column is tall, so the photo open's roll reaches its top.
    roll(&root, "2024/Roll A", 20);
    roll(&root, "2024/Roll B", 20);
    let steps = [
        "wait 2500", "state bands", "select 39", "edit", "until shown 8000", "wait 900", "state last", "walk -39", "wait 900", "state first",
        "context library archive", "context pick 0", "wait 400", "state names",
        "context library pick 5 cmd", "wait 600", "state joined", "context library pick 5 cmd", "wait 600", "state left",
    ];
    common::run(&root, &steps, &[]);
    let bands = root.state("bands")["bands"].as_array().cloned().unwrap_or_else(|| panic!("a folder of rolls\n{}", root.said()));
    let last_roll = bands.last().and_then(|b| b["title"].as_str()).unwrap().to_string();

    let last = root.state("last")["column"]["archive"].clone();
    let laid: Vec<(String, u64)> = rows(&last).iter().filter(|r| r["depth"].as_u64() < Some(3)).map(|r| (r["title"].as_str().unwrap().into(), r["depth"].as_u64().unwrap())).collect();
    assert!(laid.starts_with(&[("Scans".into(), 0), ("2024".into(), 1)]), "the folder shown heads its folders: {laid:?}\n{}", root.said());
    assert_eq!(laid.iter().filter(|(_, d)| *d == 2).count(), 2, "both rolls a level under their folder: {laid:?}");
    assert_eq!(rows(&last).iter().filter(|r| r["selected"] == true).count(), 1, "the photo open lit alone: {last}");
    assert_eq!(last["layout"], "pairs", "beside a photo, two a row at first");
    assert!(last["top"].as_f64().unwrap() > 0.0, "the tree scrolled to the photo open, far down: {last}");
    assert_eq!(last["pinned"]["title"], last_roll.as_str(), "the photo's roll held at the top: {last}");

    let first = root.state("first")["column"]["archive"].clone();
    assert!(first["top"].as_f64() < last["top"].as_f64(), "twin: the first photo's row lies higher: {first}");
    assert_ne!(first["pinned"]["title"], last["pinned"]["title"], "twin: another roll, or none, held for the first photo: {first}");

    let names = root.state("names")["column"].clone();
    assert_eq!(names["archive"]["layout"], "list", "Names only picked: {names}");
    assert!(rows(&names["archive"]).iter().all(|r| r["height"] == 32.0), "every row a name's height: {names}");
    assert!(rows(&last).iter().any(|r| r["height"].as_f64() > Some(32.0)), "twin: two a row, the photos stand taller");
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("preferences.json")).unwrap()).unwrap();
    assert_eq!(kept["sidebarLayout.editor"], "list", "the layout kept for the next launch");
    assert_eq!(names["layouts"][0], "list", "twin: the gallery's own layout untouched");

    let lit = |name: &str| rows(&root.state(name)["column"]["archive"]).iter().filter(|r| r["selected"] == true).count();
    assert_eq!((root.state("joined")["together"].clone(), lit("joined")), (Value::Bool(true), 2), "⌘ adds a photo, shown together");
    assert_eq!((root.state("left")["together"].clone(), lit("left")), (Value::Bool(false), 1), "twin: ⌘ again takes it out");
}

#[test]
fn a_command_press_in_the_archive_takes_out_any_photo_the_open_one_included() {
    let root = Root::new("column-command");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 8000", "wait 600", "state alone", "context library pick 2 cmd", "wait 900", "state two",
        "context library pick 1 cmd", "wait 900", "state out", "context library pick 2 cmd", "wait 900", "state emptied",
    ];
    common::run(&root, &steps, &[]);
    let open = |name: &str| (root.state(name)["open"].clone(), root.state(name)["together"].clone());
    assert_eq!(open("alone"), (serde_json::json!(["A.tif"]), Value::Bool(false)), "rows: {}\n{}", root.state("alone")["column"]["archive"], root.said());
    assert_eq!(open("two"), (serde_json::json!(["A.tif", "B.tif"]), Value::Bool(true)), "⌘ adds a photo, shown together");
    assert_eq!(open("out"), (serde_json::json!(["B.tif"]), Value::Bool(false)), "⌘ takes the open photo out as any other");
    let emptied = root.state("emptied");
    assert_eq!((open("emptied"), &emptied["editing"]), ((serde_json::json!(["B.tif"]), Value::Bool(false)), &Value::Bool(true)), "twin: the last photo taken out stays open alone");
}

#[test]
fn the_trash_folds_onto_its_folders_and_restores_one_from_its_menu() {
    let root = Root::new("column-trash");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "keys cmd-backspace", "wait 1200", "state trashed", "click oni-trash-fold 0.5 0.5", "wait 400", "state open",
        "context library trash 0", "context pick 1", "wait 1200", "state restored",
    ];
    common::run(&root, &steps, &[]);
    let trashed = root.state("trashed")["column"]["trash"].clone();
    assert_eq!((trashed["count"].as_u64(), trashed["open"].as_bool()), (Some(2), Some(false)), "twin: the trash holds two, folded: {trashed}\n{}", root.said());
    let open = root.state("open")["column"]["trash"].clone();
    assert_eq!(open["open"], true, "its chevron unfolds it: {open}");
    let folders: Vec<_> = open["folders"].as_array().into_iter().flatten().map(|f| (f["name"].clone(), f["count"].clone())).collect();
    assert_eq!(folders, [(serde_json::json!("Scans"), serde_json::json!(2))], "the folder its photos left, with their count: {open}");
    let restored = root.state("restored");
    assert_eq!(restored["trashed"], serde_json::json!([]), "the folder's Restore puts its photos back\n{}", root.said());
    assert_eq!(restored["notice"], "Restore\n2 photos of “Scans” are back in their folder.", "said by its folder, as 2.0.5 told it");
    assert_eq!(restored["notice_key"], "Undo", "with the Undo that sends them back");
    assert!(frames.iter().all(|f| common::loaded(f).trashed_at.is_none()), "no sidecar keeps a mark");
}

#[test]
fn the_folders_take_the_keys_after_a_press_and_give_them_back() {
    let root = Root::new("column-keys");
    roll(&root, "One", 1);
    roll(&root, "Two", 1);
    let steps = [
        "wait 2000", "click nav-1 0.5 0.5", "wait 300", "state pressed", "stroke right", "wait 800", "stroke down", "wait 300", "state walked",
        "keys down", "wait 300", "state given",
    ];
    common::run(&root, &steps, &[]);
    let (pressed, walked) = (root.state("pressed")["column"].clone(), root.state("walked")["column"].clone());
    assert_eq!((pressed["picked"].as_str(), pressed["ringed"].as_bool()), (Some("Scans"), Some(false)), "a press picks, rings nothing: {pressed}\n{}", root.said());
    assert_eq!(walked["picked"], "One", "the arrows walk into the folder unfolded: {walked}");
    assert_eq!(walked["ringed"], true, "a key rings the row it stands on");
    assert_eq!(root.state("given")["column"]["picked"], "One", "twin: a key where the window holds them walks the photos, not the folders");
}

#[test]
fn the_projects_lay_on_the_archive_s_frames_their_layout_their_own() {
    let root = Root::new("column-projects");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "project new", "wait 600", "project rename Trip", "wait 400", "project tab on", "wait 600", "project fold 0", "wait 400", "state open",
        "context library projects", "context pick 1", "wait 400", "state pairs", "context library projects", "context pick 4", "wait 400", "state folded",
    ];
    common::run(&root, &steps, &[]);
    let open = root.state("open")["column"]["projects"].clone();
    let titles = |t: &Value| rows(t).iter().map(|r| r["title"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    assert_eq!(titles(&open), ["Trip", "A.tif", "B.tif", "C.tif"], "the project, its photos a level down: {open}\n{}", root.said());
    assert_eq!(open["layout"], "list", "in the gallery, names at first");
    let pairs = root.state("pairs")["column"]["projects"].clone();
    assert_eq!(pairs["layout"], "pairs", "two a row picked: {pairs}");
    assert!(rows(&pairs).iter().any(|r| r["height"].as_f64() > Some(32.0)), "twin: the photos stand as tiles");
    assert_eq!(titles(&root.state("folded")["column"]["projects"]), ["Trip"], "Fold every folder leaves the project's row alone");
}

#[test]
fn a_project_dragged_onto_another_lands_above_it_a_drop_in_place_writes_nothing_and_return_renames() {
    let root = Root::new("column-reorder");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "select 0", "project new", "wait 400", "project rename First", "select 1", "project new", "wait 400", "project rename Second",
        "project tab on", "wait 600", "state before", "drop project-0 project-1", "wait 600", "state moved", "drop project-0 project-1", "wait 600", "state kept",
        "undo", "wait 600", "state undone", "click project-0 0.5 0.5", "wait 300", "stroke enter", "wait 300", "state renaming",
    ];
    common::run(&root, &steps, &[]);
    let file = oni_library::project::load(&root.support()).projects;
    let titles = |name: &str| rows(&root.state(name)["column"]["projects"]).iter().map(|r| r["title"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    let before = titles("before");
    assert_eq!(before, ["Second", "First"], "the newest first: {before:?}\n{}", root.said());
    assert_eq!(titles("moved"), ["First", "Second"], "the first lands above the second");
    // Twin: dropped just above where it already stands, nothing moves.
    assert_eq!(titles("kept"), ["First", "Second"]);
    assert_ne!(titles("kept"), before);
    // A place is no step: the Undo key takes back the second's making, the step before the drop.
    assert_eq!(titles("undone"), ["First"], "the Undo key skips the place");
    let first = file.iter().find(|p| p.name == "First").expect("the first kept");
    assert!(first.manual_order.is_some(), "the place written on the project dragged alone: {file:?}");
    assert_eq!(file.len(), 1, "twin: the second's making undone");
    assert_eq!(root.state("renaming")["column"]["project_renaming"], true, "Return on the tree pressed renames its project");
    assert_eq!(root.state("kept")["column"]["project_renaming"], false, "twin: no field before it");
    assert_eq!(root.state("renaming")["editing"], false, "the gallery stays, no photo opened by the Return");
}
