//! The canvas's gestures: a drag or a trackpad pans, a wheel, ⌘ and a trackpad or a pinch zoom about the pointer, a double
//! click lands on 100 % and back on fit; a press takes Compare's split, a frame's handle, or serves what is armed.

use crate::ds::geom;
use crate::studio::Studio;
use gpui::{
    AnyElement, CursorStyle, DispatchPhase, IntoElement, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, Styled, Window, div,
};
use gpui::prelude::*;
use crate::ds::theme::px;
use crate::editor::tools::Armed;
use oni_params::Tab;
use crate::editor::tools::crop::frame::Held;
use oni_engine::viewport::{self, Viewport};

/// What the hand holds on the canvas, from its press to its release.
pub enum Hold {
    /// The photo panned, from where the hand was last.
    Pan(Point<Pixels>),
    /// Compare's split.
    Split,
    /// A frame's handle.
    Frame(Held),
    /// A stroke of the brush: each point on the window and in fractions of the frame shown.
    Stroke(Vec<(Point<Pixels>, (f64, f64))>),
}

impl Studio {
    /// The canvas in drawable pixels, and the photo shown's size in full-resolution pixels; none before a render lands.
    pub(crate) fn frame(&self, cx: &Context<Self>) -> Option<(viewport::Size, viewport::Size, f64)> {
        let ((w, h), scale) = self.size.get();
        let full = self.canvas.read(cx).shown.as_ref()?.full;
        Some((full, (f64::from(w), f64::from(h)), f64::from(scale)))
    }

    /// A point of the window as drawable pixels of the canvas.
    pub(crate) fn on_canvas(&self, at: Point<Pixels>, backing: f64) -> (f64, f64) {
        let origin = geom::get("canvas").map_or(Point::default(), |b| b.origin);
        (f64::from(at.x - origin.x) * backing, f64::from(at.y - origin.y) * backing)
    }

    /// The viewport moved by `by`, the picture shown moved with it at once by arithmetic alone, the view rendered.
    pub(crate) fn navigate(&mut self, by: impl FnOnce(&mut Viewport, viewport::Size, viewport::Size), cx: &mut Context<Self>) {
        let Some((full, view, _)) = self.frame(cx) else { return };
        let before = self.editor.viewport;
        by(&mut self.editor.viewport, full, view);
        if self.editor.viewport == before {
            return;
        }
        let (now, size) = (self.editor.viewport, self.size.get().0);
        self.canvas.update(cx, |c, cx| {
            c.follow(now, size);
            cx.notify();
        });
        self.offer();
        cx.notify();
    }

    /// A render landed, laid where the view now puts it; the picture's count when it carries one.
    pub fn canvas_landed(&mut self, l: crate::editor::canvas::Landed, cx: &mut Context<Self>) -> Option<oni_measure::histogram::Histogram> {
        let now = self.editor.viewport;
        self.canvas.update(cx, |c, cx| c.landed(l, now, cx))
    }

    /// ⌘+ and ⌘−: the editor's next rung of the zoom, the gallery's next number of columns.
    pub fn zoom_step(&mut self, by: i32, cx: &mut Context<Self>) {
        if !self.editing {
            return self.zoom_gallery(by, cx);
        }
        self.navigate(|v, full, view| _ = v.rung(by, full, view).map(|r| v.step(r, full, view)), cx);
    }

    /// The zoom the canvas shows, as its readout says it; none before a render lands.
    pub fn zoom_shown(&self, cx: &Context<Self>) -> Option<String> {
        let (full, view, _) = self.frame(cx)?;
        Some(oni_params::readout::number(self.editor.viewport.effective_scale(full, view) * 100.0, 0, false, oni_params::Unit::Percent))
    }

    /// Whether the view shows the preview enlarged past its pixels, and whether − and + have a rung to go to.
    pub fn zoom_reach(&self, cx: &Context<Self>) -> (bool, bool, bool) {
        let Some((full, view, _)) = self.frame(cx) else { return (false, false, false) };
        let v = self.editor.viewport;
        let (share, whole) = self.canvas.read(cx).shown.as_ref().map_or((1.0, true), |l| l.enlarges);
        (viewport::enlarged(v.effective_scale(full, view), share, whole), v.rung(-1, full, view).is_some(), v.rung(1, full, view).is_some())
    }

    pub fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            self.navigate(|v, _, _| v.fit(), cx);
        }
    }

    /// 100 % and back on fit, as a double click lays them.
    pub fn hundred(&mut self, cx: &mut Context<Self>) {
        self.navigate(|v, full, view| v.toggle_hundred(full, view), cx);
    }

    pub fn canvas_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = e.position;
        self.editor.gesture.keys = matches!(self.armed(), Some(Armed::Crop | Armed::Window));
        // Space held, or ⌘, pans in De-dust past the brush and whatever else is armed.
        self.editor.hold = if self.space_pans() || (self.editor.tab == Tab::Dedust && e.modifiers.platform) {
            Some(Hold::Pan(at))
        } else if self.grab_split(at, window) {
            // The split jumps to the press, as a slider's knob does.
            self.move_split(at, window, cx);
            Some(Hold::Split)
        } else if let Some(held) = self.grab_frame(at, cx) {
            Some(Hold::Frame(held))
        } else {
            match self.armed() {
                Some(Armed::Brush) => Some(Hold::Stroke(self.framed(at, cx).map(|f| (at, f)).into_iter().collect())),
                Some(Armed::FilmBase) => return self.lay_gesture(vec![at], cx),
                _ if e.click_count == 2 => return self.hundred(cx),
                _ => Some(Hold::Pan(at)),
            }
        };
        cx.notify();
    }

    /// A point of the window as a fraction of the frame shown.
    fn framed(&self, at: Point<Pixels>, cx: &Context<Self>) -> Option<(f64, f64)> {
        let (full, view, backing) = self.frame(cx)?;
        let (x, y, w, h) = self.editor.viewport.placement(full, view).image;
        let (px, py) = self.on_canvas(at, backing);
        Some(((px - x) / w, (py - y) / h))
    }

    /// The point under the hand joins the stroke, two points from the last at least.
    fn trace(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(f) = self.framed(at, cx) else { return };
        let Some(Hold::Stroke(points)) = self.editor.hold.as_mut() else { return };
        let near = |p: &Point<Pixels>| (p.x - at.x).abs() < px(2.0) && (p.y - at.y).abs() < px(2.0);
        if !points.last().is_some_and(|(p, _)| near(p)) {
            points.push((at, f));
            cx.notify();
        }
    }

    /// The points of a gesture on the window handed to what is armed.
    fn lay_gesture(&mut self, points: Vec<Point<Pixels>>, cx: &mut Context<Self>) {
        let framed: Vec<(f64, f64)> = points.into_iter().filter_map(|at| self.framed(at, cx)).collect();
        if let Some(scan) = self.scan(cx) {
            self.gestured(&framed, scan, cx);
        }
        cx.notify();
    }

    /// The scan's size in pixels, once a render landed.
    pub fn scan(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        self.canvas.read(cx).shown.as_ref().map(|l| l.scan)
    }

    /// The disc's radius on the window, while what is armed draws one.
    pub fn brush_shown(&self, cx: &Context<Self>) -> Option<Pixels> {
        let scan = self.scan(cx)?;
        let radius = match self.armed()?.disc()? {
            crate::editor::disc::Disc::Brush => self.prefs.brush,
            crate::editor::disc::Disc::Picker => crate::editor::film_base::on_scan(self.prefs.base_radius, scan),
        };
        let (full, view, backing) = self.frame(cx)?;
        let w = self.editor.viewport.placement(full, view).image.2;
        Some(px((radius * w / full.0 / backing).round() as f32))
    }

    pub fn canvas_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = e.position;
        // The disc follows the pointer.
        if self.armed().and_then(Armed::disc).is_some() {
            self.editor.pointer = Some(at);
            cx.notify();
        }
        if !e.dragging() {
            return self.hover_frame(at, cx);
        }
        match self.editor.hold {
            Some(Hold::Split) => self.move_split(at, window, cx),
            Some(Hold::Frame(held)) => self.drag_frame(held, at, cx),
            Some(Hold::Stroke(_)) => self.trace(at, cx),
            Some(Hold::Pan(from)) => {
                self.editor.hold = Some(Hold::Pan(at));
                let b = f64::from(window.scale_factor());
                let (dx, dy) = (f64::from(at.x - from.x), f64::from(at.y - from.y));
                self.by_hand(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
            }
            None => {}
        }
    }

    pub fn canvas_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        match self.editor.hold.take() {
            Some(Hold::Frame(_)) => self.release_frame(cx),
            Some(Hold::Stroke(points)) => self.lay_gesture(points.into_iter().map(|(at, _)| at).collect(), cx),
            _ => {}
        }
    }

    pub fn canvas_scroll(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let b = f64::from(window.scale_factor());
        let at = self.on_canvas(e.position, b);
        let (dx, dy, precise) = match e.delta {
            ScrollDelta::Pixels(p) => (f64::from(p.x), f64::from(p.y), true),
            ScrollDelta::Lines(l) => (f64::from(l.x), f64::from(l.y), false),
        };
        if viewport::zooms(precise, e.modifiers.platform) {
            let factor = viewport::zoom_factor(dy, precise);
            self.by_hand(|v, full, view| v.zoom_by(factor, at, full, view), cx);
        } else {
            self.by_hand(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
        }
    }

    pub fn canvas_pinch(&mut self, e: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.on_canvas(e.position, f64::from(window.scale_factor()));
        let factor = f64::from(1.0 + e.delta);
        self.by_hand(|v, full, view| v.zoom_by(factor, at, full, view), cx);
    }

    /// Space held or let go in De-dust, where a press then pans.
    pub(crate) fn hold_space(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.editor.gesture.space != held {
            self.editor.gesture.space = held;
            cx.notify();
        }
    }

    pub fn key_up(&mut self, e: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.keystroke.key == "space" {
            self.hold_space(false, cx);
        }
        self.wrapped_key_up(&e.keystroke.key, cx);
    }

    fn space_pans(&self) -> bool {
        self.editor.gesture.space && self.editor.tab == Tab::Dedust
    }

    /// Over the canvas while the hand holds it: its moves and its release past the canvas still reach it, as the
    /// canvas's own handlers take them inside; while Space pans, the hand shows open, closed once pressed.
    pub fn held(&self, cx: &Context<Self>) -> impl Iterator<Item = AnyElement> {
        let pressed = matches!(self.editor.hold, Some(Hold::Pan(_)));
        let hand = self.space_pans().then(|| {
            let style = if pressed { CursorStyle::ClosedHand } else { CursorStyle::OpenHand };
            div().absolute().inset_0().cursor(style).into_any_element()
        });
        let capture = self.editor.hold.is_some().then(|| {
            let (moved, released) = (cx.entity().downgrade(), cx.entity().downgrade());
            let listen = move |inside: gpui::Bounds<Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && !inside.contains(&e.position) {
                        let _ = moved.update(cx, |s, cx| s.canvas_move(e, window, cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && !inside.contains(&e.position) {
                        let _ = released.update(cx, |s, cx| s.canvas_up(e, window, cx));
                    }
                });
            };
            gpui::canvas(|_, _, _| {}, listen).absolute().inset_0().into_any_element()
        });
        hand.into_iter().chain(capture).chain(self.split_guide(cx))
    }
}
