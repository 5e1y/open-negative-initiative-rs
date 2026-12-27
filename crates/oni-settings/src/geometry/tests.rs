use super::*;

const RAW: Size = (6000.0, 4000.0);

fn close(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.width - b.width).abs() < 1e-9 && (a.height - b.height).abs() < 1e-9
}

#[test]
fn a_mirror_keeps_the_crop_on_its_content() {
    let mut g = Geometry { crop: Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 }, measure_window: Some(Rect { x: 0.0, y: 0.0, width: 0.5, height: 0.5 }), ..Geometry::default() };
    g.mirror();
    assert!(g.mirrored && close(g.crop, Rect { x: 0.6, y: 0.2, width: 0.3, height: 0.4 }));
    assert!(close(g.measure_window.unwrap(), Rect { x: 0.5, y: 0.0, width: 0.5, height: 0.5 }));
    g.mirror_vertically();
    assert!(close(g.crop, Rect { x: 0.6, y: 0.4, width: 0.3, height: 0.4 }));
    // Twin: mirroring twice is the frame it started from.
    g.mirror();
    g.mirror_vertically();
    assert!(!g.mirrored && close(g.crop, Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 }));
}

/// Where a point of the raw scan, in fractions of it from its centre, y down, falls in the crop `g` keeps.
fn in_crop(g: &Geometry, p: (f64, f64)) -> (f64, f64) {
    let at = g.placing(RAW).on_frame(crate::cg::Point::new(p.0, p.1));
    (at.x, at.y)
}

#[test]
fn a_turn_and_a_mirror_keep_the_crop_and_the_angle_on_their_content() {
    let start = Geometry { crop: Rect { x: 0.3, y: 0.35, width: 0.2, height: 0.3 }, angle: 4.0, ..Geometry::default() };
    let points = [(0.35, 0.4), (0.45, 0.6), (0.4, 0.5)];
    let mut flipped = start;
    flipped.mirror();
    let mut turned = flipped;
    turned.rotate(1, RAW);
    for p in points {
        let (a, b, c) = (in_crop(&start, p), in_crop(&flipped, p), in_crop(&turned, p));
        assert!((b.0 - (1.0 - a.0)).abs() < 1e-3 && (b.1 - a.1).abs() < 1e-3, "flipped: {a:?} at {b:?}");
        // Mirrored, a turn counter-clockwise shows clockwise: the left edge rises to the top.
        assert!((c.0 - (1.0 - b.1)).abs() < 1e-3 && (c.1 - b.0).abs() < 1e-3, "turned: {b:?} at {c:?}");
        // Twin: the angle left as it was, the picture leans the other way in its frame.
        let leaning = in_crop(&Geometry { angle: 4.0, ..flipped }, p);
        assert!((leaning.0 - b.0).abs() + (leaning.1 - b.1).abs() > 1e-3 || p == (0.5, 0.5));
    }
}

#[test]
fn a_turn_stands_a_locked_ratio_the_other_way_up_and_cuts_nothing() {
    let mut g = Geometry { ratio: Some(AspectRatio::ThreeTwo), ..Geometry::default() };
    g.apply_ratio(RAW, None, Driving::Width);
    assert_eq!(g.crop, Rect::UNIT);
    g.rotate(1, RAW);
    assert!(g.portrait && close(g.crop, Rect::UNIT), "{:?}", g.crop);
    // Twin: the ratio left lying cuts the upright photo.
    let mut lying = Geometry { portrait: false, ..g };
    lying.apply_ratio(RAW, None, Driving::Width);
    assert!(lying.crop.height < 0.5);
}

#[test]
fn four_quarter_turns_return_the_frame_and_one_swaps_its_sides() {
    let start = Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 };
    let mut g = Geometry { crop: start, ..Geometry::default() };
    g.rotate(1, RAW);
    assert_eq!(g.quarter_turns, 1);
    assert!(close(g.crop, Rect { x: 0.4, y: 0.1, width: 0.4, height: 0.3 }));
    assert_eq!(g.oriented_size(RAW), (4000.0, 6000.0));
    g.rotate(3, RAW);
    assert!(g.quarter_turns == 0 && close(g.crop, start));
    // Twin: a negative turn goes the other way round.
    let mut back = Geometry { crop: start, ..Geometry::default() };
    back.rotate(-1, RAW);
    assert_eq!(back.quarter_turns, 3);
    assert!(!close(back.crop, Rect { x: 0.4, y: 0.1, width: 0.4, height: 0.3 }));
}

#[test]
fn a_ratio_cuts_the_frame_about_its_anchor_and_holds_the_floor() {
    let mut g = Geometry { ratio: Some(AspectRatio::Square), ..Geometry::default() };
    g.apply_ratio(RAW, None, Driving::Width);
    // Square on a 3:2 frame: the width shrinks to two thirds about the centre.
    assert!(close(g.crop, Rect { x: 1.0 / 6.0, y: 0.0, width: 2.0 / 3.0, height: 1.0 }), "{:?}", g.crop);
    let px = g.cropped_pixel_size(RAW);
    assert!((px.0 - px.1).abs() < 1e-6, "square in pixels: {px:?}");
    // Portrait flips the ratio.
    let mut p = Geometry { ratio: Some(AspectRatio::ThreeTwo), portrait: true, ..Geometry::default() };
    p.apply_ratio(RAW, None, Driving::Width);
    let px = p.cropped_pixel_size(RAW);
    assert!((px.1 / px.0 - 1.5).abs() < 1e-6, "{px:?}");
    // Anchored at the bottom-left corner, that corner stays.
    let mut a = Geometry { crop: Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }, ratio: Some(AspectRatio::Square), ..Geometry::default() };
    a.apply_ratio(RAW, Some((0.2, 0.1)), Driving::Width);
    assert!((a.crop.x - 0.2).abs() < 1e-9 && (a.crop.y - 0.1).abs() < 1e-9);
    // Twin: no ratio leaves the frame as it was.
    let mut free = Geometry { crop: Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }, ..Geometry::default() };
    free.apply_ratio(RAW, None, Driving::Width);
    assert!(close(free.crop, Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }));
}

#[test]
fn straightening_refits_the_frame_inside_the_turned_photo() {
    let g = Geometry::default();
    let s = g.straightened(5.0, RAW);
    // The full frame shrinks by the inscribed factor, about the centre.
    let (c, s5) = (5f64.to_radians().cos(), 5f64.to_radians().sin());
    let k = (RAW.0 / (RAW.0 * c + RAW.1 * s5)).min(RAW.1 / (RAW.0 * s5 + RAW.1 * c));
    assert!((s.crop.width - k).abs() < 1e-6 && (s.crop.height - k).abs() < 1e-6, "{:?} for {k}", s.crop);
    assert!((s.crop.x + s.crop.width / 2.0 - 0.5).abs() < 1e-9);
    // Every corner of the kept frame lies inside the turned photo.
    let t = 5f64.to_radians();
    for (fx, fy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let px = ((s.crop.x + fx * s.crop.width - 0.5) * RAW.0, (s.crop.y + fy * s.crop.height - 0.5) * RAW.1);
        let (u, v) = (px.0 * t.cos() + px.1 * t.sin(), -px.0 * t.sin() + px.1 * t.cos());
        assert!(u.abs() <= RAW.0 / 2.0 + 1e-6 && v.abs() <= RAW.1 / 2.0 + 1e-6, "corner ({fx}, {fy}) outside: {u} {v}");
    }
    // Twin: from the gesture's starting frame, going back to zero restores it; refitting live would ratchet.
    assert!(close(s.straightened(0.0, RAW).crop, s.crop));
    assert!(close(g.straightened(0.0, RAW).crop, Rect::UNIT));
}

#[test]
fn the_measuring_window_reads_inside_the_crop() {
    let mut g = Geometry { crop: Rect { x: 0.2, y: 0.2, width: 0.6, height: 0.6 }, ..Geometry::default() };
    let followed = g.read_in_crop().unwrap();
    assert!(close(followed, Rect { x: 0.08, y: 0.08, width: 0.84, height: 0.84 }), "{followed:?}");
    g.propose_measure_window();
    assert_eq!(g.measure_window, Some(g.crop), "laid on the crop it followed");
    assert!(close(g.read_in_crop().unwrap(), followed), "and reads what it read");
    assert!(close(read_as(absolute(followed, g.crop)), g.crop), "a reading and its window are each other's inverse");
    // Twin: read to its edge, the window would hold what stands round the picture.
    assert!(!close(g.crop, clear_of_margin(g.crop)));
    // Twin: a placed window is never replaced by a new proposal.
    g.measure_window = Some(Rect { x: 0.3, y: 0.3, width: 0.1, height: 0.1 });
    g.propose_measure_window();
    assert!(close(g.measure_window.unwrap(), Rect { x: 0.3, y: 0.3, width: 0.1, height: 0.1 }));
    assert_eq!(pixel_label((4000.4, 2666.6)), "4000 × 2667 px");
}
