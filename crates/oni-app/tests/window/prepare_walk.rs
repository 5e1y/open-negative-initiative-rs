//! Prepare's walk by the hand: NEXT alone goes on, past a step left empty, which keeps no mark; a slide's white
//! picked goes straight on, there to see and take again from its step; the window ends the walk.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Bar, Clicks, Library, Preparing};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, Model};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::common;

pub(crate) fn next_alone_passes_an_empty_step_and_a_pick_on_the_film_goes_straight_on() {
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
    let presses = Rc::new(Cell::new(0));
    let counted = presses.clone();
    w.global::<Clicks>().on_press(move || counted.set(counted.get() + 1));
    let press = |role: Role, name: &str| {
        rig.settle();
        common::click(rig, w, common::the(w, role, name).middle());
        rig.pump();
    };
    let marks = || (0..3).map(|i| p.get_done().row_data(i).unwrap()).collect::<Vec<bool>>();
    let no_skip = || assert!(common::placed(w, Role::Button, "Skip").is_empty() && common::placed(w, Role::Button, "NEXT").len() == 1, "NEXT alone goes on");

    // A negative's bare film is picked in the editor: the base step is a slide's white, walked on slides.
    p.invoke_film_picked(1);
    rig.settle();
    // A DSLR's roll lays its flat-field on the film step: left empty, NEXT is live and goes on to the base.
    press(Role::Tab, "DSLR Scan");
    rig.settle();
    assert!(!p.get_flat_on() && p.get_action_enabled(), "an empty flat-field may go on");
    no_skip();
    press(Role::Button, "NEXT");
    assert_eq!(p.get_step(), 1, "NEXT goes on past the empty flat-field");
    assert_eq!(marks(), [true, false, false], "the film step behind holds its mark");

    // The base, its scan read: a pick outside it gives no value, and the step stays.
    rig.until("the scan read", Duration::from_secs(60), || p.get_scan_ready());
    rig.settle();
    no_skip();
    assert!(p.get_action_enabled() && !p.get_has_base(), "an empty base may go on");
    let keys = presses.get();
    p.invoke_base_clicked(p.get_scan_x() - 1.0, p.get_scan_y() - 1.0);
    rig.pump();
    assert_eq!((p.get_step(), p.get_has_base(), presses.get()), (1, false, keys), "a pick of no value stays, silent");
    // NEXT passes it empty; Back returns.
    press(Role::Button, "NEXT");
    assert_eq!((p.get_step(), p.get_has_base()), (2, false), "NEXT passes the empty base");
    assert_eq!(marks(), [true, false, false], "a base passed empty holds no mark");
    press(Role::Button, "Back");
    assert_eq!(p.get_step(), 1);

    // A pick by the hand: a key's click, and straight on to the next step, its value in every draft.
    rig.until("the scan again", Duration::from_secs(60), || p.get_scan_ready());
    rig.settle();
    let on_scan = |fx: f32, fy: f32| (p.get_base_origin_x() + p.get_scan_x() + p.get_scan_width() * fx, p.get_base_origin_y() + p.get_scan_y() + p.get_scan_height() * fy);
    let hover = |at: (f32, f32)| {
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(at.0, at.1) });
        rig.pump();
    };
    let at = on_scan(0.05, 0.1);
    hover(at);
    let keys = presses.get();
    assert!(p.get_loupe_shown() && p.get_step() == 1, "twin: the hand over the scan picks nothing yet");
    common::click(rig, w, at);
    rig.pump();
    assert_eq!((p.get_step(), p.get_has_base(), presses.get()), (2, true, keys + 1), "a pick goes straight on, with a click");
    assert_eq!(marks(), [true, true, false], "the base behind holds its mark");
    let drafted = || oni_settings::prepare::read(std::path::Path::new(&oni_library::paths::canonical(&folder))).pop();
    rig.until("the pick in the draft", Duration::from_secs(10), || drafted().is_some_and(|d| d.step == "window" && d.base.is_some() && d.frames.len() == 3));

    // The pick stays reachable: its step, by the bar's tab, shows it, the loupe gone with the hand until it comes over the scan.
    press(Role::Tab, "Base");
    assert_eq!(p.get_step(), 1);
    assert!(p.get_ring_shown() && p.get_base_note() == "On A.tif", "the pick shown on its step: {}", p.get_base_note());
    assert!(!p.get_loupe_shown(), "the hand left with the step");
    rig.settle();
    let ring = p.get_ring_x();
    let other = on_scan(0.5, 0.5);
    hover(other);
    assert!(p.get_loupe_shown(), "twin: the hand back over the scan brings the loupe");
    // A pick again lays the new one and goes on again.
    let keys = presses.get();
    common::click(rig, w, other);
    rig.pump();
    assert_eq!((p.get_step(), presses.get()), (2, keys + 1), "picked again, it goes on again");
    p.invoke_step_picked(1);
    rig.pump();
    assert!(p.get_ring_x() != ring, "the new pick replaced the old: {} {ring}", p.get_ring_x());

    // The window ends the walk over every frame ticked, its keycap live.
    p.invoke_step_picked(2);
    rig.pump();
    assert_eq!((p.get_action_title().as_str(), p.get_action_enabled()), ("PREPARE ROLL", true), "the roll's three frames to measure");
    assert_eq!(p.get_readouts().row_data(4).unwrap().as_str(), "1 / 3");
    // Twin: one step back, the keycap goes on.
    p.invoke_step_picked(1);
    rig.pump();
    assert_eq!(p.get_action_title().as_str(), "NEXT");
}
