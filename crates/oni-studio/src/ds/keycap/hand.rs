//! A key's hand: the pointer over it, a press held down `motion::HOLD` at least however short the tap, the click it
//! makes going down and coming up, and how far a keycap has sunk, each key's kept under its id.

use crate::app::clicks;
use crate::ds::motion::{self, Tween};
use crate::ds::theme;
use gpui::{App, DispatchPhase, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString, Styled, Window, canvas};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The hand on one key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    over: bool,
    down: Option<Instant>,
    up: Option<Instant>,
    /// Come back up under the pointer: rising to the hover's depth is a release, not a press.
    lifted: bool,
    sounds: bool,
    depth: Tween,
}

/// What a key shows of the hand now: the pointer over it, held down, how far its cap has sunk and whether it still
/// moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub over: bool,
    pub held: bool,
    pub depth: f32,
    pub moving: bool,
}

impl Touch {
    /// The veil the hand lays over the key's face: a step firmer held than under the pointer.
    pub fn veil(self) -> Option<theme::Colour> {
        if self.held {
            Some(theme::PRESSED)
        } else {
            self.over.then_some(theme::HAND)
        }
    }

    /// The veil over a raised keycap's face: a flat key's held, a lighter one under the pointer.
    pub fn cap_veil(self) -> Option<theme::Colour> {
        if self.held { Some(theme::PRESSED) } else { self.over.then_some(theme::KEYCAP_HAND) }
    }
}

impl Hand {
    fn new(sounds: bool) -> Self {
        Hand { over: false, down: None, up: None, lifted: false, sounds, depth: Tween::at_rest(0.0) }
    }

    fn held(&self) -> bool {
        self.down.is_some()
    }

    /// The depth aimed at from `at`: the whole way held, a quarter under the pointer; sinking on the press's curve,
    /// rising on the release's.
    fn aim(&mut self, at: Instant) {
        let to = if self.held() { 1.0 } else if self.over { theme::KEY_HOVER_DEPTH } else { 0.0 };
        let sinking = self.held() || (self.over && !self.lifted);
        let (pace, curve) = if sinking { (motion::PRESS, motion::SINKING) } else { (motion::RELEASE, motion::RISING) };
        self.depth.aim(to, pace.get(), curve, at);
    }

    /// The pointer came over the key or left it; whether what it shows changes.
    pub fn hover(&mut self, over: bool, now: Instant) -> bool {
        if over == self.over {
            return false;
        }
        self.over = over;
        self.lifted &= over;
        self.aim(now);
        true
    }

    /// Pressed at `now`, its click with it.
    pub fn press(&mut self, now: Instant) {
        (self.down, self.up, self.lifted) = (Some(now), None, false);
        self.aim(now);
        if self.sounds {
            clicks::press();
        }
    }

    /// Let go at `now`: up at once past its hold, else as the hold ends; whether it rose now.
    pub fn release(&mut self, now: Instant) -> bool {
        if !self.held() || self.up.is_some() {
            return false;
        }
        self.up = Some(now);
        self.settle(now)
    }

    /// When a key let go comes up: at its release, or at the end of its hold if that comes later.
    pub fn rises_at(&self) -> Option<Instant> {
        Some(self.up?.max(self.down? + motion::HOLD.get()))
    }

    /// Up if its time has come by `now`, its click following the cap rather than the finger; whether it rose.
    pub fn settle(&mut self, now: Instant) -> bool {
        let Some(at) = self.rises_at().filter(|at| *at <= now) else { return false };
        (self.down, self.up, self.lifted) = (None, None, true);
        self.aim(at);
        if self.sounds {
            clicks::release();
        }
        true
    }

    pub fn touch(&self, now: Instant) -> Touch {
        Touch { over: self.over, held: self.held(), depth: self.depth.at(now), moving: self.depth.moving(now) }
    }
}

thread_local! {
    static HANDS: RefCell<HashMap<String, Hand>> = RefCell::new(HashMap::new());
}

fn with<R>(f: impl FnOnce(&mut HashMap<String, Hand>) -> R) -> R {
    HANDS.with(|h| f(&mut h.borrow_mut()))
}

/// What key `id` shows of the hand now; out of reach it lets go at once and shows none.
pub fn touch(id: &str, live: bool) -> Touch {
    let now = motion::now();
    with(|hands| {
        if !live {
            if hands.remove(id).is_some_and(|hand| hand.held() && hand.sounds) {
                clicks::release();
            }
            return Touch::default();
        }
        let touch = hands.get_mut(id).map_or_else(Touch::default, |hand| {
            hand.settle(now);
            hand.touch(now)
        });
        // A key the hand has left for good keeps no hand, so the store holds only the keys under it.
        if touch == Touch::default() {
            hands.remove(id);
        }
        touch
    })
}

/// Key `id` held down or let go by its own key on the keyboard: its cap sinks and rises as under a press, silent, as
/// the keyboard made its own sound. Once let go, how long till it rises, none past its hold.
pub fn hold(id: &str, down: bool) -> Option<Duration> {
    struck(id, down, false)
}

/// Key `id` pressed or let go by Return or Space as the hand presses it, its click with it where `sounds`; once let go,
/// how long till it rises, none past its hold.
pub fn struck(id: &str, down: bool, sounds: bool) -> Option<Duration> {
    let now = motion::now();
    with(|hands| match (down, hands.get_mut(id)) {
        (true, Some(hand)) if hand.held() => None,
        (true, _) => {
            hands.entry(id.to_owned()).or_insert(Hand::new(sounds)).press(now);
            None
        }
        (false, Some(hand)) if hand.held() => {
            hand.release(now);
            Some(hand.rises_at().map_or(Duration::ZERO, |at| at.saturating_duration_since(now)))
        }
        (false, _) => None,
    })
}

/// The pointer over key `id` or not; whether what it shows changes.
fn hover(id: &str, over: bool, sounds: bool, now: Instant) -> bool {
    with(|hands| match hands.get_mut(id) {
        Some(hand) => hand.hover(over, now),
        None if over => hands.entry(id.to_owned()).or_insert(Hand::new(sounds)).hover(true, now),
        None => false,
    })
}

/// Every key held let go at `now`, the button come up wherever the pointer is; whether one rose, and how long till the
/// last held on rises.
fn let_go(now: Instant) -> (bool, Option<Duration>) {
    with(|hands| {
        let rose = hands.values_mut().fold(false, |rose, hand| hand.release(now) | rose);
        let waits = hands.values().filter_map(Hand::rises_at).max().map(|at| at.saturating_duration_since(now));
        (rose, waits)
    })
}

fn settle_all(now: Instant) -> bool {
    with(|hands| hands.values_mut().fold(false, |rose, hand| hand.settle(now) | rose))
}

fn moving(id: &str, now: Instant) -> bool {
    with(|hands| hands.get(id).is_some_and(|hand| hand.depth.moving(now)))
}

/// The hand's sense of key `id`, filling it: the pointer coming and going, a press and its release, and the frames its
/// cap moves in; `sounds` whether it clicks.
pub fn sense(id: SharedString, sounds: bool) -> impl IntoElement {
    canvas(
        |bounds, window, _cx| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_bounds, hitbox, window, _cx| {
            let now = motion::now();
            // A layout moved under a still pointer is caught here, a frame late.
            if hover(&id, hitbox.is_hovered(window), sounds, now) || moving(&id, now) {
                window.request_animation_frame();
            }
            let (over, key) = (hitbox.clone(), id.clone());
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _cx| {
                if phase == DispatchPhase::Capture && hover(&key, over.is_hovered(window), sounds, motion::now()) {
                    window.refresh();
                }
            });
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _cx| {
                if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) {
                    with(|hands| hands.entry(id.to_string()).or_insert(Hand::new(sounds)).press(motion::now()));
                    window.refresh();
                }
            });
            window.on_mouse_event(|e: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                    released(window, cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The button came up: keys past their hold rise now, the others as their hold ends, even gone from the window.
fn released(window: &mut Window, cx: &mut App) {
    let (rose, waits) = let_go(motion::now());
    if rose {
        window.refresh();
    }
    let Some(wait) = waits else { return };
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, _| {
                if settle_all(motion::now()) {
                    window.refresh();
                }
            });
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn the_pointer_sinks_a_cap_a_quarter_and_a_press_the_whole_way() {
        let t0 = Instant::now();
        let mut hand = Hand::new(false);
        assert!(hand.hover(true, t0));
        assert!(!hand.hover(true, t0), "twin: the pointer still over changes nothing");
        assert_eq!(hand.touch(t0 + ms(100)).depth, theme::KEY_HOVER_DEPTH);
        assert_eq!(hand.touch(t0 + ms(100)).veil(), Some(theme::HAND));
        hand.press(t0 + ms(200));
        let sinking = hand.touch(t0 + ms(210)).depth;
        assert!(sinking > 0.5 && sinking < 1.0, "the press's curve is at the bottom almost at once: {sinking}");
        assert_eq!(hand.touch(t0 + ms(300)), Touch { over: true, held: true, depth: 1.0, moving: false });
        assert_eq!(hand.touch(t0 + ms(300)).veil(), Some(theme::PRESSED));
    }

    #[test]
    fn a_tap_holds_the_key_down_for_its_hold_then_rises_to_the_pointer_quickly() {
        let t0 = Instant::now();
        let mut hand = Hand::new(false);
        hand.hover(true, t0);
        hand.press(t0);
        assert!(!hand.release(t0 + ms(30)), "a tap stays down for its hold");
        assert!(hand.touch(t0 + ms(100)).held);
        assert!(!hand.settle(t0 + ms(139)));
        assert!(hand.settle(t0 + ms(140)), "it rises as its hold ends");
        assert!(!hand.settle(t0 + ms(141)), "twin: once");
        // Up from its hold's end, at the release's pace, to the quarter the pointer keeps.
        assert!(hand.touch(t0 + ms(150)).depth > theme::KEY_HOVER_DEPTH);
        assert_eq!(hand.touch(t0 + ms(160)).depth, theme::KEY_HOVER_DEPTH);
        // A press held past its hold rises the moment it is let go.
        hand.press(t0 + ms(400));
        assert!(hand.release(t0 + ms(700)));
        assert!(!hand.touch(t0 + ms(700)).held);
    }

    #[test]
    fn leaving_a_lifted_key_lets_the_next_hover_sink_it_on_the_press_curve() {
        let t0 = Instant::now();
        let mut hand = Hand::new(false);
        hand.hover(true, t0);
        hand.press(t0);
        hand.release(t0 + ms(200));
        assert!(hand.lifted);
        hand.hover(false, t0 + ms(300));
        assert!(!hand.lifted);
        hand.hover(true, t0 + ms(400));
        // On the press's 100 ms, not the release's 20 ms.
        assert!(hand.touch(t0 + ms(420)).depth < theme::KEY_HOVER_DEPTH);
        assert_eq!(hand.touch(t0 + ms(500)).depth, theme::KEY_HOVER_DEPTH);
    }

    #[test]
    fn return_on_a_key_that_clicks_sounds_its_press_as_the_hand_does() {
        let (id, silent) = ("hand-test-struck", "hand-test-held");
        struck(id, true, true);
        assert!(with(|hands| hands.get(id).is_some_and(|h| h.sounds && h.held())), "Return pressed a key that clicks: it clicks");
        // Twin: a key the keyboard holds silent, as Wrapped's, makes no sound.
        hold(silent, true);
        assert!(with(|hands| hands.get(silent).is_some_and(|h| !h.sounds && h.held())));
        with(|hands| {
            hands.remove(id);
            hands.remove(silent);
        });
    }

    #[test]
    fn a_key_out_of_reach_lets_go_at_once() {
        let id = "hand-test-out-of-reach";
        let t0 = motion::now();
        with(|hands| hands.entry(id.to_owned()).or_insert(Hand::new(false)).press(t0));
        assert!(touch(id, true).held);
        assert_eq!(touch(id, false), Touch::default());
        assert_eq!(touch(id, true), Touch::default(), "its hand is gone with it");
        // Twin: a key never touched shows nothing.
        assert_eq!(touch("hand-test-untouched", true), Touch::default());
    }
}
