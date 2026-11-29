//! Auto White Point read as a photo opens, apart from any Prepare: kept in its sidecar, never laid by the opening, laid
//! by a Reset while Settings keeps the mode on; twin, the mode off, Reset rests it.

use oni_app::{Act, Library};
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
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let open = || ctl.state.borrow().store().settings().clone();
    app.read(&folder);
    rig.settle();
    let tile = oni_app::app::tiles(w)[0].index;
    w.global::<Library>().invoke_tile_opened(tile);
    rig.until("A open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif")));
    rig.until("A's White point read as it opened", Duration::from_secs(60), || open().auto_white_point.is_some());
    rig.settle();
    let white = open().auto_white_point.unwrap();
    assert_ne!(white, rest.print.white_point, "the dim photo reads a White point of its own");
    assert_eq!(open().print.white_point, rest.print.white_point, "the opening keeps it and lays nothing");
    assert_eq!(sidecar::auto_white(&path, false).map(|w| w.white), Some(white), "kept in the sidecar");
    ctl.act(Act::Reset);
    rig.pump();
    assert_eq!(open().print.white_point, white, "Reset lays the White point read as the photo opened");
    // Twin: Settings turns the mode off; Reset rests the White point.
    ctl.act(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    ctl.act(Act::Reset);
    rig.pump();
    assert_eq!(open().print.white_point, rest.print.white_point, "off, Reset rests the White point");
}
