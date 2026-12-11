use super::*;

fn track(page: f32, whole: f32, offset: f32) -> Track {
    Track { page, whole, offset }
}

#[test]
fn the_knob_stands_for_the_page_shown_never_shorter_than_its_floor() {
    assert!(!track(400.0, 400.5, 0.0).overflows() && track(400.0, 401.0, 0.0).overflows(), "a point of overflow is slack");
    assert_eq!(track(400.0, 800.0, 0.0).span(), 197.0, "half the content shown, half the track's room");
    let long = track(400.0, 100_000.0, 0.0);
    assert_eq!(long.span(), theme::SCROLL_KNOB_MIN);
    // Twin: the page's bare share of so long a content would leave a knob no hand could hold.
    assert!(long.room() * long.page / long.whole < 2.0);
    let (top, middle, end) = (track(400.0, 800.0, 0.0), track(400.0, 800.0, 200.0), track(400.0, 800.0, 400.0));
    assert_eq!((top.along(), middle.along(), end.along()), (3.0, 101.5, 200.0), "inset at the top, the room's end at the bottom");
    assert_eq!(middle.seek(middle.along()), 200.0, "a knob laid where it stands asks for the offset it shows");
    assert_eq!(track(400.0, 400.0, 0.0).along(), theme::SCROLL_INSET, "no overflow, no travel");
}

#[test]
fn a_press_on_the_track_pages_toward_the_pointer_until_the_knob_is_under_it() {
    let t = track(400.0, 2000.0, 0.0);
    assert_eq!(t.step(1.0, 380.0), Some(390.0), "a page down keeps ten points of the one before");
    assert_eq!(t.step(1.0, 50.0), None, "the knob already under the pointer");
    assert_eq!(t.step(-1.0, 380.0), None, "a page up from below the knob goes nowhere");
    assert_eq!(track(400.0, 2000.0, 1590.0).step(1.0, 398.0), Some(1600.0), "the last page stops at the content's end");
    // Twin: a page keeping nothing of the one before would land a full page down.
    assert_ne!(t.step(1.0, 380.0), Some(400.0));
}

#[test]
fn the_strip_grabs_the_knob_pages_the_track_and_jumps_with_option() {
    let now = Instant::now();
    let mut bar = Bar::new();
    bar.track = Some(track(400.0, 2000.0, 0.0));
    assert!(!press(&mut bar, 40.0, Modifiers::default(), now) && bar.grip == Some(37.0), "held where the hand took it");
    bar.grip = None;
    assert!(press(&mut bar, 380.0, Modifiers::default(), now) && bar.paging == 1.0, "a press below the knob pages down");
    assert_eq!(-f32::from(bar.handle.offset().y), 390.0);
    bar.paging = 0.0;
    let span = bar.track.map(Track::span).unwrap_or_default();
    let option = Modifiers { alt: true, ..Modifiers::default() };
    assert!(!press(&mut bar, 200.0, option, now) && bar.grip == Some(span / 2.0), "with Option it grabs the knob by its middle");
    let jumped = -f32::from(bar.handle.offset().y);
    assert_eq!(jumped, bar.track.map(|t| t.seek(200.0 - span / 2.0)).unwrap_or_default().round());
    // Twin: the plain press there would have paged instead of jumping.
    assert_ne!(jumped, 390.0 + 390.0);
}

#[test]
fn the_knob_is_lit_while_it_moves_and_a_moment_after() {
    let now = Instant::now();
    let mut bar = Bar::new();
    bar.track = Some(track(400.0, 2000.0, 0.0));
    assert!(!bar.lit(now), "at rest, out of sight");
    bar.stirred = Some(now);
    assert!(bar.lit(now + theme::SCROLL_LINGER / 2) && !bar.lit(now + theme::SCROLL_LINGER), "lit for the linger after a scroll");
    bar.near = true;
    assert!(bar.lit(now + theme::SCROLL_LINGER * 4), "and while the pointer nears the edge");
    // Twin: a content that fits shows no knob, scrolled or neared.
    bar.track = Some(track(400.0, 400.0, 0.0));
    assert!(!bar.lit(now));
}
