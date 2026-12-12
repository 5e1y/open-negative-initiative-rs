//! The tip: a few words on the element the hand rests on, or on the key holding the keyboard, shown once there
//! `TIP_DELAY`, faded in quickly at the element's foot, or over its head for a key that rises, held inside the window;
//! gone at once as the hand leaves or presses, or as its element is no longer laid.

use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use gpui::{
    Anchor, AnyElement, App, Bounds, DispatchPhase, Div, Element, ElementId, GlobalElementId, HitboxBehavior, InspectorElementId, IntoElement,
    LayoutId, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Position, Role, SharedString, Stateful, StatefulInteractiveElement,
    Style, Styled, Window, anchored, canvas, deferred, div, point,
};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::time::Instant;

/// The tip under the hand: its words, the element it speaks of, since when the hand rests there, whether the hand
/// pressed it, whether it stands over its element, whether its element was laid this frame, and its fade once shown.
struct Tip {
    words: SharedString,
    anchor: Bounds<Pixels>,
    since: Instant,
    pressed: bool,
    rises: bool,
    laid: bool,
    fade: Option<Tween>,
}

/// The tip draws over every layer, a popover's included, and after every element, so it knows which were laid.
const OVER_ALL: usize = 3;

thread_local! {
    static TIP: RefCell<Option<Tip>> = const { RefCell::new(None) };
    /// The words the window shows, which a scripted run reads back.
    static SHOWN: RefCell<Option<SharedString>> = const { RefCell::new(None) };
    /// What keys tell their tips this frame: the bounds of those that rise, and of the one holding the keyboard.
    static RISING: RefCell<Vec<Bounds<Pixels>>> = const { RefCell::new(Vec::new()) };
    static HELD: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
}

/// Words shown while the hand rests on an element: a key's name and chord, what a press does; none for empty words.
/// An element assistive tools see takes them as its help, or as its name where it has none, a glyph's key.
pub trait Told: ParentElement + Sized + 'static {
    fn told(mut self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        if words.is_empty() {
            return self;
        }
        if let Some(element) = (&mut self as &mut dyn Any).downcast_mut::<Stateful<Div>>() {
            *element = spoken(std::mem::replace(element, gpui::InteractiveElement::id(div(), "told")), words.clone());
        }
        self.extend([anchor(words).into_any_element()]);
        self
    }
}

impl<E: ParentElement + 'static> Told for E {}

/// `element` telling assistive tools `words`: its help beside the name it has, else its name.
fn spoken(element: Stateful<Div>, words: SharedString) -> Stateful<Div> {
    let mut node = gpui::accesskit::Node::new(Role::Button);
    element.write_a11y_info(&mut node);
    match node.label() {
        Some(_) => element.aria_description(words),
        None => element.aria_label(words),
    }
}

/// The words the window shows now.
pub fn told_last() -> Option<SharedString> {
    SHOWN.with(|s| s.borrow().clone())
}

/// Laid in a key whose tip stands over it, so it never covers what lies under: a slider's `−` and `+` over the next
/// slider's name.
pub fn rises() -> impl IntoElement {
    canvas(|bounds, _, _| RISING.with(|r| r.borrow_mut().push(bounds)), |_, (), _, _| {}).absolute().top_0().left_0().size_full()
}

/// The key at `bounds` holds the keyboard this frame, told while laid: its tip speaks as under the hand.
pub fn holds_keyboard(bounds: Bounds<Pixels>) {
    HELD.with(|h| h.set(Some(bounds)));
}

/// An element's own reach for its tip: the hand over it, not under an element laid above, arms its words; leaving it or
/// pressing it takes them away.
fn anchor(words: SharedString) -> impl IntoElement {
    let prepaint = |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| window.insert_hitbox(bounds, HitboxBehavior::Normal);
    let paint = move |bounds: Bounds<Pixels>, hitbox: gpui::Hitbox, window: &mut Window, cx: &mut App| {
        let hovered = hitbox.is_hovered(window);
        let over = hovered || HELD.with(|h| h.get() == Some(bounds));
        let rises = RISING.with(|r| r.borrow().contains(&bounds));
        if follow(&words, bounds, over, rises, window.mouse_position(), motion::now()) {
            let wait = motion::TIP_DELAY.get();
            window.spawn(cx, async move |cx| {
                cx.background_executor().timer(wait).await;
                let _ = cx.update(|window, _| window.refresh());
            })
            .detach();
        }
        TIP.with(|t| t.borrow_mut().as_mut().filter(|tip| tip.words == words && tip.anchor == bounds).map(|tip| tip.laid = true));
        let (moved, pressed) = (hitbox.clone(), words.clone());
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && moved.is_hovered(window) != hovered {
                window.refresh();
            }
        });
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
                press(&pressed, bounds, window.mouse_position(), motion::now());
                window.refresh();
            }
        });
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// The tip as the hand stands at `at`, over the element at `bounds` or not: armed afresh when the hand comes onto it,
/// unless it rests on an element inside speaking for itself, and taken away when it leaves; whether it was armed.
fn follow(words: &SharedString, bounds: Bounds<Pixels>, over: bool, rises: bool, at: Point<Pixels>, now: Instant) -> bool {
    TIP.with(|t| {
        let mut t = t.borrow_mut();
        let ours = t.as_ref().is_some_and(|tip| tip.words == *words && tip.anchor == bounds);
        let inner = t.as_ref().is_some_and(|tip| tip.anchor != bounds && holds(bounds, tip.anchor) && tip.anchor.contains(&at));
        match (over, ours) {
            (true, false) if !inner => {
                *t = Some(Tip { words: words.clone(), anchor: bounds, since: now, pressed: false, rises, laid: false, fade: None });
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

/// The hand pressing the element at `bounds`: its tip, or that of an element inside it under the hand, hushes until the
/// hand comes onto an element anew, even pressed before the tip was armed, as AppKit's.
fn press(words: &SharedString, bounds: Bounds<Pixels>, at: Point<Pixels>, now: Instant) {
    TIP.with(|t| {
        let mut t = t.borrow_mut();
        match t.as_mut() {
            Some(tip) if tip.anchor == bounds || (holds(bounds, tip.anchor) && tip.anchor.contains(&at)) => tip.pressed = true,
            _ => *t = Some(Tip { words: words.clone(), anchor: bounds, since: now, pressed: true, rises: false, laid: false, fade: None }),
        }
    })
}

fn holds(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    outer.origin.x <= inner.origin.x && outer.origin.y <= inner.origin.y && outer.right() >= inner.right() && outer.bottom() >= inner.bottom()
}

/// Whether the tip of `words` on `anchor` still stands as the frame ends: unpressed, its element laid.
fn stands(words: &SharedString, anchor: Bounds<Pixels>) -> bool {
    TIP.with(|t| t.borrow().as_ref().is_some_and(|tip| tip.words == *words && tip.anchor == anchor && tip.laid && !tip.pressed))
}

/// The frame painted: a tip whose element was not laid is gone with it, and the keys tell their tips anew.
fn frame_ends() {
    TIP.with(|t| {
        let mut t = t.borrow_mut();
        match t.as_mut() {
            Some(tip) if tip.laid => tip.laid = false,
            _ => *t = None,
        }
    });
    RISING.with(|r| r.borrow_mut().clear());
    HELD.with(|h| h.set(None));
}

/// The tip standing over the window: once the hand has rested `TIP_DELAY` on its element, while it is still there and
/// pressed nothing, faded in at its element's left edge, `TIP_OFFSET` under its foot or over its head.
pub fn layer(_window: &Window) -> Option<AnyElement> {
    let now = motion::now();
    let card = TIP.with(|t| {
        let mut t = t.borrow_mut();
        let tip = t.as_mut().filter(|tip| !tip.pressed && now >= tip.since + motion::TIP_DELAY.get())?;
        let fade = tip.fade.get_or_insert_with(|| {
            let mut fade = Tween::at_rest(0.0);
            fade.aim(1.0, motion::QUICK.get(), motion::EASE_OUT, now);
            fade
        });
        let fade = motion::Shown { at: fade.at(now), moving: fade.moving(now) };
        Some(Card { element: card(tip.words.clone(), tip.anchor, tip.rises, fade), words: tip.words.clone(), anchor: tip.anchor })
    });
    Some(deferred(Gate { card }).with_priority(OVER_ALL).into_any_element())
}

/// The tip's card laid at its element: under its foot, or over its head for a key that rises.
fn card(words: SharedString, at: Bounds<Pixels>, rises: bool, fade: motion::Shown) -> AnyElement {
    let text = div().max_w(px(theme::TIP_WIDTH)).text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT));
    let card = crate::ds::outward(theme::TIP, theme::radius_track(), 0.0).px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS));
    let card = card.opacity(fade.at.clamp(0.0, 1.0)).child(text.child(words)).children(fade.frames()).child(crate::ds::geom::probe("tip"));
    let (corner, at) = placed(at, rises);
    anchored().anchor(corner).position(at).snap_to_window_with_margin(px(theme::SPACE_SM)).child(card).into_any_element()
}

/// The corner of the card laid at the point it stands on, for an element at `at`.
fn placed(at: Bounds<Pixels>, rises: bool) -> (Anchor, Point<Pixels>) {
    match rises {
        true => (Anchor::BottomLeft, point(at.origin.x.round(), (at.top() - px(theme::TIP_OFFSET)).round())),
        false => (Anchor::TopLeft, point(at.origin.x.round(), (at.bottom() + px(theme::TIP_OFFSET)).round())),
    }
}

struct Card {
    element: AnyElement,
    words: SharedString,
    anchor: Bounds<Pixels>,
}

/// The tip's card, painted only if its element was laid this frame, which is known once every other element is painted.
struct Gate {
    card: Option<Card>,
}

impl Element for Gate {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let id = match self.card.as_mut() {
            Some(card) => card.element.request_layout(window, cx),
            None => window.request_layout(Style { position: Position::Absolute, ..Style::default() }, [], cx),
        };
        (id, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(card) = self.card.as_mut() {
            card.element.prepaint(window, cx);
        }
        // Laid over all, the tip is the last laid: the keyboard's walk is whole, and what holds it is settled before any
        // control paints, so the one handed it takes Return in this very frame.
        crate::ds::keycap::focus::frame_ends(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let shown = self.card.as_mut().filter(|card| stands(&card.words, card.anchor));
        SHOWN.with(|s| *s.borrow_mut() = shown.as_ref().map(|card| card.words.clone()));
        if let Some(card) = shown {
            card.element.paint(window, cx);
        }
        frame_ends();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn standing() -> Option<(SharedString, bool)> {
        TIP.with(|t| t.borrow().as_ref().map(|t| (t.words.clone(), t.pressed)))
    }

    #[test]
    fn the_hand_coming_onto_an_element_arms_its_tip_and_leaving_takes_it_away() {
        let (key, now) = (at(10.0, 10.0, 40.0, 20.0), Instant::now());
        TIP.with(|t| *t.borrow_mut() = None);
        assert!(follow(&"Undo".into(), key, true, false, point(px(20.0), px(20.0)), now), "the hand on the key arms its words");
        assert!(!follow(&"Undo".into(), key, true, false, point(px(21.0), px(20.0)), now), "resting there arms nothing again");
        follow(&"Undo".into(), key, false, false, point(px(80.0), px(80.0)), now);
        assert!(standing().is_none(), "leaving the key takes its words away");
        // The twin: another element the hand is not on leaves the tip it did not arm.
        follow(&"Undo".into(), key, true, false, point(px(20.0), px(20.0)), now);
        follow(&"Redo".into(), at(60.0, 10.0, 40.0, 20.0), false, false, point(px(20.0), px(20.0)), now);
        assert_eq!(standing(), Some(("Undo".into(), false)), "a tip stays while its own element holds the hand");
    }

    #[test]
    fn an_element_inside_another_keeps_the_word() {
        let (row, key, hand, now) = (at(0.0, 0.0, 200.0, 40.0), at(10.0, 10.0, 40.0, 20.0), point(px(20.0), px(20.0)), Instant::now());
        TIP.with(|t| *t.borrow_mut() = None);
        follow(&"Undo".into(), key, true, false, hand, now);
        assert!(!follow(&"A row".into(), row, true, false, hand, now), "the row under the key does not take the tip");
        // The twin: off the key, the row speaks.
        follow(&"Undo".into(), key, false, false, point(px(150.0), px(20.0)), now);
        assert!(follow(&"A row".into(), row, true, false, point(px(150.0), px(20.0)), now), "the row's own words once the key is left");
    }

    #[test]
    fn a_press_hushes_the_tip_even_before_it_was_armed() {
        let (key, row, hand, now) = (at(10.0, 10.0, 40.0, 20.0), at(0.0, 0.0, 200.0, 40.0), point(px(20.0), px(20.0)), Instant::now());
        TIP.with(|t| *t.borrow_mut() = None);
        // A click comes down before any frame armed the key's words: the frame after keeps them hushed.
        press(&"Undo (⌘Z)".into(), key, hand, now);
        press(&"A row".into(), row, hand, now);
        assert!(!follow(&"Undo (⌘Z)".into(), key, true, false, hand, now), "the key pressed arms nothing anew");
        assert!(!follow(&"A row".into(), row, true, false, hand, now), "nor the row under it");
        assert_eq!(standing(), Some(("Undo (⌘Z)".into(), true)));
        // The twin: the hand come back onto the key arms its words again, unpressed.
        follow(&"Undo (⌘Z)".into(), key, false, false, point(px(150.0), px(30.0)), now);
        follow(&"Undo (⌘Z)".into(), key, true, false, hand, now);
        assert_eq!(standing(), Some(("Undo (⌘Z)".into(), false)));
    }

    #[test]
    fn a_tip_whose_element_is_no_longer_laid_is_gone() {
        let (key, hand, now) = (at(10.0, 10.0, 40.0, 20.0), point(px(20.0), px(20.0)), Instant::now());
        TIP.with(|t| *t.borrow_mut() = None);
        follow(&"Radius −".into(), key, true, false, hand, now);
        TIP.with(|t| t.borrow_mut().as_mut().map(|tip| tip.laid = true));
        assert!(stands(&"Radius −".into(), key), "laid this frame, it stands");
        frame_ends();
        assert!(!stands(&"Radius −".into(), key), "the next frame has not laid it yet");
        // A frame that lays nothing of it, the hand still: the tip goes with its element.
        frame_ends();
        assert!(standing().is_none(), "gone with the pane that laid it");
        // The twin: a tip laid again each frame stays.
        follow(&"Radius −".into(), key, true, false, hand, now);
        for _ in 0..3 {
            TIP.with(|t| t.borrow_mut().as_mut().map(|tip| tip.laid = true));
            assert!(stands(&"Radius −".into(), key));
            frame_ends();
        }
    }

    #[test]
    fn a_key_that_rises_lays_its_tip_over_its_head() {
        let key = at(100.0, 300.0, 24.0, 24.0);
        assert_eq!(placed(key, true), (Anchor::BottomLeft, point(px(100.0), px(300.0 - theme::TIP_OFFSET))));
        assert_eq!(placed(key, false), (Anchor::TopLeft, point(px(100.0), px(324.0 + theme::TIP_OFFSET))));
        // The twin: the foot's place is not the head's.
        assert_ne!(placed(key, true).1, placed(key, false).1);
    }
}
