//! A help mark's card: the block's demo, square, over its note, then Learn more, which opens the manual's section on
//! it. It opens as the hand reaches its mark, left of the mark's column and level with it, held inside the canvas; it
//! stands while the hand is on the mark or on it, waits `HELP_LINGER` for the hand crossing between, and a press closes it.

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use gpui::{
    AnyElement, App, Bounds, Div, InteractiveElement, IntoElement, ObjectFit, ParentElement, Pixels, Size, Stateful,
    StatefulInteractiveElement, Styled, StyledImage, Window, canvas, div, img,
};
use oni_i18n::tr;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

/// What a mark's card shows: the block's title in English, its note as shown, and the manual page it stands on.
#[derive(Clone)]
pub struct Card {
    pub subject: &'static str,
    pub note: gpui::SharedString,
    pub page: Option<&'static str>,
}

/// The card open: its mark's bounds, whether the hand is on the mark or on the card, since when it left both, and the
/// card's coming.
struct Open {
    card: Card,
    mark: Bounds<Pixels>,
    on: [bool; 2],
    left: Option<Instant>,
    come: Tween,
}

/// Where the hand may rest for a card to stand.
#[derive(Clone, Copy)]
enum Rest {
    Mark = 0,
    Card = 1,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// The manual's section on `subject` shown in the manual's own window beside `main`.
fn learn(subject: &str, page: Option<&str>, main: &mut Window, cx: &mut App) {
    crate::help::manual::open(oni_engine::manual::of_mark(subject, page), main, cx);
}

/// The subject of the card open, as a scripted run reads it back.
pub fn open_subject() -> Option<&'static str> {
    OPEN.with(|o| o.borrow().as_ref().map(|o| o.card.subject))
}

/// Whether the card of `subject` stands open.
pub fn open_on(subject: &str) -> bool {
    OPEN.with(|o| o.borrow().as_ref().is_some_and(|o| o.card.subject == subject))
}

/// The card of the mark at `mark`, in place of the one open; the same card again only stays.
fn open(card: Card, mark: Bounds<Pixels>, now: Instant) {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        match o.as_mut().filter(|o| o.card.subject == card.subject) {
            Some(open) => (open.left, open.mark) = (None, mark),
            None => {
                let mut come = Tween::at_rest(0.0);
                come.aim(1.0, motion::POP.get(), motion::WEIGHTED, now);
                *o = Some(Open { card, mark, on: [false; 2], left: None, come });
            }
        }
    });
}

/// The hand on or off the mark of `subject` or its card, in whichever order the two hear it: once off both, the card
/// waits for it to come back.
fn rest(subject: &str, at: Rest, over: bool, now: Instant) {
    OPEN.with(|o| {
        if let Some(open) = o.borrow_mut().as_mut().filter(|o| o.card.subject == subject) {
            open.on[at as usize] = over;
            open.left = (open.on == [false; 2]).then_some(now);
        }
    });
}

/// The card closed once the hand has been off its mark and itself `HELP_LINGER`; whether it closed.
fn lingered(now: Instant) -> bool {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let gone = o.as_ref().is_some_and(|o| o.left.is_some_and(|l| now >= l + theme::HELP_LINGER));
        if gone {
            *o = None;
        }
        gone
    })
}

/// The open card closed, by a press on it or by Escape, the innermost thing open.
pub fn close(window: &mut Window) {
    OPEN.with(|o| *o.borrow_mut() = None);
    window.refresh();
}


/// What assistive tools call a mark and its card.
fn named(card: &Card) -> String {
    oni_i18n::tr!("Help on {subject}", subject = oni_i18n::tr(card.subject))
}

/// The hand's wait checked once it may have run out.
fn linger(window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(theme::HELP_LINGER).await;
            let _ = cx.update(|window, _| {
                if lingered(motion::now()) {
                    window.refresh();
                }
            });
        })
        .detach();
}

/// The hand coming onto or leaving the mark or the card of `card`: a mark reached opens its card at `mark`, and once
/// the hand is off both the card waits for it.
fn felt(card: &Card, at: Rest, over: bool, mark: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if over && matches!(at, Rest::Mark) {
        open(card.clone(), mark, motion::now());
    }
    rest(card.subject, at, over, motion::now());
    if !over {
        linger(window, cx);
    }
}

/// The "?" `key` reaching `card`: the hand on it or a press opens the card, the hand leaving lets it wait.
pub fn reach(key: Stateful<Div>, card: Card) -> Stateful<Div> {
    let id = gpui::SharedString::from(format!("help-mark:{}", card.subject));
    let key = key.role(gpui::Role::Button).aria_label(named(&card)).aria_expanded(open_on(card.subject));
    let key = crate::ds::keycap::focus::control(key, &id, theme::radius_track());
    let seat = Rc::new(Cell::new(Bounds::default()));
    let laid = seat.clone();
    let record = canvas(move |b, _, _| laid.set(b), |_, (), _, _| {}).absolute().top_0().left_0().size_full();
    let (pressed, at) = (card.clone(), seat.clone());
    let key = key.child(record).on_hover(move |over, window, cx| {
        felt(&card, Rest::Mark, *over, seat.get(), window, cx);
        window.refresh();
    });
    key.on_click(move |_, window, _| {
        open(pressed.clone(), at.get(), motion::now());
        window.refresh();
    })
}

/// The card's left edge and the room its top moves in: left of its mark's column by `HELP_GAP`, level with the mark,
/// held `SPACE_SM` inside the canvas and the window; the left, the room's top and height, and the mark's drop in it.
fn placed(mark: Bounds<Pixels>, canvas: Bounds<Pixels>, window: Size<Pixels>) -> (f32, f32, f32, f32) {
    let inset = theme::SPACE_SM;
    let column = f32::from(canvas.right()).min(f32::from(mark.origin.x));
    let x = (column - theme::HELP_GAP - theme::HELP_CARD).min(f32::from(window.width) - inset - theme::HELP_CARD).max(inset);
    let (top, bottom) = (f32::from(canvas.origin.y) + inset, f32::from(canvas.bottom()) - inset);
    (x.round(), top.round(), (bottom - top).max(0.0).round(), (f32::from(mark.origin.y) - top).max(0.0).round())
}

/// The open card over the window, rising into place as a popover does; a press on it closes it alone.
pub fn layer(window: &Window) -> Option<AnyElement> {
    let now = motion::now();
    let (card, mark, come) = OPEN.with(|o| {
        let o = o.borrow();
        let open = o.as_ref()?;
        Some((open.card.clone(), open.mark, motion::Shown { at: open.come.at(now), moving: open.come.moving(now) }))
    })?;
    let canvas = crate::ds::geom::get("card").unwrap_or(Bounds::new(gpui::point(px(0.0), px(0.0)), window.viewport_size()));
    let (x, top, height, drop) = placed(mark, canvas, window.viewport_size());
    let face = view(&card).id("help-card").role(gpui::Role::Group).aria_label(named(&card)).occlude().opacity((2.0 * come.at).clamp(0.0, 1.0)).mt(px(((1.0 - come.at) * theme::SHEET_RISE).round()));
    let card = face.on_click(|_, window, _| close(window)).on_hover(move |over, window, cx| {
        felt(&card, Rest::Card, *over, mark, window, cx);
        window.refresh();
    });
    // The mark's drop yields first, so a card taller than the room under the mark rises to stay inside the canvas.
    let mut lead = div().flex_basis(px(drop)).min_h(px(0.0));
    lead.style().flex_shrink = Some(1.0);
    let room = div().absolute().left(px(x)).top(px(top)).h(px(height)).w(px(theme::HELP_CARD)).flex().flex_col();
    Some(room.child(lead).child(card.flex_none()).children(come.frames()).into_any_element())
}

/// The card's face: the panel's grey afloat, its demo square on its tile, its note, then Learn more.
fn view(card: &Card) -> Div {
    let side = px(theme::HELP_CARD - 2.0 * theme::SPACE_MD);
    let demo = crate::help::demos::clip(card.subject).map(|clip| {
        div().size(side).flex_none().rounded(theme::radius_badge()).overflow_hidden().bg(c(theme::TILE)).child(img(clip).size_full().object_fit(ObjectFit::Cover))
    });
    let (subject, page) = (card.subject, card.page);
    let words = div().text_color(c(theme::TEXT)).group_hover("learn-more", |s| s.underline()).child(tr("Learn more"));
    let arrow = icon("arrow-up-right", theme::LINK_ARROW, theme::TEXT_TERTIARY).group_hover("learn-more", |s| s.text_color(c(theme::TEXT)));
    let link = div().id("learn-more").role(gpui::Role::Button).aria_label(tr("Learn more")).group("learn-more").flex().items_center().gap(px(theme::SPACE_XXS)).cursor_pointer().child(words);
    let link = link.child(arrow).child(probe("learn-more")).on_click(move |_e, window, cx| {
        learn(subject, page, window, cx);
        close(window);
    });
    let face = crate::ds::outward(theme::PANEL, theme::radius_card(), 0.0).w(px(theme::HELP_CARD)).p(px(theme::SPACE_MD)).flex().flex_col();
    let face = face.gap(px(theme::SPACE_MD)).font_family(theme::FAMILY).text_size(px(theme::BODY_SIZE));
    face.children(demo).child(crate::ds::note(card.note.clone(), false).text_color(c(theme::TEXT))).child(link).child(probe("help-card"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn the_card_stands_left_of_its_mark_s_column_level_with_the_mark() {
        let (canvas, window) = (at(0.0, 52.0, 1100.0, 800.0), size(px(1500.0), px(900.0)));
        let (x, top, height, drop) = placed(at(1420.0, 300.0, 14.0, 14.0), canvas, window);
        assert_eq!(x + theme::HELP_CARD, 1100.0 - theme::HELP_GAP, "its right edge a gap left of the column the mark stands in");
        assert_eq!((top + drop, top + height), (300.0, 844.0), "level with the mark, the room ending inside the canvas");
        // The twin: a card laid from its mark alone would stand over the column, which the check above refuses.
        let from_mark = 1420.0 - theme::HELP_GAP - theme::HELP_CARD;
        assert_ne!(from_mark + theme::HELP_CARD, 1100.0 - theme::HELP_GAP);
        let (x, _, _, drop) = placed(at(4.0, 20.0, 14.0, 14.0), canvas, window);
        assert_eq!((x, drop), (theme::SPACE_SM, 0.0), "a mark at the window's edge keeps the card inside the window and the canvas");
    }

    #[test]
    fn the_card_waits_for_the_hand_crossing_to_it() {
        let (card, t0) = (Card { subject: "Lighting", note: "Light".into(), page: None }, Instant::now());
        open(card, at(0.0, 0.0, 14.0, 14.0), t0);
        rest("Lighting", Rest::Mark, true, t0);
        rest("Lighting", Rest::Mark, false, t0);
        assert!(!lingered(t0 + theme::HELP_LINGER / 2) && open_on("Lighting"), "it stands while the hand crosses");
        // The card hears the hand before the mark hears it leave: the card still holds it.
        rest("Lighting", Rest::Mark, true, t0);
        rest("Lighting", Rest::Card, true, t0);
        rest("Lighting", Rest::Mark, false, t0);
        assert!(!lingered(t0 + theme::HELP_LINGER * 2) && open_on("Lighting"), "the hand on the card holds it");
        rest("Lighting", Rest::Card, false, t0 + theme::HELP_LINGER * 2);
        assert!(lingered(t0 + theme::HELP_LINGER * 3) && !open_on("Lighting"), "twin: off both past the wait, it closes");
    }
}
