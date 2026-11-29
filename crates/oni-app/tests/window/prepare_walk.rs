//! Prepare's walk by the hand: NEXT alone goes on, past an empty flat-field, a slide walking its film and its window
//! as a negative does, its white never picked; the window ends the walk.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Bar, Library, Preparing};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

pub(crate) fn next_alone_goes_on_and_a_slide_walks_its_film_and_its_window() {
    let root = common::Root::new("prepare-walk");
    let folder = root.join("Scans");
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.5), ("C.tif", 0.3)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let p = w.global::<Preparing>();
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.pump();
    w.global::<Bar>().invoke_act(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);
    let press = |role: Role, name: &str| {
        rig.settle();
        common::click(rig, w, common::the(w, role, name).middle());
        rig.pump();
    };
    let marks = || (0..2).map(|i| p.get_done().row_data(i).unwrap()).collect::<Vec<bool>>();
    let shown = |role: Role, name: &str| !common::placed(w, role, name).is_empty();

    // A slide walks its film and its window as a negative does: no white to pick between them.
    p.invoke_film_picked(1);
    rig.settle();
    assert!(shown(Role::Tab, "Film Type") && shown(Role::Tab, "Window") && !shown(Role::Tab, "Base"), "the bar shows the two steps a slide walks");
    // A DSLR's roll lays its flat-field on the film step: left empty, NEXT is live and goes on to the window.
    press(Role::Tab, "DSLR Scan");
    rig.settle();
    assert!(!p.get_flat_on() && p.get_action_enabled(), "an empty flat-field may go on");
    assert!(!shown(Role::Button, "Skip") && shown(Role::Button, "NEXT"), "NEXT alone goes on");
    press(Role::Button, "NEXT");
    assert_eq!(p.get_step(), 1, "NEXT goes on past the empty flat-field, to the window");
    assert_eq!(marks(), [true, false], "the film step behind holds its mark");
    let drafted = || oni_settings::prepare::read(std::path::Path::new(&oni_library::paths::canonical(&folder))).pop();
    rig.until("the step in the draft", Duration::from_secs(10), || drafted().is_some_and(|d| d.step == "window" && d.frames.len() == 3));

    // The window ends the walk over every frame ticked, its keycap live.
    rig.pump();
    assert_eq!((p.get_action_title().as_str(), p.get_action_enabled()), ("PREPARE ROLL", true), "the roll's three frames to measure");
    assert_eq!(p.get_readouts().row_data(4).unwrap().as_str(), "1 / 3");
    // Twin: one step back, the keycap goes on.
    press(Role::Button, "Back");
    assert_eq!((p.get_step(), p.get_action_title().as_str()), (0, "NEXT"));
}
