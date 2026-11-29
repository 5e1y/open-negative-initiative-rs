//! Prepare the Roll's measuring window: on its step, the picture is hatched outside the window and up to its own edges,
//! the window itself and the canvas around the picture left clear, so the frame shows what is measured apart from what
//! is not; Prepare's floor lies on the editor's canvas ground.

use i_slint_backend_testing::AccessibleRole as Role;
use i_slint_backend_testing::ElementRoot;
use oni_app::{Bar, DS, Library, Preparing};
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

/// A drawn window's brightness, 0 to 1, at a physical pixel.
struct Drawn {
    across: usize,
    down: usize,
    bytes: Vec<u8>,
}

impl Drawn {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.bytes[(y * self.across + x) * 4..][..3].iter().map(|c| f32::from(*c)).sum::<f32>() / 765.0
    }
}

/// The steps along the stripes' own diagonal and across them, over the hatched points `clear` keeps: a stripe that runs
/// whole steps nowhere along it, while across it every few pixels pass from stroke to gap.
fn steps(d: &Drawn, scale: f32, hatched: &[Placed], clear: impl Fn(f32, f32) -> bool) -> (f32, f32) {
    let kept = |x: usize, y: usize| {
        let (lx, ly) = (x as f32 / scale, y as f32 / scale);
        covers(hatched, (lx, ly)) && clear(lx, ly)
    };
    let (mut along, mut across) = (0.0f32, Vec::new());
    for y in 4..d.down - 4 {
        for x in 1..d.across - 4 {
            if !kept(x, y) || !kept(x + 1, y - 1) {
                continue;
            }
            along = along.max((d.at(x, y) - d.at(x + 1, y - 1)).abs());
            if kept(x + 3, y + 3) {
                across.push((d.at(x, y) - d.at(x + 3, y + 3)).abs());
            }
        }
    }
    across.sort_by(f32::total_cmp);
    (along, across.get(across.len() * 95 / 100).copied().unwrap_or(0.0))
}

/// Where the layout put Prepare's floor.
fn floor(w: &oni_app::MainWindow) -> Placed {
    let e = w.root_element().query_descendants().match_inherits("RollFloor").find_first().expect("Prepare's floor");
    Placed { x: e.absolute_position().x, y: e.absolute_position().y, width: e.size().width, height: e.size().height }
}

fn rgb565(c: slint::Color) -> u16 {
    ((u16::from(c.red()) >> 3) << 11) | ((u16::from(c.green()) >> 2) << 5) | (u16::from(c.blue()) >> 3)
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
    // The floor's ground under the roll's sheet, by its foot, is the editor's canvas ground; twin: not the canvas black.
    rig.settle();
    let (f, ds) = (floor(w), w.global::<DS>());
    let (width, buffer) = rig.drawn();
    let ground = buffer[(f.y + f.height - 8.0) as usize * width + (f.x + f.width / 2.0) as usize].0;
    assert_eq!(ground, rgb565(ds.get_palette_canvas_surround()), "Prepare's floor on the editor's canvas ground");
    assert_ne!(ground, rgb565(ds.get_palette_canvas()), "twin: the canvas black is another colour");
    common::click(rig, w, common::the(w, Role::Tab, "Window").middle());
    rig.until("the window on the card", Duration::from_secs(60), || p.get_window_shown() && ctl.state.borrow().roll_card().is_some());
    rig.settle();
    let rects = hatched(w);
    let (ox, oy) = (p.get_card_origin_x(), p.get_card_origin_y());
    let (cw, ch) = (p.get_card_width(), p.get_card_height());
    let (wx, wy, ww, wh) = (ox + p.get_window_x(), oy + p.get_window_y(), p.get_window_width(), p.get_window_height());
    println!("card {cw} × {ch} at ({ox}, {oy}), window {ww} × {wh} at ({wx}, {wy}), hatched {rects:?}");
    assert!(ww > 10.0 && wh > 10.0 && (ww < cw - 1.0 || wh < ch - 1.0), "a window inside the card");
    // Every point of the picture outside the window hatched, none inside it, none on the canvas around the picture.
    let boxes: Vec<f32> = slint::Model::iter(&p.get_card_boxes()).collect();
    let (px, py, pw, ph) = (ox + boxes[0], oy + boxes[1], boxes[2], boxes[3]);
    let step = 7.0;
    let (mut outside, mut inside) = (0, 0);
    let mut y = oy + 1.0;
    while y < oy + ch - 1.0 {
        let mut x = ox + 1.0;
        while x < ox + cw - 1.0 {
            let off_picture = x < px - 0.5 || x > px + pw + 0.5 || y < py - 0.5 || y > py + ph + 0.5;
            let within = off_picture || (x > wx + 0.5 && x < wx + ww - 0.5 && y > wy + 0.5 && y < wy + wh - 0.5);
            let on_edge = (x - wx).abs() < 1.0 || (x - wx - ww).abs() < 1.0 || (y - wy).abs() < 1.0 || (y - wy - wh).abs() < 1.0;
            if !on_edge {
                if within {
                    assert!(!covers(&rects, (x, y)), "({x}, {y}) inside the window or off the picture is hatched");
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
    // A point just past each of the picture's sides, on the canvas, is bare where the picture beside it is hatched; twin:
    // a hatch over the whole floor, the former one, covers those points.
    let f = floor(w);
    let sides = [((px - 2.0, wy + wh / 2.0), (px + 2.0, wy + wh / 2.0)), ((px + pw + 2.0, wy + wh / 2.0), (px + pw - 2.0, wy + wh / 2.0)),
        ((wx + ww / 2.0, py - 2.0), (wx + ww / 2.0, py + 2.0)), ((wx + ww / 2.0, py + ph + 2.0), (wx + ww / 2.0, py + ph - 2.0))];
    let in_window = |(x, y): (f32, f32)| x > wx && x < wx + ww && y > wy && y < wy + wh;
    let mut seen = 0;
    for (past, on) in sides.into_iter().filter(|(_, on)| !in_window(*on)) {
        assert!(!covers(&rects, past) && covers(&rects, on), "{past:?} past the picture hatched, or {on:?} on it bare");
        assert!(covers(&[f], past), "twin: {past:?} lies on the floor a whole hatch covers");
        seen += 1;
    }
    assert!(seen >= 2, "a window clear of two of the picture's sides at least");
    // Twin: the window's own middle is a point a hatch laid over the whole card would cover.
    let whole = [Placed { x: ox, y: oy, width: cw, height: ch }];
    assert!(covers(&whole, (wx + ww / 2.0, wy + wh / 2.0)) && !covers(&rects, (wx + ww / 2.0, wy + wh / 2.0)));
    // The strokes run whole across the tiles' and the bands' seams: no step along a stripe, its own grain under it aside.
    println!("shot {}", rig.shot("prepare-window-hatched").display());
    let shot = w.window().take_snapshot().unwrap();
    let mut drawn = Drawn { across: shot.width() as usize, down: shot.height() as usize, bytes: shot.as_bytes().to_vec() };
    let scale = drawn.across as f32 / w.window().size().width as f32 * w.window().scale_factor();
    // Kept on the picture, whose own edges under the hatching are no seam, and clear of the window's lines and handles.
    let margin = 24.0;
    let clear = |x: f32, y: f32| {
        let inside = |a: f32, lo: f32, hi: f32| a > lo && a < hi;
        inside(x, px + 2.0, px + pw - 2.0)
            && inside(y, py + 2.0, py + ph - 2.0)
            && !(inside(x, wx - margin, wx + ww + margin) && inside(y, wy - margin, wy + wh + margin))
    };
    let (along, across) = steps(&drawn, scale, &rects, clear);
    println!("picture {pw} × {ph} at ({px}, {py}), scale {scale}: along the stripes {along:.3}, across them {across:.3}");
    assert!(across > 0.05, "the hatching shows: {across:.3} across its stripes");
    assert!(along < across / 2.0, "a stripe runs whole across every seam: a step of {along:.3} along it, {across:.3} across");
    // Twin: the bands right of the window drawn three pixels further right break each stripe at their seam.
    let seam = ((wx + ww) * scale) as usize;
    for y in 0..drawn.down {
        let row = &mut drawn.bytes[y * drawn.across * 4..(y + 1) * drawn.across * 4];
        row.copy_within(seam * 4..(drawn.across - 3) * 4, (seam + 3) * 4);
    }
    let (broken, _) = steps(&drawn, scale, &rects, clear);
    assert!(broken >= across / 2.0, "twin: a band shifted by three pixels is seen, a step of {broken:.3} along its stripes");
}
