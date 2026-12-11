use super::*;
use gpui::{point, size};

fn card() -> Bounds<Pixels> {
    Bounds { origin: point(gpui::px(100.0), gpui::px(60.0)), size: size(gpui::px(800.0), gpui::px(500.0)) }
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(gpui::px(x), gpui::px(y))
}

#[test]
fn the_edge_peeks_only_within_its_zone_of_its_own_side() {
    assert!(peeks(Side::Panel, at(900.0 - 63.0, 300.0), card()), "63 pt from the right side, the panel's edge peeks");
    assert!(peeks(Side::Library, at(100.0, 300.0), card()), "on the left side itself, the library's edge peeks");
    // Twins: at the zone's end, past the side, off the card's height or by the other side, nothing peeks.
    assert!(!peeks(Side::Panel, at(900.0 - 64.0, 300.0), card()));
    assert!(!peeks(Side::Panel, at(901.0, 300.0), card()), "past the side lies another column, whose hand stirs none");
    assert!(!peeks(Side::Panel, at(890.0, 570.0), card()));
    assert!(!peeks(Side::Library, at(890.0, 300.0), card()));
}

#[test]
fn a_column_left_with_no_press_goes_back_and_one_left_after_a_press_is_held() {
    let mut slid = Slid::new(true);
    slid.met();
    slid.hovered(true, false, 4);
    assert!(slid.revealed);
    slid.hovered(false, false, 4);
    assert!(!slid.revealed && !slid.held, "no press since it came: the pointer gone, the column goes");
    // Twin: a press in it opened a menu that took the pointer, so it stays out, held.
    slid.hovered(true, false, 4);
    slid.hovered(false, false, 5);
    assert!(slid.revealed && slid.held, "{slid:?}");
}

#[test]
fn a_held_column_goes_back_once_the_card_has_the_pointer_and_no_button_holds_it() {
    let mut slid = Slid::new(true);
    slid.hovered(true, false, 0);
    slid.hovered(false, false, 1);
    assert!(!slid.settle(true, true) && slid.revealed, "a knob dragged onto the card keeps its column");
    assert!(!slid.settle(false, false) && slid.revealed, "off the card, under a menu, it stays");
    assert!(slid.settle(true, false) && !slid.revealed, "the card under a free pointer takes it back");
    // Twin: a column left straight onto the card goes at once, with no hold to settle.
    let mut left = Slid::new(true);
    left.hovered(true, false, 0);
    left.hovered(false, true, 1);
    assert!(!left.revealed && !left.held);
}

#[test]
fn the_column_slides_out_softly_and_goes_back_at_once() {
    let (t0, pace) = (Instant::now(), motion::REVEAL.full());
    let mut slid = Slid::new(true);
    slid.peeking = true;
    slid.aim(356.0, pace, t0);
    assert_eq!(slid.shown(t0 + pace).at, theme::PEEK, "near the side, its edge out");
    slid.met();
    slid.aim(356.0, pace, t0 + pace);
    let midway = slid.shown(t0 + pace + pace / 2).at;
    assert!(midway > theme::PEEK && midway < 356.0, "on its way out: {midway}");
    assert_eq!(slid.shown(t0 + pace * 2).at, 356.0);
    slid.back();
    slid.peeking = false;
    slid.aim(356.0, pace, t0 + pace * 2);
    // Twin: the way back takes no time at all, where the way out took its pace.
    assert_eq!(slid.shown(t0 + pace * 2).at, 0.0);
    assert!(!slid.shown(t0 + pace * 2).moving);
    let mut unfloated = Slid::new(false);
    unfloated.met();
    unfloated.aim(356.0, pace, t0);
    assert_eq!(unfloated.shown(t0 + pace).at, 0.0, "a column that does not float never comes out");
}

#[test]
fn a_column_met_at_its_edge_and_never_entered_goes_back_once_the_pointer_lies_past_it() {
    let mut slid = Slid::new(true);
    slid.met();
    assert!(!slid.strayed(false, false) && slid.revealed, "the pointer within its reach keeps it out");
    assert!(!slid.strayed(true, true) && slid.revealed, "a button down keeps it");
    assert!(slid.strayed(true, false) && !slid.revealed, "past it on the card, no button down, it goes");
    // Twin: one entered is left to its own leaving, one held to its settling.
    let mut entered = Slid::new(true);
    entered.hovered(true, false, 0);
    assert!(!entered.strayed(true, false) && entered.revealed);
    let mut held = Slid::new(true);
    held.hovered(true, false, 0);
    held.hovered(false, false, 1);
    assert!(!held.strayed(true, false) && held.revealed && held.held);
    let reach = Side::Panel.width();
    assert!(past(Side::Panel, at(900.0 - reach, 300.0), card()), "just past the panel's reach");
    assert!(!past(Side::Panel, at(901.0 - reach, 300.0), card()), "within it");
    assert!(!past(Side::Panel, at(300.0, 570.0), card()), "off the card's height");
    assert!(past(Side::Library, at(100.0 + Side::Library.width(), 300.0), card()));
}
