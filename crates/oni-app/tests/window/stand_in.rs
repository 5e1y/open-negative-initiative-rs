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
    // C's decode held shows on the load bar alone: no indicator on the empty canvas.
    rig.until("the load bar", Duration::from_secs(10), || {
        rig.pump();
        rig.settle();
        !w.global::<Library>().get_loading().is_empty()
    });
    assert_eq!(w.global::<Library>().get_loading().as_str(), "Loading the photo", "twin: the load bar tells C's opening");
    assert_eq!(canvas.get_frame().size().width, 0, "the canvas still empty under the load bar");
    let placed = |name: &str| {
        i_slint_backend_testing::ElementHandle::find_by_element_type_name(w, name)
            .map(|e| (e.absolute_position(), e.size()))
            .filter(|(_, size)| size.width > 0.0 && size.height > 0.0)
            .collect::<Vec<_>>()
    };
    let (bars, status) = (placed("Progress"), placed("CardStatus"));
    let inside = |(at, size): &(slint::LogicalPosition, slint::LogicalSize)| {
        status.iter().any(|(s, z)| at.x >= s.x && at.y >= s.y && at.x + size.width <= s.x + z.width && at.y + size.height <= s.y + z.height)
    };
    assert!(bars.iter().any(inside), "twin: the load bar's progress shown, {bars:?}");
    assert!(bars.iter().all(inside), "a progress shown outside the load bar: {bars:?} against {status:?}");
    drop(held);
}

/// A JPEG standing in goes with the photo's picture: under a failure card, and for a photo whose file is gone.
pub(crate) fn a_failure_or_a_photo_gone_keeps_no_jpeg_standing_in() {
    let root = common::Root::new("stand-in-failed");
    common::graded_tiff(&root.scans().join("A.tif"), 3000, 2000, 0.6);
    std::fs::write(root.scans().join("B.tif"), b"II*\0not a picture").unwrap();
    common::graded_tiff(&root.scans().join("C.tif"), 3000, 2000, 0.3);
    let Some(app) = common::launch(root).size(1400, 900).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let canvas = w.global::<Canvas>();
    app.edit_first();
    rig.settle();
    let jpeg = canvas.get_frame();
    let stand = || {
        canvas.set_stand_in(jpeg.clone());
        canvas.set_stand_in_serial(canvas.get_stand_in_serial() + 1);
    };
    let right: slint::SharedString = Key::RightArrow.into();
    // B's decode held while its JPEG stands, as when the JPEG comes before the decode refuses the file.
    let held = [oni_app::decode_gate::slot(), oni_app::decode_gate::slot()];
    w.invoke_refocus();
    rig.key(&right);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("B.tif")), "B open");
    stand();
    assert!(canvas.get_stand_in().size().width > 0, "twin: B's JPEG stands before its decode fails");
    drop(held);
    rig.until("B refused", Duration::from_secs(60), || !canvas.get_failure().is_empty());
    assert_eq!(canvas.get_stand_in().size().width, 0, "a JPEG standing over B's failure card");
    // C gone from the disk after it was listed: its opening shows no JPEG of the photo left.
    stand();
    std::fs::remove_file(ctl.state.borrow().order().iter().find(|p| p.ends_with("C.tif")).expect("C listed")).unwrap();
    w.invoke_refocus();
    rig.key(&right);
    rig.pump();
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with("C.tif")), "C open");
    assert_eq!(canvas.get_stand_in().size().width, 0, "B's JPEG standing in for C, gone");
}

/// A JPEG laid in the same turn as its render's landing still dissolves whole: shown on the first frame, gone once
/// `Motion.dissolve-in` has run.
pub(crate) fn a_jpeg_and_its_render_in_one_turn_still_dissolve() {
    let root = common::Root::new("stand-in-one-turn");
    common::graded_tiff(&root.scans().join("A.tif"), 3000, 2000, 0.5);
    let Some(app) = common::launch(root).size(1400, 900).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let canvas = shell.window.global::<Canvas>();
    app.edit_first();
    rig.settle();
    let red = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&[255, 0, 0, 255].repeat(64), 8, 8);
    let centre = || {
        let (w, buffer) = rig.drawn();
        let (x, y) = (canvas.get_frame_x() + canvas.get_frame_width() / 2.0, canvas.get_frame_y() + canvas.get_frame_height() / 2.0);
        let v = buffer[y as usize * w + x as usize].0;
        ((v >> 11) & 0x1f, (v >> 5) & 0x3f)
    };
    rig.freeze();
    canvas.set_stand_in(slint::Image::from_rgba8(red));
    canvas.set_stand_in_serial(canvas.get_stand_in_serial() + 1);
    canvas.set_stand_in_landed(canvas.get_stand_in_serial());
    let (r, g) = centre();
    assert!(r > 25 && g < 20, "the JPEG skipped on its first frame: {r} {g}");
    rig.advance(Duration::from_millis(300));
    let (r, g) = centre();
    rig.thaw();
    assert!(r < 25 || g > 20, "twin: dissolved past its pace, the render shows: {r} {g}");
}
