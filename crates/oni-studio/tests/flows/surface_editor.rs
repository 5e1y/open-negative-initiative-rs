//! The editor beside the Projects tab: no tab, listing, filter or undo changes the photo it shows, kept apart where the
//! gallery leaves it out; a move into a new roll on the projects carries their bands and the archive under them.

use crate::common::{self, Root};
use serde_json::{Value, json};

fn names(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}

/// The gallery's bands as (title, photos by name).
fn bands(state: &Value) -> Vec<(String, Vec<String>)> {
    state["bands"].as_array().into_iter().flatten().map(|b| (b["title"].as_str().unwrap_or_default().to_string(), names(&b["photos"]))).collect()
}

fn band(title: &str, photos: &[&str]) -> (String, Vec<String>) {
    (title.to_string(), photos.iter().map(|p| p.to_string()).collect())
}

/// Whether `state` shows the editor open on `photo`.
fn open_on(state: &Value, photo: &str) -> bool {
    state["editing"] == true && state["photo"] == photo
}

#[test]
fn a_tab_pressed_beside_a_photo_keeps_it_open_where_no_project_holds_it() {
    let root = Root::new("surface-editor-tabs");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "project rename Trip", "wait 400", "select 2", "edit", "until editing 3000", "wait 600",
        "state open", "project tab on", "wait 800", "state surface", "project tab off", "wait 800", "state archive", "project tab on", "wait 800", "back",
        "wait 600", "state gallery",
    ];
    common::run(&root, &steps, &[]);

    assert!(open_on(&root.state("open"), "C.tif"), "C, in no project, open\n{}", root.said());
    let surface = root.state("surface");
    assert!(open_on(&surface, "C.tif") && surface["project"] == true, "the Projects tab beside C keeps it open: {surface}");
    assert_eq!(bands(&surface), [band("Trip", &["A.tif", "B.tif"]), band("Scans", &["C.tif"])], "C apart, under its roll's name");
    let archive = root.state("archive");
    assert!(open_on(&archive, "C.tif"), "back on the Archive's tab, C still open");
    assert_eq!(names(&archive["photos"]), ["A.tif", "B.tif", "C.tif"], "the archive as it was, C once");
    let gallery = root.state("gallery");
    assert_eq!((gallery["editing"].clone(), names(&gallery["photos"])), (json!(false), vec!["A.tif".to_string(), "B.tif".to_string()]), "twin: the gallery lays Trip alone");
}

#[test]
fn the_open_photo_taken_from_its_project_stays_open_and_the_gestures_act_on_it() {
    let root = Root::new("surface-editor-removed");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "project rename Trip", "wait 400", "project tab on", "wait 800", "tap 1", "edit",
        "until editing 3000", "wait 600", "state open", "project remove", "wait 600", "state removed", "keys cmd-backspace", "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    assert!(open_on(&root.state("open"), "B.tif"), "B of Trip open\n{}", root.said());
    let removed = root.state("removed");
    assert!(open_on(&removed, "B.tif"), "B left Trip yet stays open: {removed}");
    let file = oni_library::project::load(&root.support());
    assert_eq!(file.projects.iter().map(|p| p.members.len()).collect::<Vec<_>>(), [1], "Trip keeps A alone");
    let trashed = |i: usize| common::loaded(&frames[i]).trashed_at.is_some();
    assert!(trashed(1), "⌘⌫ marks B, the photo on screen");
    assert!(!trashed(0), "twin: A, which the listing laid where B stood, stays untouched");
}

#[test]
fn the_roll_tab_keeps_the_open_photo_s_roll_as_the_projects_tab_shows() {
    let root = Root::new("surface-editor-roll");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "select 0", "project new", "wait 400", "select 0", "edit", "until editing 3000", "wait 600", "state archive", "project tab on",
        "wait 800", "state surface", "back", "wait 400", "project tab off", "wait 800", "state gallery",
    ];
    common::run(&root, &steps, &[]);

    assert!(root.state("archive")["roll_scope"].is_object(), "A, prepared, reads its roll\n{}", root.said());
    let surface = root.state("surface");
    assert!(open_on(&surface, "A.tif") && surface["roll_scope"].is_object(), "the Projects tab leaves A's roll as it was: {surface}");
    assert!(root.state("gallery")["roll_scope"].is_null(), "twin: the gallery laid with no photo open reads no roll");
}

#[test]
fn a_photo_moved_into_a_new_roll_on_the_projects_tab_keeps_its_band_and_its_new_place() {
    let root = Root::new("surface-editor-new-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "project rename Trip", "wait 400", "project tab on", "wait 800", "tap 0", "wait 300",
        "new-roll", "wait 2000", "state moved", "project tab off", "wait 1000", "state archive",
    ];
    common::run(&root, &steps, &[]);

    assert!(!frames[0].exists(), "A moved out of its folder\n{}", root.said());
    let moved = root.state("moved");
    assert_eq!(bands(&moved), [band("Trip", &["A.tif", "B.tif"])], "A keeps its place in Trip's band: {moved}");
    assert_eq!(moved["selected"], json!([0]), "and stays picked");
    let folder = moved["folder"].as_str().map(oni_library::paths::name).unwrap_or_default();
    assert_ne!(folder, "Scans", "twin: A picked in its new roll, not the folder it left");
    let archive = root.state("archive");
    assert_eq!(archive["unprepared"], json!([]), "the archive comes back on A where it lies, prepared: {archive}");
    assert_eq!(names(&archive["shown_photos"]), ["A.tif", "B.tif", "C.tif"]);
}

#[test]
fn an_undo_in_the_editor_keeps_the_photo_the_archive_leaves_out() {
    let root = Root::new("surface-editor-undo");
    std::fs::create_dir_all(root.scans().join("RollB")).unwrap();
    common::roll(&root, &["A.tif", "RollB/Z.tif"]);
    let steps = [
        "wait 2000", "select 0", "project new", "wait 400", "folder {root}/Scans/RollB", "wait 1500", "select 0", "project add 0", "wait 600",
        "folder {root}/Scans", "wait 1500", "project tab on", "wait 800", "tap 1", "edit", "until editing 3000", "wait 600", "project remove", "wait 600",
        "project tab off", "wait 800", "state archive", "keys cmd-z", "wait 800", "state undone",
    ];
    common::run(&root, &steps, &[]);

    let archive = root.state("archive");
    assert!(open_on(&archive, "Z.tif"), "Z, of RollB, open over the archive's A\n{}", root.said());
    assert_eq!(names(&archive["photos"]), ["A.tif", "Z.tif"], "Z kept last apart from the folder");
    assert!(open_on(&root.state("undone"), "Z.tif"), "the undo leaves Z on screen: {}", root.state("undone"));
    let file = oni_library::project::load(&root.support());
    assert_eq!(file.projects.iter().map(|p| p.members.len()).collect::<Vec<_>>(), [2], "twin: the undo gave Z back to its project");
}

#[test]
fn the_archive_s_filter_laid_back_leaves_the_photo_open_it_hides() {
    let root = Root::new("surface-editor-filter");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    for (f, body) in frames.iter().zip(["Leica M6", "Nikon FM2"]) {
        let mut s = common::sidecar(f);
        s.film = Some(oni_settings::Film { camera_body: Some(body.into()), ..oni_settings::Film::new("Trip") });
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    let steps = [
        "wait 2000", "select 0 1", "project new", "wait 400", "context filter", "context pick 5", "wait 300", "project tab on", "wait 800", "tap 1", "edit",
        "until editing 3000", "wait 600", "state surface", "project tab off", "wait 800", "state archive",
    ];
    common::run(&root, &steps, &[]);

    assert!(open_on(&root.state("surface"), "B.tif"), "B, a Nikon's, open from the project\n{}", root.said());
    let archive = root.state("archive");
    assert!(open_on(&archive, "B.tif"), "the Leica filter laid back takes no photo from the editor: {archive}");
    assert_eq!(names(&archive["shown_photos"]), ["A.tif"], "twin: the filter keeps the Leica's photo alone in the gallery");
}
