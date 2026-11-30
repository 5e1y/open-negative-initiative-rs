//! An arrow never lands on an empty canvas: while the next photo's JPEG and decode are held back, the photo left stays
//! whole and nothing walks; the walk plays once a picture comes, here the render of a TIFF, which carries no JPEG.

use oni_app::{Canvas, Library, Walk};
use slint::ComponentHandle;
use slint::platform::Key;
use std::time::{Duration, Instant};

use crate::common;

pub(crate) fn an_arrow_held_behind_its_decode_keeps_the_photo_left_and_walks_once_a_picture_comes() {
    let root = common::Root::new("stand-in");
    for (name, grey) in [("A.tif", 0.6), ("B.tif", 0.4), ("C.tif", 0.3)] {
        common::graded_tiff(&root.scans().join(name), 3000, 2000, grey);
    }
    let Some(app) = common::launch(root).size(1400, 900).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (canvas, walk) = (w.global::<Canvas>(), w.global::<Walk>());
    app.edit_first();
    rig.settle();
    let picture = canvas.get_frame();
    assert!(picture.size().width > 0, "A shown");
    // Every decode place held: B's decode waits as on a machine whose disk and LibRaw are slow.
    let held = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    let (walks, rendered) = (walk.get_serial(), ctl.state.borrow().renders());
    let right: slint::SharedString = Key::RightArrow.into();
    w.invoke_refocus();
    rig.key(&right);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("B.tif")), "B open");
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(400) {
        rig.pump();
        assert!(canvas.get_frame().size().width > 0, "an empty canvas while B decodes");
        assert_eq!(walk.get_serial(), walks, "a walk toward nothing yet");
        std::thread::sleep(Duration::from_millis(16));
    }
    assert_eq!(canvas.get_frame(), picture, "A held whole meanwhile");
    drop(held);
    rig.until("B rendered", Duration::from_secs(120), || ctl.state.borrow().renders() > rendered);
    assert!(walk.get_serial() == walks + 1 && walk.get_walking(), "B's render plays the walk from A");
    assert!(canvas.get_frame().size().width > 0 && canvas.get_frame() != picture, "onto B's render");
    // Twin: opened from the gallery with no thumbnail in memory and its decode held, C shows the empty canvas the
    // check above would catch, under the flight.
    ctl.act(oni_app::Act::ToggleMode);
    rig.settle();
    ctl.state.borrow_mut().forget_tiles();
    let held = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    let c = ctl.state.borrow().order().iter().position(|p| p.ends_with("C.tif")).expect("C's tile") as i32;
    w.global::<Library>().invoke_tile_opened(c);
    rig.pump();
    assert_eq!(canvas.get_frame().size().width, 0, "twin: nothing laid, the check sees it");
    drop(held);
}
