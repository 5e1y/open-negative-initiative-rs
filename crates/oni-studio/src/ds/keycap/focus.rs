//! The keyboard on the controls: Tab walks them in the order they are laid, inside the top sheet while one stands, the
//! control it brought the keyboard to ringed and telling its tip; Return or Space press it as a click does, Escape gives
//! the keyboard back to the window, whose keys are the photos', and so does any press of the hand but under a sheet. A
//! sheet's accent key holds the keyboard while nothing in the sheet does, so Return presses it.

mod reveal;
#[cfg(test)]
mod tests;

pub use reveal::reveal_in;

use crate::ds::theme::{self, c, px};
use gpui::{
    App, BorderStyle, Bounds, DispatchPhase, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton,
    MouseDownEvent, ParentElement, Pixels, SharedString, Stateful, Styled, Window, canvas, quad, transparent_black,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

thread_local! {
    /// The control holding the keyboard as the last frame ended, which a key's look reads.
    static HELD: RefCell<Option<String>> = const { RefCell::new(None) };
    /// A press came while a control held the keyboard: its tip hushed until the keyboard moves.
    static HUSHED: Cell<bool> = const { Cell::new(false) };
    /// Each control's own handle, by its name, so the window can hand it the keyboard.
    static HANDLES: RefCell<HashMap<SharedString, FocusHandle>> = RefCell::new(HashMap::new());
    /// The walk of the frame being laid, and of the last one laid whole, which Tab reads.
    static LAYING: RefCell<Walk> = RefCell::new(Walk::default());
    static LAID: RefCell<Walk> = RefCell::new(Walk::default());
    /// The control Tab brought the keyboard to, the one ringed: a sheet's key holding it from the start is not.
    static TABBED: RefCell<Option<FocusHandle>> = const { RefCell::new(None) };
    /// What a check reads of the keyboard as the last frame ended.
    static READ: RefCell<serde_json::Value> = const { RefCell::new(serde_json::Value::Null) };
}

/// The controls of a frame in the order they are laid, each with the sheet it lies in, the sheets counted as they are
/// laid; the last laid over the others is the top one.
#[derive(Default)]
struct Walk {
    stops: Vec<Stop>,
    named: HashSet<SharedString>,
    sheets: usize,
    open: Option<usize>,
    /// The accent key of the sheet laid last that has one.
    commit: Option<Stop>,
}

#[derive(Clone)]
struct Stop {
    handle: FocusHandle,
    sheet: Option<usize>,
    /// Whether the control was drawn: one laid under a hidden parent, a page unseen, is laid but never drawn.
    painted: Rc<Cell<bool>>,
}

/// The places of the stops Tab walks, each stop given by its sheet and whether it was drawn: the drawn ones of the top
/// sheet while one stands, else every drawn one.
fn reachable(sheets: usize, stops: &[(Option<usize>, bool)]) -> Vec<usize> {
    let top = sheets.checked_sub(1);
    (0..stops.len()).filter(|&i| stops[i].1 && (top.is_none() || stops[i].0 == top)).collect()
}

/// The stop after `at` among `count`, or before it going `back`, round from the last to the first; the first or the
/// last where none holds the keyboard.
fn step(at: Option<usize>, count: usize, back: bool) -> usize {
    let last = count.saturating_sub(1);
    match (at, back) {
        (None, false) => 0,
        (None, true) => last,
        (Some(i), false) if i >= last => 0,
        (Some(i), false) => i + 1,
        (Some(0), true) => last,
        (Some(i), true) => i - 1,
    }
}

/// Key `id` on Tab's walk, its corner `radius`: ringed while Tab brought it the keyboard, pressed by Return or Space as
/// by a click, its cap sinking and rising with its click where it `sounds`, let go by Escape or a press of the hand.
pub fn tabbed(key: Stateful<Div>, id: &SharedString, radius: Pixels, commit: bool, sounds: bool) -> Stateful<Div> {
    let (down, up) = (id.clone(), id.clone());
    let key = key.on_key_down(move |e: &KeyDownEvent, window, _| {
        if activates(&e.keystroke) && !e.is_held {
            super::struck(&down, true, sounds);
            window.refresh();
        }
    });
    let key = key.on_key_up(move |e: &KeyUpEvent, window, cx| {
        if activates(&e.keystroke) {
            rise(&up, sounds, window, cx);
        }
    });
    walked(key, id).child(ring(id.clone(), radius, commit))
}

/// A control on Tab's walk, a mark or a bar's key, its corner `radius`, as `tabbed` lays a key, its face left still.
pub fn control(element: Stateful<Div>, id: &SharedString, radius: Pixels) -> Stateful<Div> {
    walked(element, id).child(ring(id.clone(), radius, false))
}

/// `control` ringed elsewhere, by `ring` under the same `id`: a switch rings its slot, not its words.
pub fn walked(element: Stateful<Div>, id: &SharedString) -> Stateful<Div> {
    let element = match HANDLES.with(|h| h.borrow().get(id).cloned()) {
        Some(handle) => element.track_focus(&handle),
        None => element,
    };
    // A press hands its control no keyboard, nor a panel holding it its own; it ends a field's editing, as in AppKit.
    let element = element.on_mouse_down(MouseButton::Left, |_, window, cx| {
        window.prevent_default();
        if field_holds(window) {
            give_back(window, cx);
        }
    });
    // A key is pressed as Return or Space goes down, once however long it is held: its release is sent at once, which
    // the toolkit's click waits for, and a held key's repeats are kept from arming a second click.
    let element = element.capture_key_down(|e: &KeyDownEvent, window, _| {
        if activates(&e.keystroke) && e.is_held {
            window.prevent_default();
        }
    });
    element.on_key_down(|e: &KeyDownEvent, window, cx| {
        if activates(&e.keystroke) {
            cx.stop_propagation();
            if !e.is_held {
                let up = KeyUpEvent { keystroke: e.keystroke.clone() };
                window.defer(cx, move |window, cx| {
                    window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
                });
            }
        } else if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() && !sheet_stands() {
            // Under a sheet Escape is the sheet's, whichever of its keys holds the keyboard.
            give_back(window, cx);
            cx.stop_propagation();
        }
    })
}

/// Return or Space alone, which press the control holding the keyboard.
fn activates(k: &gpui::Keystroke) -> bool {
    matches!(k.key.as_str(), "enter" | "space") && !k.modifiers.modified()
}

/// Whether a field holds the keyboard: a stop of the walk that is no control.
fn field_holds(window: &Window) -> bool {
    let walked = LAID.with(|l| l.borrow().stops.iter().any(|s| s.handle.is_focused(window)));
    walked && !HANDLES.with(|h| h.borrow().values().any(|h| h.is_focused(window)))
}

/// The key let go by Return or Space rising, at once past its hold, else as the hold ends.
fn rise(id: &str, sounds: bool, window: &mut Window, cx: &mut App) {
    let Some(wait) = super::struck(id, false, sounds) else { return };
    window.refresh();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, _| window.refresh());
        })
        .detach();
}

/// The window's own handle, whose keys are the photos'.
fn home(window: &Window, cx: &App) -> Option<FocusHandle> {
    let Some(Some(studio)) = window.root::<crate::studio::Studio>() else { return None };
    Some(studio.read(cx).focus.clone())
}

/// The keyboard given back to the window, whose keys are the photos', let go in a window holding none: a field it
/// leaves commits.
pub fn give_back(window: &mut Window, cx: &mut App) {
    match home(window, cx) {
        Some(home) => window.focus(&home, cx),
        None => window.blur(cx),
    }
}

/// Whether a sheet stands over the window.
pub fn sheet_stands() -> bool {
    LAID.with(|l| l.borrow().sheets > 0)
}

/// The ring round control `id` while Tab brought it the keyboard, `FOCUS_REACH` out from its edge and its corner
/// `radius`, its tip told as under the hand; laid, it puts the control on Tab's walk, a sheet's `commit` holding it.
pub fn ring(id: SharedString, radius: Pixels, commit: bool) -> impl IntoElement {
    let prepaint = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        let handle = HANDLES.with(|h| h.borrow_mut().entry(id.clone()).or_insert_with(|| cx.focus_handle()).clone());
        LAYING.with(|l| l.borrow_mut().named.insert(id.clone()));
        let painted = lay(handle.clone(), commit);
        reveal::seen(&handle, bounds, window);
        let held = handle.is_focused(window);
        let ringed = held && TABBED.with(|t| t.borrow().as_ref() == Some(&handle));
        if ringed && !HUSHED.get() {
            crate::ds::tip::holds_keyboard(bounds);
        }
        (held, ringed, painted)
    };
    let paint = move |bounds: Bounds<Pixels>, (held, ringed, painted): (bool, bool, Rc<Cell<bool>>), window: &mut Window, _: &mut App| {
        painted.set(true);
        if held {
            let_go_on_press(window);
        }
        if ringed {
            paint_ring(bounds, radius, window);
        }
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// Any press while a control holds the keyboard, before anything under it hears it: the control's tip hushed and, with
/// no sheet standing, the keyboard back with the window, as no control under the press may swallow it.
fn let_go_on_press(window: &mut Window) {
    window.on_mouse_event(|_: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            HUSHED.set(true);
            if !sheet_stands() {
                give_back(window, cx);
            }
            window.refresh();
        }
    });
}

/// The keyboard's ring `FOCUS_REACH` out from `bounds`, round its corner `radius`.
fn paint_ring(bounds: Bounds<Pixels>, radius: Pixels, window: &mut Window) {
    let (reach, width) = (px(theme::FOCUS_REACH), px(theme::FOCUS_WIDTH));
    window.paint_quad(quad(bounds.dilate(reach), radius + reach, transparent_black(), width, c(theme::ACCENT), BorderStyle::Solid));
}

/// A field on Tab's walk, by its own handle, filling it: rounded by the ring at its corner `radius` while it holds the
/// keyboard, entered by a press or by Tab, as a key is; a field inside another's face, `radius` none, lays no ring.
pub fn field_stop(handle: FocusHandle, radius: Option<Pixels>) -> impl IntoElement {
    let prepaint = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        reveal::seen(&handle, bounds, window);
        (lay(handle.clone(), false), radius.filter(|_| handle.is_focused(window)))
    };
    let paint = |bounds: Bounds<Pixels>, (painted, ring): (Rc<Cell<bool>>, Option<Pixels>), window: &mut Window, _: &mut App| {
        painted.set(true);
        if let Some(radius) = ring {
            paint_ring(bounds, radius, window);
        }
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// `handle` put on the walk of the frame being laid, with what marks it drawn once its paint comes.
fn lay(handle: FocusHandle, commit: bool) -> Rc<Cell<bool>> {
    LAYING.with(|l| {
        let mut l = l.borrow_mut();
        let stop = Stop { handle, sheet: l.open, painted: Rc::default() };
        if commit && stop.sheet.is_some() {
            l.commit = Some(stop.clone());
        }
        let painted = stop.painted.clone();
        l.stops.push(stop);
        painted
    })
}

/// Where a sheet's controls begin, laid as its first child, or end, as its last.
pub fn sheet_edge(opens: bool) -> impl IntoElement {
    let laid = move |_, _: &mut Window, _: &mut App| {
        LAYING.with(|l| {
            let mut l = l.borrow_mut();
            l.open = opens.then_some(l.sheets);
            l.sheets += usize::from(!opens);
        })
    };
    canvas(laid, |_, (), _, _| {}).absolute().size_0()
}

/// Tab's step, back with Shift: the next control of the walk, inside the top sheet while one stands; none to walk to,
/// the keyboard goes back to `home`.
pub fn walk(back: bool, home: &FocusHandle, window: &mut Window, cx: &mut App) {
    let stops = LAID.with(|l| {
        let l = l.borrow();
        let sheets: Vec<_> = l.stops.iter().map(|s| (s.sheet, s.painted.get())).collect();
        reachable(l.sheets, &sheets).into_iter().map(|i| l.stops[i].handle.clone()).collect::<Vec<_>>()
    });
    if stops.is_empty() {
        window.focus(home, cx);
        return;
    }
    let next = &stops[step(stops.iter().position(|h| h.is_focused(window)), stops.len(), back)];
    window.focus(next, cx);
    TABBED.with(|t| *t.borrow_mut() = Some(next.clone()));
    HUSHED.set(false);
    reveal::ask(next.clone());
}

/// Whether control `id` held the keyboard as the last frame ended; a change of holder draws the next frame.
pub fn holds(id: &str) -> bool {
    HELD.with(|h| h.borrow().as_deref() == Some(id))
}

/// Control `id` laid as holding the keyboard, as a frame ends with it so.
#[cfg(test)]
pub(crate) fn held_by(id: Option<&str>) {
    HELD.with(|h| *h.borrow_mut() = id.map(str::to_owned));
}

/// The frame laid whole: the handles of controls no longer laid dropped, the keyboard back on the window where it lay on
/// none or on one of them, and the top sheet's accent key handed it while the window holds it.
pub fn frame_ends(window: &mut Window, cx: &mut App) {
    let walk = LAYING.with(|l| std::mem::take(&mut *l.borrow_mut()));
    let mut gone = Vec::new();
    HANDLES.with(|h| {
        h.borrow_mut().retain(|id, handle| {
            let kept = walk.named.contains(id);
            if !kept {
                gone.push(handle.clone());
            }
            kept
        })
    });
    let Some(home) = home(window, cx) else { return };
    let before = window.focused(cx);
    if before.is_none() || gone.iter().any(|h| h.is_focused(window)) {
        window.focus(&home, cx);
    }
    let top = walk.sheets.checked_sub(1);
    if let Some(commit) = walk.commit.as_ref().filter(|c| c.sheet == top && home.is_focused(window)) {
        window.focus(&commit.handle, cx);
    }
    let held = HANDLES.with(|h| h.borrow().iter().find(|(_, h)| h.is_focused(window)).map(|(id, _)| id.to_string()));
    let ringed = held.is_some() && TABBED.with(|t| t.borrow().as_ref().is_some_and(|h| h.is_focused(window)));
    let field = walk.stops.iter().any(|s| s.handle.is_focused(window)) && held.is_none();
    let in_sheet = walk.stops.iter().any(|s| s.sheet.is_some() && s.sheet == top && s.handle.is_focused(window));
    let read = serde_json::json!({ "held": held, "ringed": ringed, "field": field, "home": home.is_focused(window), "sheets": walk.sheets, "in_sheet": in_sheet });
    READ.with(|r| *r.borrow_mut() = read);
    LAID.with(|l| *l.borrow_mut() = walk);
    reveal::forget();
    let moved = HELD.with(|h| h.replace(held.clone()) != held);
    if moved {
        HUSHED.set(false);
    }
    if moved || window.focused(cx) != before {
        window.on_next_frame(|window, _| window.refresh());
    }
}

/// `stroke` pressed and let go where the keyboard lies, as a keyboard sends it: the release a control's Return or Space
/// waits for, which a stroke pressed alone never sends.
pub fn hit(stroke: &str, cx: &mut gpui::AsyncApp) {
    cx.update(|cx| {
        let Ok(keystroke) = gpui::Keystroke::parse_with_os(stroke, cx.platform_info().os) else { return };
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            let down = KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false };
            window.dispatch_event(gpui::PlatformInput::KeyDown(down), cx);
            window.dispatch_event(gpui::PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
        });
    });
}

/// What a check reads of the keyboard as the last frame ended: the control holding it and whether Tab ringed it, a
/// field holding it, the window holding it, the sheets standing and whether the top one holds it.
pub fn state() -> serde_json::Value {
    READ.with(|r| r.borrow().clone())
}
