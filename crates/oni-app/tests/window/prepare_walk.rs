//! Prepare's walk by the hand: the film step in the gallery's sidebar, its film type first, PREPARE ROLL going on to the
//! window, a slide's as a negative's, its white never picked; Back and the bar's Film Type return to the gallery.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{App, Library, Preparing};
use oni_settings::ConversionMode;
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

pub(crate) fn prepare_roll_goes_on_from_the_gallerys_film_step_and_back_returns_to_it() {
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
    rig.until("the film step in the sidebar", Duration::from_secs(30), || p.get_staged() && p.get_cells().row_count() == 3);
    rig.until("every frame read", Duration::from_secs(30), || p.get_capture() == 0);
    let press = |role: Role, name: &str| {
        rig.settle();
        common::click(rig, w, common::the(w, role, name).middle());
        rig.pump();
    };
    let marks = || (0..2).map(|i| p.get_done().row_data(i).unwrap()).collect::<Vec<bool>>();
    let shown = |role: Role, name: &str| !common::placed(w, role, name).is_empty();
    let drafted = || oni_settings::prepare::read(std::path::Path::new(&oni_library::paths::canonical(&folder))).pop();

    // The film step opens on its film type, then what the roll was digitised with, PREPARE ROLL after; no key a type.
    assert!(shown(Role::Text, "Film type") && shown(Role::Tab, "DSLR Scan") && shown(Role::Button, "PREPARE ROLL"));
    assert!(!shown(Role::Button, "NEGATIVE"), "twin: the type a tab, no key of its own");
    // Digital has nothing to say of what the roll was digitised with; twin, a negative asks it.
    press(Role::Tab, "Digital");
    assert!(p.get_digital() && !shown(Role::Tab, "DSLR Scan"), "a digital roll's film step asks no capture");
    press(Role::Tab, "Negative");
    assert!(!p.get_digital() && shown(Role::Tab, "DSLR Scan"));

    // A slide roll on a DSLR, told in the sidebar: no step on screen, nothing written yet.
    press(Role::Tab, "Positive");
    press(Role::Tab, "DSLR Scan");
    assert!(!p.get_shown() && w.global::<App>().get_gallery(), "the film step is the gallery's");
    assert!(!p.get_flat_on(), "an empty flat-field may go on");
    assert!(drafted().is_none());

    // PREPARE ROLL goes on to the window, on screen, the bar showing the two steps a slide walks.
    press(Role::Button, "PREPARE ROLL");
    rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_step() == 1);
    rig.settle();
    assert!(shown(Role::Tab, "Film Type") && shown(Role::Tab, "Window") && !shown(Role::Tab, "Base"), "no white to pick between them");
    assert_eq!(marks(), [true, false], "the film step behind holds its mark");
    rig.until("the step in the draft", Duration::from_secs(10), || drafted().is_some_and(|d| d.step == "window" && d.frames.len() == 3));
    let d = drafted().unwrap();
    assert_eq!((d.film, d.capture.as_str()), (ConversionMode::Positive, "camera"), "the sidebar's choices ride in the draft");
    assert_eq!((p.get_action_title().as_str(), p.get_action_enabled()), ("PREPARE ROLL", true), "the roll's three frames to measure");
    assert_eq!(p.get_readouts().row_data(4).unwrap().as_str(), "1 / 3");

    // Back returns to the gallery's film step, its choices kept; the Rolls menu goes on with them, the bar's Film Type
    // coming back as Back does.
    press(Role::Button, "Back");
    rig.until("the gallery again", Duration::from_secs(10), || !p.get_shown() && p.get_staged());
    assert!(w.global::<App>().get_gallery() && p.get_film() == 1 && p.get_capture() == 1, "the slide on a DSLR kept");
    w.global::<oni_app::App>().invoke_menu(oni_app::Act::PrepareRoll);
    rig.until("the window step again", Duration::from_secs(10), || p.get_shown() && p.get_film() == 1);
    press(Role::Tab, "Film Type");
    rig.until("twin: the bar's Film Type", Duration::from_secs(10), || !p.get_shown() && p.get_staged());
    assert!(w.global::<App>().get_gallery());
    // Each other type picked goes on the same way; twin, the slide's no longer.
    for (key, film) in [("Negative", ConversionMode::Negative), ("B&W", ConversionMode::Monochrome)] {
        press(Role::Tab, key);
        press(Role::Button, "PREPARE ROLL");
        rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_step() == 1);
        rig.until("the type in the draft", Duration::from_secs(10), || drafted().is_some_and(|d| d.film == film));
        assert_ne!(p.get_film(), 1, "{key}: no longer a slide");
        press(Role::Button, "Back");
        rig.until("the gallery again", Duration::from_secs(10), || !p.get_shown() && p.get_staged());
    }
}
