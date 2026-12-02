//! Frames opened together on a slow card are read off the window: a check's pump waits for their read to land, as it
//! waits for a gesture's writes, so the frames it asserts on are the ones the window lays.

use oni_app::Act;
use oni_settings::atomic::SLOW_DRIVE_MS;
use slint::{ComponentHandle, SharedString};
use std::sync::atomic::Ordering;

use crate::common;

/// Each sidecar read as slowly as on a camera's card: three frames beside the open one take far longer than a pump.
const CARD_MS: u64 = 150;

pub(crate) fn frames_opened_together_land_before_the_pump_hands_back() {
    let root = common::Root::new("together-read");
    let folder = root.scans();
    for (name, tone) in [("A", 0.8), ("B", 0.6), ("C", 0.5), ("D", 0.4)] {
        common::linear_tiff(&folder.join(format!("{name}.tif")), 64, 48, tone);
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&app.root.scans());
    w.global::<oni_app::Library>().invoke_tile_clicked(0, false, false);
    ctl.act(Act::SelectAll);
    rig.settle();
    let together = || ctl.state.borrow().store().together().len();
    let ret: SharedString = slint::platform::Key::Return.into();
    SLOW_DRIVE_MS.store(CARD_MS, Ordering::Relaxed);
    // Twin: a pump that does not wait for the read hands back with the open frame alone.
    let waits = rig.writing.borrow_mut().take();
    rig.key(&ret);
    let early = together();
    *rig.writing.borrow_mut() = waits;
    rig.pump();
    let landed = together();
    SLOW_DRIVE_MS.store(0, Ordering::Relaxed);
    // The store holds the frames beside the open one: three of the four.
    assert_eq!(early, 0, "twin: the read is still on its way when a pump that does not wait hands back");
    assert_eq!(landed, 3, "the pump hands back once the three frames beside the open one are read and laid");
    assert!(!oni_app::app::landing_awaited_here(), "nothing awaited once the four lie together");
}
