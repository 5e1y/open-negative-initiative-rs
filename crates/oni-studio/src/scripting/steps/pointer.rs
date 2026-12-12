//! The script's hand: a press held across steps, as a hand that keeps the button down while it does something else,
//! then lets go; and the hand kept where it stands while a shot resizes the window.

use crate::studio::Studio;
use gpui::{App, AsyncApp, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Subscription, WeakEntity, Window};

/// A press on the element probed as `name` dragged from `from` to `to`, in fractions of it, and held there.
pub fn held(name: &str, from: (f32, f32), to: (f32, f32), cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let at = |(x, y): (f32, f32)| gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    let (button, modifiers) = (MouseButton::Left, Modifiers::default());
    dispatched(cx, |_| {
        vec![
            PlatformInput::MouseMove(MouseMoveEvent { position: at(from), pressed_button: None, modifiers }),
            PlatformInput::MouseDown(MouseDownEvent { button, position: at(from), modifiers, click_count: 1, first_mouse: false }),
            PlatformInput::MouseMove(MouseMoveEvent { position: at(to), pressed_button: Some(button), modifiers }),
        ]
    });
}

/// The button held let go where the pointer is.
pub fn let_go(cx: &mut AsyncApp) {
    let up = |w: &Window| MouseUpEvent { button: MouseButton::Left, position: w.mouse_position(), modifiers: Modifiers::default(), click_count: 1 };
    dispatched(cx, |w| vec![PlatformInput::MouseUp(up(w))]);
}

/// `events` dispatched on the main window, each where its pointer is.
fn dispatched(cx: &mut AsyncApp, events: impl FnOnce(&Window) -> Vec<PlatformInput>) {
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            for e in events(window) {
                window.dispatch_event(e, cx);
            }
        });
    });
}

/// The hand laid back where it stands now each time a resize lands, which takes the system's pointer for it, while the
/// subscription lives.
pub fn kept(studio: &WeakEntity<Studio>, window: &mut Window, cx: &mut App) -> Option<Subscription> {
    let hand = MouseMoveEvent { position: window.mouse_position(), pressed_button: None, modifiers: Modifiers::default() };
    let laid = move |_: &mut Studio, window: &mut Window, cx: &mut gpui::Context<Studio>| {
        let hand = hand.clone();
        window.defer(cx, move |window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(hand), cx);
        });
    };
    studio.update(cx, |_, cx| cx.observe_window_bounds(window, laid)).ok()
}
