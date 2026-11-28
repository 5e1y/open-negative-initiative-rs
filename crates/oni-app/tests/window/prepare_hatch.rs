//! Prepare the Roll's measuring window: on its step, what lies outside the window is hatched across the whole frame
//! card, the window itself left clear, so the frame shows what is measured apart from what is not.

use i_slint_backend_testing::AccessibleRole as Role;
use i_slint_backend_testing::ElementRoot;
use oni_app::{Bar, Library, Preparing};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common::{self, Placed};

/// Every hatched surface shown, where the layout put it.
fn hatched(w: &oni_app::MainWindow) -> Vec<Placed> {
    w.root_element()
        .query_descendants()
        .match_inherits("Hatch")
        .find_all()
        .into_iter()
        .map(|e| Placed { x: e.absolute_position().x, y: e.absolute_position().y, width: e.size().width, height: e.size().height })
        .filter(|p| p.width > 0.5 && p.height > 0.5)
        .collect()
}

fn covers(rects: &[Placed], (x, y): (f32, f32)) -> bool {
    rects.iter().any(|r| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
}

pub(crate) fn the_measuring_window_is_clear_and_all_around_it_hatched() {
    let root = common::Root::new("prepare-hatch");
    let folder = root.join("Scans");
    for (n, tone) in [("A.tif", 0.8), ("B.tif", 0.3)] {
        common::graded_tiff(&folder.join(n), 600, 400, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let p = w.global::<Preparing>();
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.pump();
    w.global::<Bar>().invoke_act(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown());
    assert!(hatched(w).is_empty(), "no hatching before the window's step");
    common::click(rig, w, common::the(w, Role::Tab, "Window").middle());
    rig.until("the window on the card", Duration::from_secs(60), || p.get_window_shown() && ctl.state.borrow().roll_card().is_some());
    rig.settle();
    let rects = hatched(w);
    let (ox, oy) = (p.get_card_origin_x(), p.get_card_origin_y());
    let (cw, ch) = (p.get_card_width(), p.get_card_height());
    let (wx, wy, ww, wh) = (ox + p.get_window_x(), oy + p.get_window_y(), p.get_window_width(), p.get_window_height());
    println!("card {cw} × {ch} at ({ox}, {oy}), window {ww} × {wh} at ({wx}, {wy}), hatched {rects:?}");
    assert!(ww > 10.0 && wh > 10.0 && (ww < cw - 1.0 || wh < ch - 1.0), "a window inside the card");
    // Every point of the card outside the window hatched, none inside it.
    let step = 7.0;
    let (mut outside, mut inside) = (0, 0);
    let mut y = oy + 1.0;
    while y < oy + ch - 1.0 {
        let mut x = ox + 1.0;
        while x < ox + cw - 1.0 {
            let within = x > wx + 0.5 && x < wx + ww - 0.5 && y > wy + 0.5 && y < wy + wh - 0.5;
            let on_edge = (x - wx).abs() < 1.0 || (x - wx - ww).abs() < 1.0 || (y - wy).abs() < 1.0 || (y - wy - wh).abs() < 1.0;
            if !on_edge {
                if within {
                    assert!(!covers(&rects, (x, y)), "({x}, {y}) inside the window is hatched");
                    inside += 1;
                } else {
                    assert!(covers(&rects, (x, y)), "({x}, {y}) outside the window is not hatched");
                    outside += 1;
                }
            }
            x += step;
        }
        y += step;
    }
    assert!(outside > 0 && inside > 0, "points on both sides: {outside} outside, {inside} inside");
    // Twin: the window's own middle is a point a hatch laid over the whole card would cover.
    let whole = [Placed { x: ox, y: oy, width: cw, height: ch }];
    assert!(covers(&whole, (wx + ww / 2.0, wy + wh / 2.0)) && !covers(&rects, (wx + ww / 2.0, wy + wh / 2.0)));
    println!("shot {}", rig.shot("prepare-window-hatched").display());
}
