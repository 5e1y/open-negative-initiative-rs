//! A balance that leaves a frame unbalanced says so at its landing, once: its words stay with it, never taken up by
//! the next gesture under that gesture's own title.

use oni_app::{Act, Canvas, Choice, PanelState, Told};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

pub(crate) fn a_balances_refusal_is_said_at_its_landing_and_never_again() {
    let root = common::Root::new("balance-said-once");
    let folder = root.join("Scans");
    common::graded_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    // A ramp holds no grey to measure.
    common::linear_tiff(&folder.join("F.tif"), 96, 64, 0.5);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (panel, told, canvas) = (w.global::<PanelState>(), w.global::<Told>(), w.global::<Canvas>());
    app.read(&folder);
    ctl.act(Act::SelectAll);
    rig.settle();
    let quiet = |what: &str| {
        rig.until(what, Duration::from_secs(120), || {
            rig.pump();
            !panel.get_balancing() && !ctl.state.borrow().disk_busy() && !ctl.state.borrow().store().deferring()
        })
    };
    ctl.act(Act::AutoBalance);
    w.global::<Choice>().invoke_chosen(0);
    quiet("the balance landed");
    assert!(canvas.get_status().contains("nothing to balance"), "the landing says F was left: {}", canvas.get_status());
    assert!(ctl.state.borrow().store().failure.is_none(), "said, its words are kept for no later gesture");

    // Twin: the next gesture, an undo of the balance, says nothing of it.
    told.set_message("".into());
    ctl.act(Act::Undo);
    quiet("the undo landed");
    assert!(!told.get_message().contains("nothing to balance"), "the undo took the balance's words: {}", told.get_message());
}
