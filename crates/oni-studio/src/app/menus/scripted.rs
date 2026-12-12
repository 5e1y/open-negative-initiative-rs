//! The gestures a scripted run makes through the menus and the pointer, as a hand would: on the main window, the first.

use crate::studio::Studio;
use gpui::{AsyncApp, Keystroke, WeakEntity};

/// A step's shortcut, pressed as a hand would: on the studio's focus, through the bindings and then the window's keys.
pub fn press(keys: &str, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    if let Ok(focus) = studio.update(cx, |s, _| s.focus.clone()) {
        stroke(keys, Some(focus), cx);
    }
}

/// `keys` pressed where `focus` lies, else where the focus already is.
pub fn stroke(keys: &str, focus: Option<gpui::FocusHandle>, cx: &mut AsyncApp) {
    pressed(keys, focus, 1, cx);
}

/// `keys` pressed `n` times in a row where the focus lies.
pub fn strokes(keys: &str, n: usize, cx: &mut AsyncApp) {
    pressed(keys, None, n, cx);
}

/// Whether the window claimed each key a run pressed, so no menu item could take it after.
pub fn claimed() -> Vec<bool> {
    CLAIMED.with_borrow(Clone::clone)
}

thread_local! {
    static CLAIMED: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn pressed(keys: &str, focus: Option<gpui::FocusHandle>, n: usize, cx: &mut AsyncApp) {
    // GPUI's parser holds its source for good; a run's few strokes live as long as the run.
    let keys: &'static str = Box::leak(keys.to_string().into_boxed_str());
    let stroke = Keystroke::parse(keys).ok();
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            if let Some(focus) = focus {
                window.focus(&focus, cx);
            }
            for stroke in stroke.iter().cycle().take(n) {
                let claimed = window.dispatch_keystroke(stroke.clone(), cx);
                CLAIMED.with_borrow_mut(|c| c.push(claimed));
            }
        });
    });
}

/// A press dragged across the canvas as the system sends it, from and to fractions of the canvas: each event is
/// dispatched where the pointer is, so what lies over the canvas takes it first.
pub fn drag(from: (f32, f32), to: (f32, f32), cx: &mut AsyncApp) {
    drag_on("canvas", from, to, cx);
}

/// The press dragged across the element probed as `name`, in fractions of it: a click where `from` is `to`.
pub fn drag_on(name: &str, from: (f32, f32), to: (f32, f32), cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let at = |(x, y): (f32, f32)| gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    pressed_across(at(from), at(to), (1, gpui::Modifiers::default()), cx);
}

/// A click on the element probed as `name`, at fractions of it, the system counting it the `n`-th of a run.
pub fn click_on(name: &str, (x, y): (f32, f32), n: usize, held: gpui::Modifiers, cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let at = gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    pressed_across(at, at, (n, held), cx);
}

/// The pointer moved onto the element probed as `name`, at fractions of its size, and left there.
pub fn hover_on(name: &str, (x, y): (f32, f32), cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let position = gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    let moved = gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: gpui::Modifiers::default() });
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            window.dispatch_event(moved, cx);
        });
    });
}

/// The press dragged from the middle of the element probed as `from` to the middle of `to`.
pub fn drag_between(from: &str, to: &str, cx: &mut AsyncApp) {
    if let (Some(a), Some(b)) = (crate::ds::geom::get(from), crate::ds::geom::get(to)) {
        pressed_across(a.center(), b.center(), (1, gpui::Modifiers::default()), cx);
    }
}

/// A press at `from`, moved through the middle to `to` and released there, each event where the pointer is, the
/// `click_count`-th of a run, `modifiers` held.
fn pressed_across(from: gpui::Point<gpui::Pixels>, to: gpui::Point<gpui::Pixels>, (click_count, modifiers): (usize, gpui::Modifiers), cx: &mut AsyncApp) {
    use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
    let button = MouseButton::Left;
    let moved = |position, pressed| PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: pressed, modifiers });
    let middle = gpui::point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    let events = [
        moved(from, None),
        PlatformInput::MouseDown(MouseDownEvent { button, position: from, modifiers, click_count, first_mouse: false }),
        moved(middle, Some(button)),
        moved(to, Some(button)),
        PlatformInput::MouseUp(MouseUpEvent { button, position: to, modifiers, click_count }),
    ];
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            for e in events {
                window.dispatch_event(e, cx);
            }
        });
    });
}

/// Whether the menu item whose action is `name` stands live as AppKit would ask it, the focus left where it is.
pub fn live(name: &str, cx: &mut AsyncApp) {
    cx.update(|cx| {
        let Ok(action) = cx.build_action(&format!("studio::{name}"), None) else { return };
        let Some(w) = cx.windows().first().copied() else { return };
        let live = w.update(cx, |_, window, cx| window.is_action_available(action.as_ref(), cx)).unwrap_or(false);
        LIVE.with_borrow_mut(|l| l.push((name.to_string(), live)));
    });
}

/// Each `live` step's answer, in turn.
pub fn lived() -> Vec<(String, bool)> {
    LIVE.with_borrow(Clone::clone)
}

thread_local! {
    static LIVE: std::cell::RefCell<Vec<(String, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The menu item whose action is `name` (`ReportProblem`) chosen, as a click on it would.
pub fn choose(name: &str, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    let Ok(focus) = studio.update(cx, |s, _| s.focus.clone()) else { return };
    cx.update(|cx| {
        let Ok(action) = cx.build_action(&format!("studio::{name}"), None) else { return };
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            window.focus(&focus, cx);
            window.dispatch_action(action, cx);
        });
    });
}
