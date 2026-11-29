//! A photo opening stands, from the frame after the key, on what is kept of it, its JPEG or its thumbnail, while the
//! walk carries the photo left aside; ONI's render dissolves over the stand-in as it lands, then lets it go.

use oni_app::{Canvas, Walk};
use slint::ComponentHandle;
use slint::platform::Key;
use std::time::{Duration, Instant};

use crate::common;

pub(crate) fn an_arrow_walks_onto_the_next_photo_standing_at_once_and_its_render_dissolves_over_it() {
    let root = common::Root::new("stand-in");
    // Past the preview's side, so the opening decodes: a TIFF carries no JPEG of its own, its thumbnail stands in.
    for (name, grey) in [("A.tif", 0.6), ("B.tif", 0.4), ("C.tif", 0.3)] {
        common::graded_tiff(&root.scans().join(name), 3000, 2000, grey);
    }
    let Some(app) = common::launch(root).size(1400, 900).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (canvas, walk) = (w.global::<Canvas>(), w.global::<Walk>());
    app.edit_first();
    rig.until("the thumbnails made", Duration::from_secs(120), || ctl.state.borrow().load_bar().is_none());
    rig.settle();
    let right: slint::SharedString = Key::RightArrow.into();
    let (serial, walks) = (canvas.get_stand_in_serial(), walk.get_serial());
    w.invoke_refocus();
    rig.key(&right);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("B.tif")), "B open");
    assert!(walk.get_serial() == walks + 1 && walk.get_walking() && walk.get_picture().size().width > 0, "the photo left steps aside");
    let stood = canvas.get_stand_in_serial();
    assert!(stood == serial + 1 && canvas.get_stand_in().size().width > 0, "B stands from the frame after the key");
    assert_ne!(canvas.get_stand_in_landed(), stood, "and stands whole until its render lands");
    let rendered = ctl.state.borrow().renders();
    rig.until("B rendered", Duration::from_secs(120), || ctl.state.borrow().renders() > rendered);
    rig.pump();
    assert_eq!(canvas.get_stand_in_landed(), stood, "B's render landed: the stand-in dissolves over it");
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        rig.pump();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(canvas.get_stand_in().size().width, 0, "its dissolve run, the stand-in is let go");
    // Twin: a photo with no thumbnail in memory and no JPEG has nothing to stand on.
    ctl.state.borrow_mut().forget_tiles();
    w.invoke_refocus();
    rig.key(&right);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("C.tif")), "C open");
    assert_eq!(canvas.get_stand_in().size().width, 0, "twin: C has nothing kept to stand on");
}
