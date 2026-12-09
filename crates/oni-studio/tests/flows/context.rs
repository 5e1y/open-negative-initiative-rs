//! The menus a right click lays: a tile's on the selection, a library folder's on its row, Escape or a line closing it.

use crate::common::{self, Root};

#[test]
fn a_tile_s_menu_acts_on_the_tile_and_escape_closes_it() {
    let root = Root::new("tile-menu");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0", "context tile 1", "state menu", "keys escape", "state closed", "context tile 1", "context pick 4", "wait 800", "state trashed"];
    common::run(&root, &steps, &[]);

    let menu = root.state("menu");
    assert_eq!(menu["selected"], serde_json::json!([1]), "a tile outside the selection is selected alone");
    let lines: Vec<&str> = menu["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    assert_eq!(lines, ["Edit", "Show in Finder", "Copy Settings…", "Paste Settings", "Move to ONI Trash"]);
    assert!(root.state("closed")["popup"].is_null(), "Escape closes the menu");
    let trashed = root.state("trashed");
    assert_eq!(trashed["trashed"], serde_json::json!(["B.tif"]), "its last line sends the tile it was asked on to the ONI Trash");
    assert!(trashed["popup"].is_null(), "a line chosen closes the menu");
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
    let steps = ["wait 2000", "context folder Scans", "state menu", "context pick 2", "wait 400", "state unlisted"];
    common::run(&root, &steps, &[]);

    let lines = root.state("menu")["popup"].clone();
    assert_eq!(lines, serde_json::json!(["Open", "Show in Finder", "Remove from Library"]), "the folder the library lists can leave it");
    let unlisted = root.state("unlisted");
    let notice = unlisted["notice"].as_str().unwrap_or_default();
    assert!(notice.contains("no longer in the library") && notice.contains("No file was touched"), "said as it goes: {notice}");
    assert_eq!(listing(&root), before, "no file of the folder touched");
}
