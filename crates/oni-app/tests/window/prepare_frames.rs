//! Prepare's frames by the hand: the keys between frames named by their frame, never Back's and the commit's words;
//! a scrub laying each frame at once, a key dissolving it in.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Bar, Library, Motion, Preparing};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

/// The least time between two dissolves' starts, `prepare::card::PACE`: two make a flash, under three a second.
const PACE: Duration = Duration::from_millis(200);

/// The luma of the drawn window's pixel holding a point, out of 255 per channel summed.
fn luma(drawn: &(usize, Vec<slint::platform::software_renderer::Rgb565Pixel>), (x, y): (f32, f32)) -> u32 {
    let v = drawn.1[y.floor() as usize * drawn.0 + x.floor() as usize].0;
    u32::from((v >> 11) & 0x1f) * 255 / 31 + u32::from((v >> 5) & 0x3f) * 255 / 63 + u32::from(v & 0x1f) * 255 / 31
}

pub(crate) fn the_frame_keys_name_their_frame_and_a_scrub_lays_each_frame_at_once() {
    let root = common::Root::new("prepare-frames");
    let folder = root.join("Scans");
    let names = ["A.tif", "B.tif", "C.tif", "D.tif", "E.tif"];
    for (n, tone) in names.iter().zip([0.9, 0.3, 0.8, 0.2, 0.7]) {
        common::graded_tiff(&folder.join(n), 600, 400, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let p = w.global::<Preparing>();
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.pump();
    w.global::<oni_app::App>().invoke_menu(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown());

    // The window step: the arrows either side of the frame's name are the frame's keys, the footer's Back and
    // PREPARE ROLL the step's; no key says Previous or Next alone. A scrub lays each frame it asks on the card at
    // once, no fade; a key between frames still dissolves the next one in.
    common::click(rig, w, common::the(w, Role::Tab, "Window").middle());
    rig.until("the card on the first frame", Duration::from_secs(60), || ctl.state.borrow().roll_card().is_some_and(|c| c.ends_with("A.tif")));
    rig.settle();
    let (before, after) = (common::the(w, Role::Button, "Previous Frame"), common::the(w, Role::Button, "Next Frame"));
    assert!(common::placed(w, Role::Button, "Previous").is_empty() && common::placed(w, Role::Button, "Next").is_empty());
    // Twin: the search finds the step's own keys, named by the step.
    let (back, commit) = (common::the(w, Role::Button, "Back"), common::the(w, Role::Button, "PREPARE ROLL"));
    assert!(before.level_with(&after) && back.level_with(&commit) && after.y < back.y, "the frame's keys over the footer, the step's in it");
    common::click(rig, w, after.middle());
    assert_eq!(p.get_frame_name().as_str(), "B.tif");
    common::click(rig, w, before.middle());
    assert_eq!(p.get_frame_name().as_str(), "A.tif");
    assert_eq!(p.get_step(), 1, "twin: the frame's keys never walk the steps");
    rig.until("every preview", Duration::from_secs(60), || ctl.state.borrow().roll_previewed() == names.len());
    std::thread::sleep(PACE);
    for i in 0..12 {
        p.invoke_slider_step(4, if (i / 3) % 2 == 0 { 1 } else { -1 });
        rig.pump();
        let asked = p.get_frame_name().to_string();
        assert!(ctl.state.borrow().roll_card().is_some_and(|c| c.ends_with(&asked)), "step {i}: the frame asked lies on the card at once");
        std::thread::sleep(Duration::from_millis(16));
    }
    // Drawn first, so the frame card is laid and its window placed.
    let _ = rig.drawn();
    rig.pump();
    let on_card = (p.get_card_origin_x() + p.get_window_x() + p.get_window_width() / 2.0, p.get_card_origin_y() + p.get_window_y() + p.get_window_height() / 2.0);
    // Each a frame's luma drawn at once and once whatever it laid has settled.
    let moved = |by: &dyn Fn()| {
        std::thread::sleep(PACE);
        rig.pump();
        let before = luma(&rig.drawn(), on_card);
        by();
        rig.pump();
        let at_once = luma(&rig.drawn(), on_card);
        std::thread::sleep(PACE);
        rig.pump();
        (before, at_once, luma(&rig.drawn(), on_card))
    };
    let step = if p.get_can_next() { 1 } else { -1 };
    let scrubbed = moved(&|| p.invoke_slider_step(4, step));
    let keyed = moved(&|| if step > 0 { p.invoke_previous() } else { p.invoke_next() });
    println!("the card's luma, before, at once and settled: scrubbed {scrubbed:?}, keyed {keyed:?}");
    assert!(scrubbed.0.abs_diff(scrubbed.2) > 60, "the two frames read apart: {scrubbed:?}");
    assert!(scrubbed.1.abs_diff(scrubbed.2) <= 6, "a scrub shows the next frame whole at once: {scrubbed:?}");
    // Twin: a key between frames dissolves, the frame left still showing the instant after.
    assert!(keyed.1.abs_diff(keyed.2) > 30, "a key's dissolve shows at once: {keyed:?}");
    assert_eq!(w.global::<Motion>().get_dissolve() as u128, (PACE.as_millis() + 1) / 3, "the token, a third of the pace");
}
