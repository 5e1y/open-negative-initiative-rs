//! The canvas's gestures: a drag or a trackpad pans, a wheel, ⌘ and a trackpad or a pinch zoom about the pointer, a double
//! click lands on 100 % and back on fit; a press takes Compare's split, a frame's handle, or serves what is armed.

use crate::ds::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PinchEvent, Point, ScrollDelta, ScrollEvent, Window};
use crate::ds::theme::px;
use crate::editor::tools::Armed;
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

    /// The viewport moved by `by`, the picture shown moved with it and the view rendered.
    fn navigate(&mut self, by: impl FnOnce(&mut Viewport, viewport::Size, viewport::Size), cx: &mut Context<Self>) {
        let Some((full, view, _)) = self.frame(cx) else { return };
        let before = self.editor.viewport.placement(full, view).image;
        by(&mut self.editor.viewport, full, view);
        let after = self.editor.viewport.placement(full, view).image;
        if before == after {
            return;
        }
        self.canvas.update(cx, |c, cx| {
            if let Some(l) = c.shown.as_mut() {
                let k = after.2 / before.2;
                let (x, y, w, h) = l.placed;
                l.placed = (after.0 + (x - before.0) * k, after.1 + (y - before.1) * k, w * k, h * k);
                cx.notify();
            }
        });
        self.offer();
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
        self.editor.hold = if self.grab_split(at, window) {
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
            return;
        }
        match self.editor.hold {
            Some(Hold::Split) => self.move_split(at, window, cx),
            Some(Hold::Frame(held)) => self.drag_frame(held, at, cx),
            Some(Hold::Stroke(_)) => self.trace(at, cx),
            Some(Hold::Pan(from)) => {
                self.editor.hold = Some(Hold::Pan(at));
                let b = f64::from(window.scale_factor());
                let (dx, dy) = (f64::from(at.x - from.x), f64::from(at.y - from.y));
                self.navigate(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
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
            self.navigate(|v, full, view| v.zoom_by(factor, at, full, view), cx);
        } else {
            self.navigate(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
        }
    }

    pub fn canvas_pinch(&mut self, e: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.on_canvas(e.position, f64::from(window.scale_factor()));
        let factor = f64::from(1.0 + e.delta);
        self.navigate(|v, full, view| v.zoom_by(factor, at, full, view), cx);
    }
}
