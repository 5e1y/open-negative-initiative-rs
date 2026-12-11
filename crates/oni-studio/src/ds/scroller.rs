//! AppKit's overlay scroller over a scrolled surface's edge: drawn only while the content overflows, lit while it moves,
//! a moment after, or while the pointer nears the edge, where it widens and takes the pointer.

#[cfg(test)]
mod tests;

use crate::ds::geom;
use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, hex};
use gpui::{
    App, Bounds, Corners, Div, DispatchPhase, Hitbox, HitboxBehavior, Hsla, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, ScrollHandle, SharedString,
    InteractiveElement, ScrollEvent, StatefulInteractiveElement, Styled, Window, canvas, div, point, size,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A surface `key` scrolled by the wheel and the trackpad, never by a drag of its content, `content` in it and its
/// scroller over its edge; its caller sizes it as any block.
pub fn scrolled(key: impl Into<SharedString>, content: impl IntoElement) -> Div {
    scrolled_on(key, div().child(content))
}

/// `scrolled` on a surface its caller lays, its own children the items `handle(key)` scrolls to.
pub fn scrolled_on(key: impl Into<SharedString>, surface: Div) -> Div {
    reaching(key, surface, theme::SCROLL_REACH)
}

/// `scrolled_on` whose edge strip reaches `reach` in, narrower where a column has no room to give it.
pub fn reaching(key: impl Into<SharedString>, surface: Div, reach: f32) -> Div {
    let key = key.into();
    let held = handle(&key);
    let surface = surface.id(key.clone()).flex_1().min_h_0().overflow_y_scroll().overflow_x_hidden().track_scroll(&held);
    let edge = Edge { reach, whole: None };
    div().relative().flex().flex_col().child(surface).child(bar(key.clone(), edge)).child(geom::probe(key.to_string()))
}

/// The scroller over a surface whose content its caller lays at `handle(key)`'s offset, `whole` long, and moves by
/// the wheel itself: laid over that surface, after its content.
pub fn over(key: impl Into<SharedString>, whole: f32) -> impl IntoElement {
    bar(key.into(), Edge { reach: theme::SCROLL_REACH, whole: Some(whole) })
}

/// How far in a scroller's strip reaches, and the content's length where its caller lays it rather than the surface.
#[derive(Clone, Copy)]
struct Edge {
    reach: f32,
    whole: Option<f32>,
}

/// What a check reads of each scroller: whether its content overflows, the knob lit and widened, and the offset.
pub fn state() -> serde_json::Value {
    let now = motion::now();
    BARS.with(|b| {
        let one = |bar: &Bar| serde_json::json!({ "overflows": bar.track.is_some_and(Track::overflows), "lit": bar.lit(now), "wide": bar.wide(), "offset": -f32::from(bar.handle.offset().y) });
        b.borrow().iter().map(|(k, bar)| (k.to_string(), one(bar))).collect::<serde_json::Map<_, _>>().into()
    })
}

/// The scroll surface `key`'s handle, kept across frames: where it stands, and where a hand may send it.
pub fn handle(key: &str) -> ScrollHandle {
    BARS.with(|b| b.borrow_mut().entry(SharedString::from(key.to_owned())).or_insert_with(Bar::new).handle.clone())
}

/// The knob along its track: `page` shown of `whole`, scrolled `offset` down, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Track {
    page: f32,
    whole: f32,
    offset: f32,
}

impl Track {
    fn overflows(self) -> bool {
        self.whole - self.page >= theme::SCROLL_SLACK
    }

    fn room(self) -> f32 {
        self.page - 2.0 * theme::SCROLL_INSET
    }

    /// The knob's length: the page's share of the whole, never shorter than a finger's hold on it.
    fn span(self) -> f32 {
        self.room().min(theme::SCROLL_KNOB_MIN.max(self.room() * self.page / self.whole))
    }

    /// Where the knob's leading end stands, its travel standing for the content's.
    fn along(self) -> f32 {
        let share = if self.overflows() { (self.offset / (self.whole - self.page)).clamp(0.0, 1.0) } else { 0.0 };
        theme::SCROLL_INSET + (self.room() - self.span()) * share
    }

    /// The offset laying the knob's leading end at `at`.
    fn seek(self, at: f32) -> f32 {
        let share = (at - theme::SCROLL_INSET) / (self.room() - self.span()).max(theme::SCROLL_SLACK);
        share.clamp(0.0, 1.0) * (self.whole - self.page)
    }

    /// A page `way` (−1 up, 1 down) toward `pointer`, keeping a little of the one before; none once the knob is under it.
    fn step(self, way: f32, pointer: f32) -> Option<f32> {
        let (along, span) = (self.along(), self.span());
        if (way < 0.0 && pointer >= along) || (way > 0.0 && pointer <= along + span) {
            return None;
        }
        Some((self.offset + way * (self.page - theme::SCROLL_PAGE_KEEP)).clamp(0.0, self.whole - self.page))
    }
}

/// A scroller's own state, kept by its surface's key.
struct Bar {
    handle: ScrollHandle,
    track: Option<Track>,
    /// The last scroll a hand made, the knob lit `SCROLL_LINGER` after it, and whether a wake is set for its end.
    stirred: Option<Instant>,
    waking: bool,
    /// The pointer over the surface within the strip's reach of its edge, and over the strip itself.
    near: bool,
    on_strip: bool,
    /// The pointer along the track, where the knob is held from while dragged, and the way a held press pages.
    pointer: f32,
    grip: Option<f32>,
    paging: f32,
    thick: Tween,
    ink: Tween,
    ground: Tween,
}

impl Bar {
    fn new() -> Bar {
        let (thick, ink, ground) = (Tween::at_rest(theme::SCROLL_KNOB), Tween::at_rest(0.0), Tween::at_rest(0.0));
        Bar { handle: ScrollHandle::new(), track: None, stirred: None, waking: false, near: false, on_strip: false, pointer: 0.0, grip: None, paging: 0.0, thick, ink, ground }
    }

    fn held(&self) -> bool {
        self.grip.is_some() || self.paging != 0.0
    }

    /// Lit while it moves, a moment after, widened under the hand or held, or with the pointer near the edge.
    fn lit(&self, now: Instant) -> bool {
        let moving = self.stirred.is_some_and(|t| now.saturating_duration_since(t) < theme::SCROLL_LINGER);
        self.track.is_some_and(Track::overflows) && (moving || self.wide() || self.near)
    }

    fn wide(&self) -> bool {
        self.track.is_some_and(Track::overflows) && (self.on_strip || self.held())
    }

    /// The content sent to `to`, the knob lit for it.
    fn send(&mut self, to: f32, now: Instant) {
        let x = self.handle.offset().x;
        self.handle.set_offset(point(x, gpui::px(-to.round())));
        self.stirred = Some(now);
    }

    /// One page by a press held on the track; false once the knob stands under the pointer or no press holds it.
    fn page(&mut self, now: Instant) -> bool {
        let to = self.track.filter(|_| self.paging != 0.0).and_then(|t| Track { offset: -f32::from(self.handle.offset().y), ..t }.step(self.paging, self.pointer));
        match to {
            Some(to) => self.send(to, now),
            None => self.paging = 0.0,
        }
        to.is_some()
    }
}

thread_local! {
    static BARS: RefCell<HashMap<SharedString, Bar>> = RefCell::new(HashMap::new());
}

fn with<R>(key: &SharedString, f: impl FnOnce(&mut Bar) -> R) -> Option<R> {
    BARS.with(|b| b.borrow_mut().get_mut(key).map(f))
}

/// The scroller over its surface, `key`'s, the strip at its edge taking the pointer.
fn bar(key: SharedString, edge: Edge) -> impl IntoElement {
    let prepaint = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        let reach = theme::px(edge.reach);
        let strip = Bounds::new(point(bounds.right() - reach, bounds.top()), size(reach, bounds.size.height));
        (window.insert_hitbox(bounds, HitboxBehavior::Normal), window.insert_hitbox(strip, HitboxBehavior::Normal))
    };
    canvas(prepaint, move |bounds, (area, strip), window, cx| paint(&key, edge, bounds, &area, &strip, window, cx)).absolute().inset_0()
}

/// The pointer near the edge, and over the strip, as the bar's hitboxes read it now.
fn pointed(bounds: Bounds<Pixels>, reach: f32, area: &Hitbox, strip: &Hitbox, window: &Window) -> (bool, bool) {
    let near = area.is_hovered(window) && window.mouse_position().x >= bounds.right() - theme::px(reach);
    (near, strip.is_hovered(window))
}

fn paint(key: &SharedString, edge: Edge, bounds: Bounds<Pixels>, area: &Hitbox, strip: &Hitbox, window: &mut Window, cx: &mut App) {
    let now = motion::now();
    let (near, on_strip) = pointed(bounds, edge.reach, area, strip, window);
    let Some((track, thick, ink, ground, moving)) = with(key, |bar| {
        let page = f32::from(bounds.size.height);
        let whole = edge.whole.unwrap_or(page + f32::from(bar.handle.max_offset().y));
        let track = Track { page, whole, offset: -f32::from(bar.handle.offset().y) };
        (bar.track, bar.near, bar.on_strip) = (Some(track), near, on_strip);
        let thick = if bar.wide() { theme::SCROLL_KNOB_WIDE } else { theme::SCROLL_KNOB };
        bar.thick.aim(thick.min(edge.reach - theme::SCROLL_INSET), theme::SCROLL_FADE, motion::LINEAR, now);
        bar.ink.aim(if bar.lit(now) { 1.0 } else { 0.0 }, theme::SCROLL_FADE, motion::LINEAR, now);
        bar.ground.aim(if bar.wide() { 1.0 } else { 0.0 }, theme::SCROLL_FADE, motion::LINEAR, now);
        let moving = [bar.thick, bar.ink, bar.ground].iter().any(|t| t.moving(now));
        (track, bar.thick.at(now), bar.ink.at(now), bar.ground.at(now), moving)
    }) else {
        return;
    };
    if !track.overflows() {
        return;
    }
    if ground > 0.0 {
        let reach = theme::px(edge.reach);
        let strip = Bounds::new(point(bounds.right() - reach, bounds.top()), size(reach, bounds.size.height));
        window.paint_quad(gpui::fill(strip, faded(c(theme::HAND), ground)));
    }
    if ink > 0.0 {
        let thick = thick.round();
        let at = point(bounds.right() - theme::px(theme::SCROLL_INSET + thick), bounds.top() + theme::px(track.along().round()));
        let knob = Bounds::new(at, size(theme::px(thick), theme::px(track.span().round())));
        let (dark, light) = theme::SCROLL_INK;
        let colour = faded(hex(if crate::app::appearance::light() { light } else { dark }).into(), ink);
        window.paint_quad(gpui::fill(knob, colour).corner_radii(Corners::all(gpui::px(thick / 2.0))));
    }
    if moving {
        window.request_animation_frame();
    }
    wake(key, window, cx);
    listen(key.clone(), edge.reach, bounds, area.clone(), strip.clone(), window);
}

fn faded(colour: Hsla, share: f32) -> Hsla {
    Hsla { a: colour.a * share, ..colour }
}

/// A wake at the end of the knob's linger, so it fades though nothing else draws the window.
fn wake(key: &SharedString, window: &mut Window, cx: &mut App) {
    let now = motion::now();
    let Some(Some(left)) = with(key, |bar| {
        let left = bar.stirred.map(|t| theme::SCROLL_LINGER.saturating_sub(now.saturating_duration_since(t)))?;
        (!bar.waking && !left.is_zero()).then(|| {
            bar.waking = true;
            left
        })
    }) else {
        return;
    };
    let key = key.clone();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(left).await;
            with(&key, |bar| bar.waking = false);
            let _ = cx.update(|window, _| window.refresh());
        })
        .detach();
}

/// AppKit's presses on the strip: on the knob it grabs it, on the track it pages toward the pointer and repeats while
/// held; with Option it jumps there and grabs the knob by its middle. A scroll by the wheel or the trackpad lights it.
fn listen(key: SharedString, reach: f32, bounds: Bounds<Pixels>, area: Hitbox, strip: Hitbox, window: &mut Window) {
    let along = move |y: Pixels| f32::from(y - bounds.top());
    let k = key.clone();
    let hovered = area.clone();
    window.on_mouse_event(move |_e: &ScrollEvent, phase, window, _cx| {
        if phase == DispatchPhase::Bubble && hovered.is_hovered(window) {
            with(&k, |bar| bar.stirred = Some(motion::now()));
        }
    });
    let (k, s) = (key.clone(), strip.clone());
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !s.is_hovered(window) {
            return;
        }
        let paging = with(&k, |bar| press(bar, along(e.position.y), e.modifiers, motion::now())).unwrap_or(false);
        if paging {
            repeat(k.clone(), window, cx);
        }
        cx.stop_propagation();
        window.refresh();
    });
    let k = key.clone();
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let (near, on_strip) = pointed(bounds, reach, &area, &strip, window);
        let changed = with(&k, |bar| {
            bar.pointer = along(e.position.y);
            let dragged = match (bar.grip, bar.track) {
                (Some(grip), Some(track)) => {
                    bar.send(track.seek(bar.pointer - grip), motion::now());
                    true
                }
                _ => false,
            };
            dragged || (near, on_strip) != (bar.near, bar.on_strip)
        });
        if changed == Some(true) {
            window.refresh();
        }
    });
    window.on_mouse_event(move |e: &MouseUpEvent, _phase, window, _cx| {
        let released = with(&key, |bar| {
            let held = e.button == MouseButton::Left && bar.held();
            (bar.grip, bar.paging) = if held { (None, 0.0) } else { (bar.grip, bar.paging) };
            held
        });
        if released == Some(true) {
            window.refresh();
        }
    });
}

/// A press on the strip at `pointer`, true where it pages and repeats while held.
fn press(bar: &mut Bar, pointer: f32, modifiers: Modifiers, now: Instant) -> bool {
    let Some(track) = bar.track.filter(|t| t.overflows()) else { return false };
    bar.pointer = pointer;
    let (along, span) = (track.along(), track.span());
    if modifiers.alt {
        bar.grip = Some(span / 2.0);
        bar.send(track.seek(pointer - span / 2.0), now);
    } else if (along..=along + span).contains(&pointer) {
        bar.grip = Some(pointer - along);
        bar.stirred = Some(now);
    } else {
        bar.paging = if pointer < along { -1.0 } else { 1.0 };
        return bar.page(now);
    }
    false
}

/// A press held on the track pages again after a wait, then at each repeat, until the knob is under the pointer.
fn repeat(key: SharedString, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut wait: Duration = theme::SCROLL_REPEAT_DELAY;
            loop {
                cx.background_executor().timer(wait).await;
                wait = theme::SCROLL_REPEAT;
                if with(&key, |bar| bar.page(motion::now())) != Some(true) {
                    break;
                }
                let _ = cx.update(|window, _| window.refresh());
            }
        })
        .detach();
}
