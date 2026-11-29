//! The library column while a roll is prepared: a click on one of its photos never leaves the roll, a frame of the
//! roll shown in the step as its cell's click shows it; once the roll is left, the same click opens the photo again.

use oni_app::{Bar, Library, Preparing, TreeRow};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

fn photo_row(lib: &Library, title: &str) -> i32 {
    let rows: Vec<TreeRow> = lib.get_rows().iter().collect();
    rows.iter().position(|r| r.kind == 2 && r.title == title).unwrap_or_else(|| panic!("{title} has a row")) as i32
}

pub(crate) fn a_photo_clicked_in_the_column_keeps_the_roll_and_shows_its_frame_in_the_step() {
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
    rig.pump();
    w.global::<Bar>().invoke_act(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);
    let marked = || p.get_cells().iter().map(|c| c.marked).collect::<Vec<bool>>();

    // The film step of a DSLR's roll: B's row picks B as the flat-field's frame, as its cell does, and the roll stays.
    p.invoke_capture_picked(1);
    rig.settle();
    assert_eq!(marked(), [false, false, false], "no flat-field frame picked yet");
    lib.invoke_row_clicked(photo_row(&lib, "B"), false, false);
    rig.pump();
    assert!(p.get_shown() && p.get_step() == 0, "the roll stays on its step");
    assert_eq!(marked(), [false, true, false], "B's row picks B's cell");
    lib.invoke_row_double_clicked(photo_row(&lib, "B"));
    rig.pump();
    assert!(p.get_shown() && ctl.state.borrow().open_path().is_none_or(|o| !o.ends_with("B.tif")), "a double click opens nothing under the roll");

    // The window step: C's row shows C under the window.
    p.invoke_advance();
    rig.settle();
    assert_eq!(p.get_step(), 1, "a negative's walk goes from its film to its window");
    assert!(p.get_frame_name().starts_with('A'), "{}", p.get_frame_name());
    lib.invoke_row_clicked(photo_row(&lib, "C"), false, false);
    rig.pump();
    assert!(p.get_shown() && p.get_step() == 1);
    assert!(p.get_frame_name().starts_with('C'), "C's row shows C: {}", p.get_frame_name());

    // Twin: the roll left, the same row opens its photo, as it always did.
    p.invoke_cancel();
    rig.until("the roll left", Duration::from_secs(10), || !p.get_shown());
    lib.invoke_row_clicked(photo_row(&lib, "C"), false, false);
    rig.pump();
    assert!(ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("C.tif")), "the row opens C once the roll is left");
}
