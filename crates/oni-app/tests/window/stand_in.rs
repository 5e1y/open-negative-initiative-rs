//! A photo decoding stands on what the canvas shows at once, and ONI's render dissolves over it as it lands.

use oni_app::{Canvas, Library};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

pub(crate) fn a_photo_decoding_stands_on_its_thumbnail_and_its_render_dissolves_over_it() {
    let root = common::Root::new("stand-in");
    // Past the preview's side, so the opening decodes: a TIFF carries no JPEG of its own, its thumbnail stands in.
    common::graded_tiff(&root.scans().join("A.tif"), 3000, 2000, 0.6);
    common::graded_tiff(&root.scans().join("B.tif"), 3000, 2000, 0.4);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (canvas, lib) = (w.global::<Canvas>(), w.global::<Library>());
    app.read(&app.root.scans());
    rig.until("the thumbnails made", Duration::from_secs(120), || ctl.state.borrow().load_bar().is_none());
    let b = ctl.state.borrow().order().iter().position(|p| p.ends_with("B.tif")).expect("B's tile") as i32;
    lib.invoke_tile_opened(b);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("B.tif")), "B open");
    assert!(canvas.get_stand_in_shown() && canvas.get_stand_in().size().width > 0, "B decoding stands on its thumbnail");
    let rendered = ctl.state.borrow().renders();
    rig.until("B rendered", Duration::from_secs(120), || ctl.state.borrow().renders() > rendered);
    rig.pump();
    assert!(!canvas.get_stand_in_shown(), "B's render landed: the stand-in dissolves over it");
    // Twin: back in the gallery and into B again, its decode kept in memory: its render lands at once, nothing stands in.
    ctl.act(oni_app::Act::ToggleMode);
    rig.pump();
    lib.invoke_tile_opened(b);
    assert!(!canvas.get_stand_in_shown(), "twin: a decode kept in memory stands on nothing");
}
