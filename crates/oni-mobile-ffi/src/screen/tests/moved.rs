//! The view under a hand: pinched, panned, tapped, set, and kept as another photo opens.

use super::*;

/// A photo of 6000 by 4000 on a surface 1080 across: Fit is 0.18.
fn pinched() -> Look {
    looking((6000.0, 4000.0), (1080.0, 2000.0), Bands::default())
}

/// The hand's raw scale taken to `raw` about the stage's centre.
fn pinch_to(look: &mut Look, raw: f64) -> Felt {
    let from = look.hand.map_or(0.18, |h| h.raw);
    look.gesture(raw / from, (540.0, 1000.0), (0.0, 0.0))
}

#[test]
fn a_pinch_below_fit_gives_way_and_rests_fitted() {
    let mut look = pinched();
    let felt = pinch_to(&mut look, 0.09);
    let give = 0.18 * (1.0 - 0.15 * (1.0 - (-1.5f64).exp()));
    assert!(close(felt.scale, give) && felt.loose && !felt.fitted, "{felt:?}");
    assert_eq!(look.rest().scale, None, "it rests fitted");
    // Twin: a plain ratio would show half of Fit.
    assert!((felt.scale - 0.09).abs() > 0.01);
}

#[test]
fn a_pinch_is_caught_by_100_percent_within_4_and_let_go_past_6() {
    let mut look = pinched();
    let felt = |f: Felt| (f.caught, (f.scale * 1e6).round() / 1e6);
    assert_eq!(felt(pinch_to(&mut look, 0.5)), (None, 0.5));
    assert_eq!(felt(pinch_to(&mut look, 0.95)), (None, 0.95), "5 % off catches nothing");
    assert_eq!(felt(pinch_to(&mut look, 0.97)), (Some(Detent::Hundred), 1.0));
    assert_eq!(felt(pinch_to(&mut look, 1.05)), (None, 1.0), "held, told once");
    assert_eq!(felt(pinch_to(&mut look, 1.07)), (None, 1.07), "let go past 6 %");
    assert_eq!(felt(pinch_to(&mut look, 1.05)), (None, 1.05), "not caught again outside 4 %");
    assert_eq!(felt(pinch_to(&mut look, 1.03)), (Some(Detent::Hundred), 1.0));
    // Twin: back to Fit, Fit catches and the view is fitted.
    let fit = pinch_to(&mut look, 0.185);
    assert_eq!((fit.caught, fit.fitted), (Some(Detent::Fit), true));
}

#[test]
fn the_ceiling_is_told_once_as_it_is_met() {
    let mut look = pinched();
    let met = pinch_to(&mut look, 18.0);
    assert!(met.bound && met.scale == 4.0, "{met:?}");
    assert!(!pinch_to(&mut look, 20.0).bound, "told once");
    assert!(!pinch_to(&mut look, 2.0).bound);
    // Twin: left and met again, it is told again.
    assert!(pinch_to(&mut look, 18.0).bound);
}

#[test]
fn a_pan_past_an_edge_follows_a_third_and_rests_on_the_edge() {
    let mut look = pinched();
    look.reach = 48.0;
    look.set(Some(1.0), (0.0, 0.5), false);
    let limit = look.framing().limit(1.0);
    let at = (540.0, 1000.0);
    let first = look.gesture(1.0, at, (30.0, 0.0));
    assert!(!first.bound && first.loose);
    assert!(close(look.viewport.offset.0, limit.0 + 10.0), "a third of 30 past the edge");
    let stop = look.gesture(1.0, at, (1000.0, 0.0));
    assert!(stop.bound && close(look.viewport.offset.0, limit.0 + 48.0));
    assert!(!look.gesture(1.0, at, (10.0, 0.0)).bound, "told once");
    // Its rest lays the edge on the stage's, the scale kept.
    let rest = look.rest();
    look.set(rest.scale, (rest.cx, rest.cy), false);
    assert_eq!(look.viewport.scale, Some(1.0));
    assert!(close(look.viewport.offset.0, limit.0));
    // Twin: a pan within the edges is lawful, its rest itself.
    look.gesture(1.0, at, (-500.0, 0.0));
    let (view, rest) = (look.view(), look.rest());
    assert!(close(view.cx, rest.cx) && close(view.cy, rest.cy) && view.scale == rest.scale);
}

#[test]
fn a_view_held_by_an_animation_passes_where_a_hand_reaches_and_rests_lawful() {
    let mut look = pinched();
    look.reach = 48.0;
    look.set(Some(0.1), (0.5, 0.5), true);
    assert!(close(look.viewport.scale.unwrap(), hand::least(0.18)), "held at the least a pinch shows");
    assert_eq!(look.rest().scale, None);
    look.set(Some(9.0), (0.5, 0.5), true);
    assert_eq!(look.viewport.scale, Some(4.0), "no deeper than the stop");
    // Twin: unheld, a scale below Fit is fitted at once.
    look.set(Some(0.1), (0.5, 0.5), false);
    assert!(look.viewport.is_fitted());
}

#[test]
fn a_view_set_lays_the_point_asked_at_the_stage_centre() {
    let mut look = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
    look.set(Some(1.0), (0.3, 0.6), false);
    let shown = look.displayed().unwrap();
    let point =
        |s: &Displayed, (fx, fy): (f64, f64)| (s.photo.left + fx * (s.photo.right - s.photo.left), s.photo.top + fy * (s.photo.bottom - s.photo.top));
    assert_eq!(point(&shown, (0.3, 0.6)), (1600.0, 540.0));
    assert_eq!((shown.scale, shown.fitted), (1.0, false), "on 100 %, not an ulp beside it");
    // Twin: the offset signed the other way lays the point as far on the other side.
    let mirrored = Displayed::of(&Viewport { scale: Some(1.0), offset: (-1200.0, 400.0) }, &look.framing(), look.turn);
    assert_ne!(point(&mirrored, (0.3, 0.6)), (1600.0, 540.0));
    // A scale no larger than fitted fits, and a point past the edge is held where a pan reaches.
    look.set(Some(0.1), (0.3, 0.6), false);
    assert!(look.viewport.is_fitted());
    look.set(Some(1.0), (1.0, 1.0), false);
    let corner = look.displayed().unwrap().photo;
    assert_eq!((corner.right, corner.bottom), (2400.0, 1080.0));
}

#[test]
fn a_double_tap_holds_the_point_under_it_on_a_stage_set_aside() {
    let mut look = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
    let tap = (1500.0, 500.0);
    let under = look.on_photo(tap).unwrap();
    assert_eq!(look.on_photo((400.0, 500.0)), None, "the band beside the stage is off the fitted photo");
    look.toggle(tap);
    assert_eq!(look.viewport.scale, Some(1.0));
    let after = look.on_photo(tap).unwrap();
    assert!((after.0 - under.0).abs() < 1e-9 && (after.1 - under.1).abs() < 1e-9, "{under:?} {after:?}");
    // Twin: zoomed about the surface's point, not the stage's, the tapped point walks away.
    let mut astray = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
    astray.viewport.zoom_to(1.0, tap, astray.full, astray.stage.size);
    assert!((astray.on_photo(tap).unwrap().0 - under.0).abs() > 0.05);
    look.toggle(tap);
    assert!(look.viewport.is_fitted());
}

#[test]
fn a_double_tap_back_to_fit_lays_the_mat_again_and_a_pinch_holds_its_point() {
    let mut look = matted((6000.0, 4000.0), 300.0);
    let fitted = look.displayed().unwrap();
    let tap = (700.0, 600.0);
    let under = look.on_photo(tap).unwrap();
    look.toggle(tap);
    let after = look.on_photo(tap).unwrap();
    assert!(close(after.0, under.0) && close(after.1, under.1), "{under:?} {after:?}");
    look.gesture(1.3, (500.0, 900.0), (0.0, 0.0));
    look.gesture(1.0, (0.0, 0.0), (-80.0, 40.0));
    look.toggle(tap);
    assert_eq!(look.displayed().unwrap(), fitted);
    // Twin: a pinch about the surface's point rather than the stage's walks the point away on a stage set aside.
    let mut aside = Look { full: (6000.0, 4000.0), mat: MAT, ..Look::default() };
    aside.stage_on((2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
    let tap = (1500.0, 500.0);
    let under = aside.on_photo(tap).unwrap();
    let mut astray = aside.clone();
    aside.gesture(2.0, tap, (0.0, 0.0));
    let framing = astray.framing();
    framing.zoom_to(&mut astray.viewport, 2.0 * framing.fit(), tap);
    let (held, walked) = (aside.on_photo(tap).unwrap(), astray.on_photo(tap).unwrap());
    assert!(close(held.0, under.0) && close(held.1, under.1), "{under:?} {held:?}");
    assert!((walked.0 - under.0).abs() > 0.05);
}

#[test]
fn another_photo_keeps_the_loupe_by_its_shape_and_its_scale_by_its_size() {
    let zoomed = || {
        let mut look = pinched();
        look.photo = Some(0);
        look.set(Some(1.0), (0.3, 0.6), false);
        look
    };
    let centred = |look: &Look| look.framing().centred(&look.viewport);
    let turn = Turn::default();
    let mut same = zoomed();
    same.opened(1, Some((6060.0, 4040.0)), turn, true);
    let c = centred(&same);
    assert_eq!(same.viewport.scale, Some(1.0), "a size within 2 % keeps the scale");
    assert!(close(c.0, 0.3) && close(c.1, 0.6), "{c:?}");
    let mut half = zoomed();
    half.opened(1, Some((3000.0, 2000.0)), turn, true);
    assert!(close(half.viewport.scale.unwrap(), 2.0), "the same scale against Fit");
    assert!(close(centred(&half).0, 0.3));
    // Twin: another shape, a fitted view, a base awaited or a size unread each open fitted.
    let mut other = zoomed();
    other.opened(1, Some((4000.0, 6000.0)), turn, true);
    assert!(other.viewport.is_fitted());
    let mut fitted = pinched();
    fitted.opened(1, Some((6000.0, 4000.0)), turn, true);
    assert!(fitted.viewport.is_fitted());
    let mut awaited = zoomed();
    awaited.opened(1, Some((6000.0, 4000.0)), turn, false);
    assert!(awaited.viewport.is_fitted());
    let mut unread = zoomed();
    unread.opened(1, None, turn, true);
    assert!(unread.viewport.is_fitted() && unread.displayed().is_none());
}
