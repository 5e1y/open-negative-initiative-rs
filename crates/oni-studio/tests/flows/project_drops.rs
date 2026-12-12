//! Photos rearranged inside a project by drag, in its tree and in the gallery showing it: each drop lands before or past
//! the photo pointed at, is written to the projects' file in its order, and is one step of the Undo key.

use crate::common::{self, Root};
use std::path::Path;

/// The photos of the project named `name`, by file name, in the order the projects' file holds them.
fn members(root: &Root, name: &str) -> Vec<String> {
    let file = oni_library::project::load(&root.support());
    let project = file.projects.into_iter().find(|p| p.name == name).expect("the project kept");
    let named = |p: &str| Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned());
    project.members.iter().filter_map(|m| m.path.as_deref().and_then(named)).collect()
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default()
}

#[test]
fn a_photo_dragged_in_a_project_s_tree_lands_where_it_is_dropped_and_one_undo_takes_it_back() {
    let root = Root::new("project-drops-tree");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "project new", "wait 600", "project rename Trip", "wait 400", "project tab on", "wait 600", "project fold 0", "wait 600", "select 1",
        "wait 400", "state before", "drop project-tree-3 project-tree-1-before", "wait 600", "state moved",
        "drop project-tree-1 project-tree-2-before", "wait 600", "state kept", "undo", "wait 600", "state undone", "redo", "wait 600", "state redone",
    ];
    common::run(&root, &steps, &[]);
    let tree = |n: &str| strings(&root.state(n)["project_tree"]);
    assert_eq!(tree("before"), ["Trip", "A.tif", "B.tif", "C.tif"], "the project open on its photos\n{}", root.said());
    assert_eq!(tree("moved"), ["Trip", "C.tif", "A.tif", "B.tif"], "C dropped on A's upper half lands before it");
    // Twin: dropped before the photo it already stands before, nothing moves.
    assert_eq!(tree("kept"), tree("moved"));
    assert_ne!(tree("kept"), tree("before"));
    assert_eq!(tree("undone"), tree("before"), "one Undo puts C back");
    assert_eq!(tree("redone"), tree("moved"), "Redo lays it again");
    assert_eq!(members(&root, "Trip"), ["C.tif", "A.tif", "B.tif"], "the order written to the projects' file");
}

#[test]
fn a_tile_dragged_in_the_gallery_showing_a_project_lands_past_the_tile_pointed_at() {
    let root = Root::new("project-drops-gallery");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1 2", "project new", "wait 600", "project rename Trip", "wait 400", "project open 0", "wait 1000", "state shown",
        "drop tile-0 tile-2-past", "wait 800", "state moved", "drop tile-2 tile-1-past", "wait 800", "state kept", "folder {root}/Scans", "wait 1500",
        "drop tile-2 tile-0-past", "wait 800", "state archive",
    ];
    common::run(&root, &steps, &[]);
    let shown = |n: &str| strings(&root.state(n)["shown_photos"]);
    assert_eq!(shown("shown"), ["A.tif", "B.tif", "C.tif"], "the project in the gallery\n{}", root.said());
    assert_eq!(shown("moved"), ["B.tif", "C.tif", "A.tif"], "A dropped on C's right half lands past it");
    // Twin: C dropped past B, where it stands, moves nothing.
    assert_eq!(shown("kept"), shown("moved"));
    assert_eq!(shown("archive"), ["A.tif", "B.tif", "C.tif"], "the folder in its own order");
    // Twin: C dropped past A in the folder, which a project would take, leaves the project as it was.
    assert_eq!(members(&root, "Trip"), ["B.tif", "C.tif", "A.tif"], "the order written to the projects' file");
}
