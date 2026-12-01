//! A roll prepared as Digital is written at once, no photo of it decoded nor read; each photo's automatic modes are read
//! as it opens, a digital photo never white-pointed taking its White point then while Settings keeps the mode on.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, App, AppSettings, Library, Preparing};
use oni_settings::ConversionMode;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn a_roll_prepared_as_digital_decodes_nothing_and_each_photo_takes_its_white_as_it_opens() {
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

    // The photo the roll lands on reads its modes as it opens: its White point laid, Settings keeping the mode on.
    let white = || ctl.state.borrow().store().settings().auto_white_point;
    rig.until("A's White point read as it opens", Duration::from_secs(60), || {
        rig.pump();
        !w.global::<App>().get_gallery() && white().is_some()
    });
    // Twin: Settings' Auto White Point off, the next photo opened lays none.
    w.global::<AppSettings>().invoke_flip(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    assert!(!w.global::<AppSettings>().get_auto_white_point(), "the mode off");
    let renders = ctl.state.borrow().renders();
    oni_app::outside::keyed(w.window(), || w.invoke_refocus());
    rig.key("\u{F703}");
    rig.until("B shown", Duration::from_secs(60), || {
        rig.pump();
        ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("B.tif")) && ctl.state.borrow().renders() > renders
    });
    for _ in 0..3 {
        rig.settle();
    }
    assert!(white().is_none(), "the mode off at its opening, B lays no White point");
}
