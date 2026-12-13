//! The flows of projects: one made of the selection, renamed, typed, deleted, undone; photos added, dragged on and
//! taken out; its tree opened onto its photos; and one across two rolls walked in its own order.

use crate::common::{self, Root};
use std::path::Path;

#[test]
fn a_project_is_made_of_the_selection_renamed_and_deleted() {
    let root = Root::new("projects");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2500", "select 0 2", "project new", "wait 600", "state made", "project rename Holiday", "wait 600", "state renamed"];
    common::run(&root, &steps, &[]);

    let file = oni_library::project::load(&root.support());
    let holiday: Vec<_> = file.projects.iter().filter(|p| p.name == "Holiday").collect();
    assert_eq!(holiday.len(), 1, "the project kept under its new name: {:?}", file.projects.iter().map(|p| &p.name).collect::<Vec<_>>());
    let members: Vec<String> = holiday[0].members.iter().filter_map(|m| m.path.as_deref()).map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(members, ["A.tif", "C.tif"], "made of the selection, B left out");

    let again = Root::new("projects-deleted");
    common::roll(&again, &["A.tif"]);
    common::run(&again, &["wait 2500", "select 0", "project new", "wait 600", "project delete", "wait 600"], &[]);
    assert!(oni_library::project::load(&again.support()).projects.is_empty(), "a project deleted leaves none");
}

#[test]
fn a_project_s_column_counts_its_films_and_keeps_its_description() {
    let root = Root::new("project-info");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    for f in &frames[..2] {
        let mut s = common::sidecar(f);
        s.film = Some(oni_settings::Film { stock: Some("kodak-portra160".into()), ..oni_settings::Film::new("Trip") });
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    let steps = ["wait 2500", "select 0 2", "project new", "wait 600", "project open 0", "wait 800", "state shown", "project describe By the sea", "wait 400", "state described"];
    common::run(&root, &steps, &[]);

    let shown = root.state("shown")["project_info"].clone();
    assert_eq!(shown["stocks"], serde_json::json!([["kodak-portra160", 1]]), "the film of its one photo shot on it, counted: {shown}\n{}", root.said());
    assert_eq!(shown["description"], "", "twin: no description before one is written");
    assert_eq!(root.state("described")["project_info"]["description"], "By the sea");
    let file = oni_library::project::load(&root.support());
    assert_eq!(file.projects.first().map(|p| p.description.as_str()), Some("By the sea"), "the description is saved with the project");
}

#[test]
fn photos_added_to_a_project_show_in_it_and_one_taken_out_leaves() {
    let root = Root::new("project-add");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "select 0",
        "project new",
        "wait 600",
        "project rename One",
        "wait 400",
        "select 1 2",
        "project add 0",
        "wait 600",
        "project open 0",
        "wait 800",
        "state opened",
        "select 1",
        "project remove",
        "wait 800",
        "state removed",
    ];
    common::run(&root, &steps, &[]);

    let names = |n: &str| -> Vec<String> { root.state(n)["shown_photos"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect() };
    let opened = root.state("opened");
    assert_eq!(opened["project"], true, "the project shows: {opened}");
    assert_eq!(names("opened"), ["A.tif", "B.tif", "C.tif"], "the photo it was made of and the two added");
    assert_eq!(names("removed"), ["A.tif", "C.tif"], "B taken out of it");
    let file = oni_library::project::load(&root.support());
    let one = file.projects.iter().find(|p| p.name == "One").expect("the project kept");
    assert_eq!(one.members.len(), 2, "the file holds two photos: {:?}", one.members);
    assert!(frames.iter().all(|f| f.exists()), "twin: taking a photo out of a project leaves the photo itself");
}

#[test]
fn a_project_opens_in_the_tree_onto_its_photos_and_one_picked_shows_in_the_gallery() {
    let root = Root::new("project-tree");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "select 0 1 2",
        "project new",
        "wait 600",
        "project rename Trip",
        "wait 400",
        "state shut",
        "project fold 0",
        "wait 400",
        "state open",
        "project photo 0 1",
        "wait 800",
        "state picked",
        "edit",
        "until shown 8000",
        "project photo 0 2",
        "wait 1200",
        "state beside",
        "project fold 0",
        "wait 400",
        "state folded",
    ];
    common::run(&root, &steps, &[]);

    let tree = |n: &str| -> Vec<String> { root.state(n)["project_tree"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect() };
    assert_eq!(tree("shut"), ["Trip"], "twin: a project shut lays its row alone");
    assert_eq!(tree("open"), ["Trip", "A.tif", "B.tif", "C.tif"], "open, its photos under it in its order");
    let picked = root.state("picked");
    assert_eq!(picked["project"], true, "the photo's project shows in the gallery: {picked}");
    assert_eq!(picked["index"], 1, "the photo picked is the one pressed: {picked}");
    let beside = root.state("beside");
    assert_eq!((beside["editing"].as_bool(), beside["index"].as_u64()), (Some(true), Some(2)), "beside a photo, the one pressed opens: {beside}");
    assert_eq!(tree("folded"), ["Trip"], "folded again, its photos leave the tree");
}

#[test]
fn the_tree_s_filter_keeps_the_medal_a_photo_wears_now() {
    let root = Root::new("project-tree-medal");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "project new", "wait 600", "project rename Trip", "wait 400", "project fold 0", "wait 400",
        "select 1", "medal 3", "wait 300", "filter", "wait 400", "state bronze", "filter", "filter", "filter", "wait 400", "state all",
    ];
    common::run(&root, &steps, &[]);
    let tree = |n: &str| -> Vec<String> { root.state(n)["project_tree"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect() };
    // The library index read B before its medal: the tree keeps it by the medal its tile wears.
    assert_eq!(tree("bronze"), ["Trip", "B.tif"], "the bronze filter keeps the photo just given bronze");
    assert_eq!(tree("all"), ["Trip", "A.tif", "B.tif", "C.tif"], "twin: every photo once the filter keeps them all");
}

#[test]
fn a_project_across_two_rolls_walks_in_its_own_order() {
    let root = Root::new("project-walk");
    let names = ["A00.tif", "A01.tif", "A02.tif", "A03.tif", "RollB/B00.tif", "RollB/B01.tif", "RollB/B02.tif"];
    std::fs::create_dir_all(root.scans().join("RollB")).unwrap();
    common::roll(&root, &names);
    let steps = [
        "wait 2000",
        "select 3 1",
        "project new",
        "wait 600",
        "project rename Trip",
        "wait 400",
        "folder {root}/Scans/RollB",
        "wait 1500",
        "select 2",
        "project add 0",
        "wait 600",
        "project open 0",
        "wait 1000",
        "state shown",
        "keys right",
        "wait 300",
        "keys right",
        "wait 300",
        "state crossed",
        "keys left",
        "wait 300",
        "keys enter",
        "until shown 8000",
        "state opened",
        "keys right",
        "until shown 8000",
        "state walked",
    ];
    common::run(&root, &steps, &[]);

    let shown = root.state("shown");
    assert_eq!(shown["shown_photos"], serde_json::json!(["A01.tif", "A03.tif", "B02.tif"]), "the project's photos from both rolls in its order: {shown}");
    assert_eq!(root.state("crossed")["photo"], "B02.tif", "→ twice crosses from the first roll into RollB");
    let opened = root.state("opened");
    assert_eq!((opened["editing"].as_bool(), opened["photo"].as_str()), (Some(true), Some("A03.tif")), "← then Return opens A03: {opened}");
    assert_eq!((opened["index"].as_u64(), opened["photos"].as_array().map(Vec::len)), (Some(1), Some(3)), "frame 2 of the project's 3");
    assert_eq!(root.state("walked")["photo"], "B02.tif", "→ in the editor walks to the project's next, in the other roll");
}

#[test]
fn a_project_s_name_typed_keeps_its_keys_from_the_studio() {
    let root = Root::new("project-typed");
    common::roll(&root, &["A.tif", "B.tif"]);
    let typed = ["stroke cmd-a", "stroke R", "stroke 1", "stroke cmd-backspace", "stroke H", "wait 200", "stroke cmd-z", "stroke cmd-z", "wait 200", "stroke enter"];
    let key = ["wait 2500", "select 0", "project new", "wait 400", "project tab on", "wait 600", "select 0", "click project-new 0.5 0.5", "wait 400"];
    let steps: Vec<&str> = key.into_iter().chain(typed).chain(["wait 600", "state typed"]).collect();
    common::run(&root, &steps, &[]);

    let state = root.state("typed");
    let medals = state["medals"].as_object().cloned().unwrap_or_default();
    assert!(medals.values().all(|m| m == "None"), "a digit typed in the name lays no medal: {medals:?}");
    assert_eq!(state["trashed"], serde_json::json!([]), "⌘⌫ in the name deletes the text, never the photo: {}", state["trashed"]);
    let names: Vec<_> = oni_library::project::load(&root.support()).projects.into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Project 1", "R1"], "⌘⌫ cleared the name, ⌘Z took the H typed then gave the name back");
}

#[test]
fn a_new_project_is_undone_and_redone() {
    let root = Root::new("project-undo");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2500", "select 0", "project new", "wait 600", "state made", "keys cmd-z", "wait 600", "state undone", "keys cmd-shift-z", "wait 600"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("made")["projects"].as_array().map(Vec::len), Some(1), "twin: the project is made");
    assert_eq!(root.state("undone")["projects"], serde_json::json!([]), "⌘Z leaves no project");
    assert_eq!(oni_library::project::load(&root.support()).projects.len(), 1, "the redo makes the project again");
}

/// On the Projects tab, tiles dragged onto another project's row move there once asked; a press that starts the drag
/// keeps the selection, a press and release alone narrows it.
#[test]
fn photos_dragged_onto_a_project_join_it_and_a_press_alone_narrows_the_selection() {
    let root = Root::new("project-drop");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2500",
        "select 0",
        "project new",
        "wait 300",
        "select 1 2",
        "project new",
        "wait 300",
        "project tab on",
        "wait 800",
        "select 0 1",
        "wait 300",
        "drop tile-1 project-0",
        "wait 600",
        "state asked",
        "click ask-key-0 0.5 0.5",
        "wait 800",
        "state dropped",
        "click tile-2 0.5 0.5",
        "wait 300",
        "select 0 2",
        "wait 300",
        "click tile-0 0.5 0.5",
        "wait 300",
        "state pressed",
    ];
    common::run(&root, &steps, &[]);

    let asked = root.state("asked");
    assert_eq!(asked["shown_photos"], serde_json::json!(["B.tif", "C.tif", "A.tif"]), "the newest project's band first: {asked}");
    assert_eq!(asked["selected"], serde_json::json!([0, 1]), "the press that starts a drag keeps the selection");
    let file = oni_library::project::load(&root.support());
    let sizes: Vec<usize> = file.projects.iter().map(|p| p.members.len()).collect();
    assert_eq!(sizes, [3, 0], "B and C moved into the project A made: {}", root.said());
    assert_eq!(root.state("dropped")["shown_photos"], serde_json::json!(["A.tif", "B.tif", "C.tif"]), "the empty project leaves the gallery");
    assert_eq!(root.state("pressed")["selected"], serde_json::json!([0]), "twin: a press and release with no drag selects the tile alone");
}

#[test]
fn a_photo_taken_out_beyond_the_folder_comes_back_on_an_undo() {
    let root = Root::new("project-beyond");
    std::fs::create_dir_all(root.scans().join("RollB")).unwrap();
    common::roll(&root, &["A.tif", "RollB/Z.tif"]);
    let steps = [
        "wait 2000",
        "select 0",
        "project new",
        "wait 600",
        "folder {root}/Scans/RollB",
        "wait 1500",
        "select 0",
        "project add 0",
        "wait 600",
        "project open 0",
        "wait 1000",
        "state both",
        "select 1",
        "project remove",
        "wait 800",
        "state removed",
        "keys cmd-z",
        "wait 800",
        "state undone",
    ];
    common::run(&root, &steps, &[]);

    let shown = |n: &str| root.state(n)["shown_photos"].clone();
    assert_eq!(shown("both"), serde_json::json!(["A.tif", "Z.tif"]), "Z, from beyond the folder first opened, joins A");
    assert_eq!(shown("removed"), serde_json::json!(["A.tif"]), "twin: Z taken out, A alone");
    assert_eq!(shown("undone"), serde_json::json!(["A.tif", "Z.tif"]), "⌘Z shows Z in the project again at once");
    assert_eq!(oni_library::project::load(&root.support()).projects[0].members.len(), 2, "and the file holds it again");
}

#[test]
fn a_project_made_and_named_is_one_step() {
    let root = Root::new("project-named-step");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "select 0",
        "project new",
        "wait 600",
        "select 1",
        "project new",
        "wait 600",
        "project rename Client",
        "wait 600",
        "state named",
        "keys cmd-z",
        "wait 800",
        "state undone",
        "keys cmd-shift-z",
        "wait 800",
        "state redone",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("named")["projects"], serde_json::json!(["Project 1", "Client"]), "twin: two projects, the second named");
    assert_eq!(root.state("undone")["projects"], serde_json::json!(["Project 1"]), "⌘Z takes the project made and named away, never the step before");
    assert_eq!(root.state("redone")["projects"], serde_json::json!(["Project 1", "Client"]), "⌘⇧Z brings it back under the name typed");
}

#[test]
fn the_columns_key_makes_an_empty_project_and_the_menu_one_of_the_selection() {
    let root = Root::new("project-key");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0 1", "project empty", "wait 600", "project new", "wait 600"];
    common::run(&root, &steps, &[]);

    let file = oni_library::project::load(&root.support());
    let sizes: Vec<usize> = file.projects.iter().map(|p| p.members.len()).collect();
    assert_eq!(sizes, [0, 2], "the key's project holds no photo, whatever is picked; the menu's holds the two picked");
}

#[test]
fn a_redo_never_makes_again_a_project_deleted_since() {
    let root = Root::new("project-redo-deleted");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "select 0 1",
        "project new",
        "wait 400",
        "keys cmd-z",
        "wait 400",
        "keys cmd-shift-z",
        "wait 400",
        "state redone",
        "project open 0",
        "wait 400",
        "project delete",
        "wait 600",
        "state deleted",
        "keys cmd-shift-z",
        "wait 600",
        "state after",
    ];
    common::run(&root, &steps, &[]);

    let count = |n: &str| root.state(n)["projects"].as_array().map_or(0, Vec::len);
    assert_eq!(count("redone"), 1, "twin: ⇧⌘Z makes the project undone again");
    assert_eq!(count("deleted"), 0, "the project is deleted");
    assert_eq!(count("after"), 0, "a redo after the project was deleted makes nothing again");
    assert!(oni_library::project::load(&root.support()).projects.is_empty(), "nor does the file hold it");
}

#[test]
fn a_project_made_in_one_folder_shows_its_photos_from_another() {
    let root = Root::new("project-library-wide");
    common::roll(&root, &["A.tif", "B.tif"]);
    let other = root.scans().join("Other");
    std::fs::create_dir(&other).unwrap();
    oni_fixtures::tiff::linear_tiff(&other.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[other.join("C.tif")]);
    let into = format!("folder {}", other.display());
    let steps = ["wait 2000", "select 0 1", "project new", "wait 400", &into, "wait 800", "state other", "project open 0", "wait 800", "state opened"];
    common::run(&root, &steps, &[]);

    let shown = |n: &str| root.state(n)["shown_photos"].clone();
    assert_eq!(shown("other"), serde_json::json!(["C.tif"]), "twin: the other folder shows its own photo");
    assert_eq!(shown("opened"), serde_json::json!(["A.tif", "B.tif"]), "the project opened from it shows the photos made into it");
}
