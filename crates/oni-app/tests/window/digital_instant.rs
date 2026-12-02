//! A roll prepared as Digital is written at once, no photo of it decoded nor read; the photo it lands on opens on no White
//! point while Settings keeps Auto White Point on, a digital photo taking none.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{App, Library, Preparing};
use oni_settings::ConversionMode;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn a_roll_prepared_as_digital_decodes_nothing_and_its_photo_opens_on_no_white_point() {
    let root = common::Root::new("digital-instant");
    let folder = root.join("Scans");
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.6), ("C.tif", 0.4)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p) = (w.global::<Library>(), w.global::<Preparing>());
    app.read(&folder);
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let mode = |n: &str| oni_settings::sidecar::read(&canonical(n), false).ok().map(|l| l.settings.mode);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("the film step", Duration::from_secs(30), || {
        rig.pump();
        p.get_staged() && p.get_capture() == 0
    });
    rig.settle();

    // Every place a decode takes held: a decode asked would wait for ever, so the roll written proves none was.
    let held = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    common::click(rig, w, common::the(w, Role::Tab, "Digital").middle());
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    rig.until("the roll written, nothing decoded", Duration::from_secs(10), || {
        rig.pump();
        ["A.tif", "B.tif", "C.tif"].iter().all(|n| mode(n) == Some(ConversionMode::Digital))
    });
    assert!(ctl.state.borrow().store().settings().auto_white_point.is_none(), "nothing read meanwhile");
    drop(held);

    // The photo the roll lands on opens and is shown; Settings keeping the mode on, it takes no White point.
    let renders = ctl.state.borrow().renders();
    rig.until("A shown", Duration::from_secs(60), || {
        rig.pump();
        !w.global::<App>().get_gallery() && ctl.state.borrow().renders() > renders
    });
    for _ in 0..3 {
        rig.settle();
    }
    assert!(oni_core::auto::Modes::current().white, "the mode on");
    let s = ctl.state.borrow().store().settings().clone();
    let rest = oni_settings::PipelineSettings::rest(ConversionMode::Digital, false).print.white_point;
    assert_eq!((s.mode, s.print.white_point, s.auto_white_point), (ConversionMode::Digital, rest, None), "a digital photo lays no White point");
    assert_eq!(oni_settings::sidecar::auto_white(&canonical("A.tif"), false), None, "and none is read for it");
}
