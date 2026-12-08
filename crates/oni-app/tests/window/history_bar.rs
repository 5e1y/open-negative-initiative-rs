//! The History key beside the panel's tabs lays the open photo's edits in a column at the window's right, the newest on
//! top, each a key of its name's first three letters; a key pressed lays the photo back there, the edits after it greyed
//! until a new one; a second key ⌘-clicked, a step's or a version's, compares the two.

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle};
use oni_app::fields::Field;
use oni_app::{Canvas, Historic, Store};
use slint::{ComponentHandle, Model};

use crate::common;
use crate::panel_bindings::opened;

/// A click with ⌘ held, as the hand adds a second key to the one chosen.
fn command_click(rig: &common::Rig, w: &oni_app::MainWindow, at: (f32, f32)) {
    let meta: slint::SharedString = slint::platform::Key::Meta.into();
    rig.window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: meta.clone() });
    common::click(rig, w, at);
    rig.window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: meta });
    rig.settle();
}

pub(crate) fn the_history_column_lists_the_photos_edits_and_lays_it_back_on_one() {
    let Some(app) = opened("history-bar") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let historic = w.global::<Historic>();
    // Each key's letters, newest first, and which stand and which is the state shown.
    let pills = || historic.get_pills().iter().map(|p| (p.letters.to_string(), p.standing, p.shown)).collect::<Vec<_>>();
    let value = |f: Field| f.knob().get(ctl.state.borrow().store().settings());
    let width = w.global::<Canvas>().get_width();

    // The key named for what it does next, its box open while the column shows, never lit.
    let lit = |label: &str| ElementHandle::find_by_accessible_label(w, label).find_map(|e| e.accessible_checked());
    assert_eq!(lit("Show the History"), Some(false));
    common::click(rig, w, common::the(w, Role::Button, "Show the History").middle());
    rig.settle();
    assert!(historic.get_shown());
    assert_eq!(lit("Hide the History"), Some(false), "the key renamed, unlit");
    let narrower = width - w.global::<Canvas>().get_width();
    assert!(narrower > 30.0 && narrower < 60.0, "the column takes its room off the canvas, {narrower} points");
    assert!(pills().is_empty(), "a photo never edited lists nothing");

    let (exposure, contrast) = (value(Field::Exposure), value(Field::Contrast));
    w.global::<Store>().invoke_step(Field::Exposure.index(), 1);
    rig.settle();
    let raised = value(Field::Exposure);
    w.global::<Store>().invoke_step(Field::Contrast.index(), 1);
    rig.settle();
    rig.shot("history-bar");
    assert_eq!(pills(), [("Con".into(), true, true), ("Exp".into(), true, false)], "newest on top, the state shown lit");
    // Twin: the step's value moved, so the key that lays it back has something to lay.
    assert!(raised != exposure && value(Field::Contrast) != contrast);

    // The Exposure key: the photo stands where that edit left it, Contrast greyed above it.
    let key = common::the(w, Role::Button, "Exp");
    common::click(rig, w, key.middle());
    rig.settle();
    assert_eq!((value(Field::Exposure), value(Field::Contrast)), (raised, contrast), "laid back on the Exposure edit");
    assert_eq!(pills(), [("Con".into(), false, false), ("Exp".into(), true, true)]);
    assert_eq!(w.global::<oni_app::Bar>().get_undo_title().as_str(), "Undo Back to Exposure", "one step the keys take back");

    // ⌘Z brings Contrast back standing; a new edit after laying back drops it.
    ctl.act(oni_app::Act::Undo);
    rig.settle();
    assert_eq!(pills(), [("Con".into(), true, true), ("Exp".into(), true, false)]);
    common::click(rig, w, common::the(w, Role::Button, "Exp").middle());
    rig.settle();
    w.global::<Store>().invoke_step(Field::ColorDensity.index(), 1);
    rig.settle();
    assert_eq!(pills(), [("Sat".into(), true, true), ("Exp".into(), true, false)], "the greyed Contrast dropped");

    // Saturation ⌘-clicked, Exposure chosen: Compare opens on the two steps, each side named by its step, both marked.
    let canvas = w.global::<Canvas>();
    let names = || (canvas.get_versus_before().to_string(), canvas.get_versus_after().to_string());
    let name = |letters: &str| historic.get_pills().iter().find(|p| p.letters == letters).map(|p| p.name.to_string()).unwrap_or_default();
    command_click(rig, w, common::the(w, Role::Button, "Sat").middle());
    assert!(canvas.get_split() >= 0.0, "Compare on two steps");
    assert_eq!(names(), (name("Exp"), name("Sat")));
    assert_eq!(pills(), [("Sat".into(), true, true), ("Exp".into(), true, true)], "the before and the state shown marked");
    // Twin: Saturation pressed alone, Compare leaves, Exposure's mark with it.
    common::click(rig, w, common::the(w, Role::Button, "Sat").middle());
    rig.settle();
    assert!(canvas.get_split() < 0.0 && names() == (String::new(), String::new()));
    assert_eq!(pills(), [("Sat".into(), true, true), ("Exp".into(), true, false)]);

    // Twin: the key again folds the column, the canvas back to its width.
    common::click(rig, w, common::the(w, Role::Button, "Hide the History").middle());
    rig.settle();
    assert!(!historic.get_shown() && (w.global::<Canvas>().get_width() - width).abs() < 0.5);
}

/// The pin keeps the state shown as a version on top of the column, written in the photo's sidecar; a version pressed
/// lays the photo on it, a second one added compares the two under their names; the pin on a version unpins it, and the
/// cross on a version's corner, shown under the hand, deletes it.
pub(crate) fn the_pin_keeps_versions_and_two_chosen_compare_under_their_names() {
    let Some(app) = opened("history-versions") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (historic, canvas) = (w.global::<Historic>(), w.global::<Canvas>());
    let versions = || historic.get_versions().iter().map(|v| (v.letters.to_string(), v.shown)).collect::<Vec<_>>();
    let exposure = || Field::Exposure.knob().get(ctl.state.borrow().store().settings());
    let path = ctl.state.borrow().store().path().unwrap().to_string();
    // The file's own, whatever write waits: what the writer landed.
    let on_disk = || {
        let bytes = std::fs::read(oni_settings::sidecar::url_for(std::path::Path::new(&path))).unwrap_or_default();
        oni_settings::document::decode(&bytes).map(|d| d.versions.into_iter().map(|v| v.name).collect::<Vec<_>>()).unwrap_or_default()
    };
    let names = || (canvas.get_versus_before().to_string(), canvas.get_versus_after().to_string());
    // A version's key, on top of the column: a step that laid it below bears the same letters.
    let version = |letters: &str| common::keys_named(w, letters).into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    ctl.act(oni_app::Act::History);
    rig.settle();

    let first = exposure();
    common::click(rig, w, common::the(w, Role::Button, "Pin This Version").middle());
    rig.settle();
    assert_eq!((versions(), historic.get_kept()), (vec![("V1".into(), true)], true), "kept, shown, the pin lit");
    w.global::<Store>().invoke_step(Field::Exposure.index(), 1);
    rig.settle();
    assert!(!historic.get_kept(), "an edit leaves the version");
    assert_eq!(versions(), [("V1".into(), false)], "its mark gone with it");
    let raised = exposure();
    common::click(rig, w, common::the(w, Role::Button, "Pin This Version").middle());
    rig.settle();
    rig.until("both in the sidecar", std::time::Duration::from_secs(5), || on_disk().len() == 2);
    assert_eq!(on_disk(), ["Version 1", "Version 2"]);

    // V1 pressed: the photo laid on it, one step the keys take back.
    common::click(rig, w, version("V1").middle());
    rig.settle();
    assert_eq!((exposure(), versions()), (first, vec![("V1".into(), true), ("V2".into(), false)]));
    assert_eq!(w.global::<oni_app::Bar>().get_undo_title().as_str(), "Undo Version 1");
    assert_eq!(historic.get_pills().iter().next().map(|p| p.letters.to_string()).as_deref(), Some("V1"), "its step keyed as the version");
    // V2 ⌘-clicked, a key on no face reading the hand's modifier: Compare opens, each side named by its version.
    command_click(rig, w, version("V2").middle());
    rig.shot("history-versions");
    assert!(canvas.get_split() >= 0.0, "Compare on");
    assert_eq!((names(), exposure()), (("Version 1".into(), "Version 2".into()), raised));
    // An edit makes the after the photo's own again; Compare stays.
    w.global::<Store>().invoke_step(Field::Contrast.index(), 1);
    rig.settle();
    assert_eq!(names(), ("Version 1".into(), String::new()));
    assert_eq!(versions(), [("V1".into(), true), ("V2".into(), false)], "the before still shows, the after no longer");
    // Twin: V1 alone pressed again, Compare leaves with the second version, its names gone.
    common::click(rig, w, version("V1").middle());
    rig.settle();
    assert!(canvas.get_split() < 0.0 && names() == (String::new(), String::new()), "{:?}", names());

    // The pin on V1 unpins it, in the sidecar too.
    common::click(rig, w, common::the(w, Role::Button, "Unpin This Version").middle());
    rig.settle();
    rig.until("one left in the sidecar", std::time::Duration::from_secs(5), || on_disk().len() == 1);
    assert_eq!((versions(), on_disk()), (vec![("V2".into(), false)], vec!["Version 2".to_string()]));

    // V2's corner cross shows under the hand alone, and deletes it.
    assert!(common::placed(w, Role::Button, "Delete Version 2").is_empty(), "twin: no cross away from the hand");
    let (x, y) = version("V2").middle();
    rig.window.dispatch_event(slint::platform::WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x, y) });
    rig.settle();
    common::click(rig, w, common::the(w, Role::Button, "Delete Version 2").middle());
    rig.settle();
    rig.until("none left in the sidecar", std::time::Duration::from_secs(5), || on_disk().is_empty());
    assert!(versions().is_empty());
}
