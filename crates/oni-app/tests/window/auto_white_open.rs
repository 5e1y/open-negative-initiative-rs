//! Auto White Point read as a photo opens, apart from any Prepare, kept in its sidecar; laid by the opening on a digital
//! photo never white-pointed alone, by each rest on the reading kept as it rests, a recrop read again. Twins: the earlier
//! frame's reading is not the one laid; off, Reset rests it and an opening lays none; a White point laid never moves.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Framing, Library};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, PipelineSettings};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn a_photo_never_prepared_keeps_the_white_point_read_as_it_opens_and_its_reset_lays_it() {
    let root = common::Root::new("auto-white-open");
    let folder = root.join("Phone");
    let rest = PipelineSettings::rest(ConversionMode::Digital, false);
    common::graded_tiff(&folder.join("A.tif"), 240, 160, 0.45);
    let path = PathBuf::from(oni_library::paths::canonical(&folder.join("A.tif")));
    sidecar::write(&rest, &path, WriteOptions::default()).unwrap();
    // B never white-pointed, C laid by an earlier reading.
    let laid = PipelineSettings { auto_white_point: Some(0.05), ..oni_core::auto::whitened(&rest, 0.05) };
    for (name, s) in [("B.tif", &rest), ("C.tif", &laid)] {
        common::graded_tiff(&folder.join(name), 240, 160, 0.45);
        sidecar::write(s, &PathBuf::from(oni_library::paths::canonical(&folder.join(name))), WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let open = || ctl.state.borrow().store().settings().clone();
    let kept = || sidecar::auto_white(&path, false);
    app.read(&folder);
    rig.settle();
    let tile = oni_app::app::tiles(w)[0].index;
    w.global::<Library>().invoke_tile_opened(tile);
    rig.until("A open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif")));
    rig.until("A's White point read as it opened", Duration::from_secs(60), || kept().is_some());
    rig.settle();
    let first = kept().unwrap();
    assert_ne!(first.white, rest.print.white_point, "the dim photo reads a White point of its own");
    assert_eq!((open().print.white_point, open().auto_white_point), (first.white, Some(first.white)), "a digital photo never white-pointed opens on it");
    ctl.act(Act::Reset);
    rig.pump();
    assert_eq!(open().print.white_point, first.white, "Reset lays the White point read as the photo opened");

    // Recropped to a square, the frame's lights are read again as the crop is left; Reset lays that reading.
    ctl.act(Act::Framing);
    rig.settle();
    w.global::<Framing>().invoke_ratio_picked(3);
    rig.settle();
    common::click(rig, w, common::the(w, Role::Button, "DONE").middle());
    rig.until("the recropped frame read", Duration::from_secs(60), || kept().is_some_and(|k| k.fingerprint != first.fingerprint));
    let second = kept().unwrap();
    assert_ne!(second.white, first.white, "the square's lights read apart from the whole frame's");
    ctl.act(Act::Reset);
    rig.pump();
    assert_eq!(open().print.white_point, second.white, "Reset lays the reading of the frame as it rests");
    assert_ne!(open().print.white_point, first.white, "twin: never the earlier frame's");
    // Twin: Settings turns the mode off; Reset rests the White point.
    ctl.act(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    ctl.act(Act::Reset);
    rig.pump();
    assert_eq!(open().print.white_point, rest.print.white_point, "off, Reset rests the White point");

    // Twins at the opening: the mode off, B, never white-pointed, lays nothing; on again, C keeps the White point laid.
    let open_named = |name: &str| {
        let i = oni_app::app::tiles(w).into_iter().find(|t| t.caption == name).unwrap_or_else(|| panic!("{name}")).index;
        w.global::<Library>().invoke_tile_opened(i);
        rig.until(name, Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with(&format!("{name}.tif"))));
        for _ in 0..3 {
            rig.settle();
        }
    };
    open_named("B");
    assert_eq!((open().print.white_point, open().auto_white_point), (rest.print.white_point, None), "the mode off, B lays nothing");
    ctl.act(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    open_named("C");
    assert_eq!((open().print.white_point, open().auto_white_point), (0.05, Some(0.05)), "C's White point, laid, does not move");
}
