//! The History key lays the open photo's edits in a column at the window's right, the newest on top, each a key of its
//! name's first three letters; a key pressed lays the photo back there, the edits after it greyed until a new one.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::fields::Field;
use oni_app::{Canvas, Historic, Store};
use slint::{ComponentHandle, Model};

use crate::common;
use crate::panel_bindings::opened;

pub(crate) fn the_history_column_lists_the_photos_edits_and_lays_it_back_on_one() {
    let Some(app) = opened("history-bar") else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let historic = w.global::<Historic>();
    // Each key's letters, newest first, and which stand and which is the state shown.
    let pills = || historic.get_pills().iter().map(|p| (p.letters.to_string(), p.standing, p.current)).collect::<Vec<_>>();
    let value = |f: Field| f.knob().get(ctl.state.borrow().store().settings());
    let width = w.global::<Canvas>().get_width();

    ctl.act(oni_app::Act::History);
    rig.settle();
    assert!(historic.get_shown());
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

    // Twin: the key again folds the column, the canvas back to its width.
    ctl.act(oni_app::Act::History);
    rig.settle();
    assert!(!historic.get_shown() && (w.global::<Canvas>().get_width() - width).abs() < 0.5);
}
