//! The tip: a few words on the element the hand rests on, shown once the hand has rested there `TIP_DELAY`, faded in
//! quickly at the element's foot, held inside the window; gone at once as the hand leaves or presses.

use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use gpui::{
    Anchor, AnyElement, App, Bounds, DispatchPhase, HitboxBehavior, IntoElement, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels,
    SharedString, Styled, Window, anchored, canvas, div, point,
};
use std::cell::RefCell;
use std::time::Instant;

/// The tip under the hand: its words, the element it speaks of, since when the hand rests there, whether the hand
/// pressed it, and its fade once shown.
struct Tip {
    words: SharedString,
    anchor: Bounds<Pixels>,
    since: Instant,
    pressed: bool,
    fade: Option<Tween>,
}

thread_local! {
    static TIP: RefCell<Option<Tip>> = const { RefCell::new(None) };
    /// The words the window shows, which a scripted run reads back.
    static SHOWN: RefCell<Option<SharedString>> = const { RefCell::new(None) };
}

/// Words shown while the hand rests on an element: a key's name and chord, what a press does; none for empty words.
pub trait Told: ParentElement + Sized {
    fn told(mut self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        if !words.is_empty() {
            self.extend([anchor(words).into_any_element()]);
        }
        self
    }
}

impl<E: ParentElement> Told for E {}

/// The words the window shows now.
pub fn told_last() -> Option<SharedString> {
    SHOWN.with(|s| s.borrow().clone())
}

/// An element's own reach for its tip: the hand over it, not under an element laid above, arms its words; leaving it or
/// pressing it takes them away.
fn anchor(words: SharedString) -> impl IntoElement {
    let prepaint = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| window.insert_hitbox(bounds, HitboxBehavior::Normal);
    let paint = move |bounds: Bounds<Pixels>, hitbox: gpui::Hitbox, window: &mut Window, cx: &mut App| {
        let over = hitbox.is_hovered(window);
        if follow(&words, bounds, over, window.mouse_position(), motion::now()) {
            let wait = motion::TIP_DELAY.get();
            window.spawn(cx, async move |cx| {
                cx.background_executor().timer(wait).await;
                let _ = cx.update(|window, _| window.refresh());
            })
            .detach();
        }
        let pressed = hitbox.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && hitbox.is_hovered(window) != over {
                window.refresh();
            }
        });
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && pressed.is_hovered(window) {
                TIP.with(|t| t.borrow_mut().as_mut().map(|tip| tip.pressed = true));
                window.refresh();
            }
        });
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// The tip as the hand stands at `at`, over the element at `bounds` or not: armed afresh when the hand comes onto it,
/// unless it rests on an element inside speaking for itself, and taken away when it leaves; whether it was armed.
fn follow(words: &SharedString, bounds: Bounds<Pixels>, over: bool, at: gpui::Point<Pixels>, now: Instant) -> bool {
    TIP.with(|t| {
        let mut t = t.borrow_mut();
        let ours = t.as_ref().is_some_and(|tip| tip.words == *words && tip.anchor == bounds);
        let inner = t.as_ref().is_some_and(|tip| tip.anchor != bounds && holds(bounds, tip.anchor) && tip.anchor.contains(&at));
        match (over, ours) {
            (true, false) if !inner => {
                *t = Some(Tip { words: words.clone(), anchor: bounds, since: now, pressed: false, fade: None });
                true
            }
            (false, true) => {
                *t = None;
                false
            }
            _ => false,
        }
    })
}

fn holds(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    outer.origin.x <= inner.origin.x && outer.origin.y <= inner.origin.y && outer.right() >= inner.right() && outer.bottom() >= inner.bottom()
}

/// The tip standing over the window: once the hand has rested `TIP_DELAY` on its element, while it is still there and
/// pressed nothing, faded in at its element's left edge, `TIP_OFFSET` under its foot.
pub fn layer(window: &Window) -> Option<AnyElement> {
    let now = motion::now();
    let shown = TIP.with(|t| {
        let mut t = t.borrow_mut();
        let tip = t.as_mut().filter(|tip| !tip.pressed && tip.anchor.contains(&window.mouse_position()))?;
        if now < tip.since + motion::TIP_DELAY.get() {
            return None;
        }
        let fade = tip.fade.get_or_insert_with(|| {
            let mut fade = Tween::at_rest(0.0);
            fade.aim(1.0, motion::QUICK.get(), motion::EASE_OUT, now);
            fade
        });
        let fade = motion::Shown { at: fade.at(now), moving: fade.moving(now) };
        Some((tip.words.clone(), tip.anchor, fade))
    });
    SHOWN.with(|s| *s.borrow_mut() = shown.as_ref().map(|s| s.0.clone()));
    let (words, at, fade) = shown?;
    let text = div().max_w(px(theme::TIP_WIDTH)).text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT));
    let card = crate::ds::outward(theme::TIP, theme::radius_track(), 0.0).px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS));
    let card = card.opacity(fade.at.clamp(0.0, 1.0)).child(text.child(words)).child(crate::ds::geom::probe("tip")).children(fade.frames());
    let foot = point(at.origin.x.round(), (at.bottom() + px(theme::TIP_OFFSET)).round());
    let placed = anchored().anchor(Anchor::TopLeft).position(foot).snap_to_window_with_margin(px(theme::SPACE_SM));
    Some(placed.child(card).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn the_hand_coming_onto_an_element_arms_its_tip_and_leaving_takes_it_away() {
        let (key, now) = (at(10.0, 10.0, 40.0, 20.0), Instant::now());
        assert!(follow(&"Undo".into(), key, true, point(px(20.0), px(20.0)), now), "the hand on the key arms its words");
        assert!(!follow(&"Undo".into(), key, true, point(px(21.0), px(20.0)), now), "resting there arms nothing again");
        follow(&"Undo".into(), key, false, point(px(80.0), px(80.0)), now);
        assert!(TIP.with(|t| t.borrow().is_none()), "leaving the key takes its words away");
        // The twin: another element the hand is not on leaves the tip it did not arm.
        follow(&"Undo".into(), key, true, point(px(20.0), px(20.0)), now);
        follow(&"Redo".into(), at(60.0, 10.0, 40.0, 20.0), false, point(px(20.0), px(20.0)), now);
        assert!(TIP.with(|t| t.borrow().as_ref().is_some_and(|t| t.words == "Undo")), "a tip stays while its own element holds the hand");
    }

    #[test]
    fn an_element_inside_another_keeps_the_word() {
        let (row, key, hand, now) = (at(0.0, 0.0, 200.0, 40.0), at(10.0, 10.0, 40.0, 20.0), point(px(20.0), px(20.0)), Instant::now());
        TIP.with(|t| *t.borrow_mut() = None);
        follow(&"Undo".into(), key, true, hand, now);
        assert!(!follow(&"A row".into(), row, true, hand, now), "the row under the key does not take the tip");
        // The twin: off the key, the row speaks.
        follow(&"Undo".into(), key, false, point(px(150.0), px(20.0)), now);
        assert!(follow(&"A row".into(), row, true, point(px(150.0), px(20.0)), now), "the row's own words once the key is left");
    }
}
