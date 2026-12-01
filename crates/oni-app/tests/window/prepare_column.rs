//! The library column while a roll's window is on screen: a click on one of its photos never leaves the roll, the
//! frame shown under the window; once the roll is left, the same click picks the photo, its roll never prepared.

use oni_app::{Library, Preparing, TreeRow};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

fn photo_row(lib: &Library, title: &str) -> i32 {
    let rows: Vec<TreeRow> = lib.get_rows().iter().collect();
    rows.iter().position(|r| r.kind == 2 && r.title == title).unwrap_or_else(|| panic!("{title} has a row")) as i32
}

pub(crate) fn a_photo_clicked_in_the_column_keeps_the_roll_and_shows_its_frame_under_the_window() {
    let root = common::Root::new("prepare-column");
    let folder = root.join("Scans");
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.5), ("C.tif", 0.3)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (p, lib) = (w.global::<Preparing>(), w.global::<Library>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    rig.until("the column's photos", Duration::from_secs(30), || lib.get_rows().iter().filter(|r| r.kind == 2).count() == 3);
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    lib.invoke_tile_clicked(first, false, false);
    rig.until("the film step in the sidebar", Duration::from_secs(30), || p.get_staged() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);

    // The window step on screen: C's row shows C under the window and the roll stays; a double click opens nothing.
    w.global::<oni_app::App>().invoke_menu(oni_app::Act::PrepareRoll);
    rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_step() == 1);
    assert!(p.get_frame_name().starts_with('A'), "{}", p.get_frame_name());
    lib.invoke_row_clicked(photo_row(&lib, "C"), false, false);
    rig.pump();
    assert!(p.get_shown() && p.get_step() == 1, "the roll stays on its window");
    assert!(p.get_frame_name().starts_with('C'), "C's row shows C: {}", p.get_frame_name());
    lib.invoke_row_double_clicked(photo_row(&lib, "C"));
    rig.pump();
    assert!(p.get_shown() && ctl.state.borrow().open_path().is_none_or(|o| !o.ends_with("C.tif")), "a double click opens nothing under the roll");

    // Twin: the roll left, the same row picks its photo as any row does, the gallery keeping it, its roll never prepared.
    p.invoke_cancel();
    rig.until("the roll left", Duration::from_secs(10), || !p.get_shown());
    lib.invoke_row_clicked(photo_row(&lib, "C"), false, false);
    rig.pump();
    let picked: Vec<String> = ctl.state.borrow().picked().iter().cloned().collect();
    assert!(picked.len() == 1 && picked[0].ends_with("C.tif"), "the row picks C once the roll is left: {picked:?}");
    assert!(w.global::<oni_app::App>().get_gallery() && ctl.state.borrow().open_path().is_none_or(|o| !o.ends_with("C.tif")), "C never opens");
}
