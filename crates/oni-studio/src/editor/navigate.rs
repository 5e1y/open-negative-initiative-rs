//! The canvas's gestures: a drag or a trackpad pans, a wheel, ⌘ and a trackpad or a pinch zoom about the pointer, a double
//! click lands on 100 % and back on fit. The picture shown moves at once, the render at the new view following.

use crate::ds::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PinchEvent, Point, ScrollDelta, ScrollEvent, Window};
use crate::ds::theme::px;
use oni_params::Hand;
use oni_engine::viewport::{self, Viewport};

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
        let before = self.viewport.placement(full, view).image;
        by(&mut self.viewport, full, view);
        let after = self.viewport.placement(full, view).image;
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
        Some(viewport::zoom_label(self.viewport.effective_scale(full, view)))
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
        if self.grab_split(e.position, window) || self.grab_frame(e.position, cx) {
            return;
        }
        if let Some(m) = self.armed_mode().filter(|m| m.hand() != Hand::Frame) {
            self.painting = m.hand() == Hand::Stroke;
            self.stroke.clear();
            self.trace(e.position, cx);
            if !self.painting {
                self.lay_stroke(cx);
            }
            return;
        }
        if e.click_count == 2 {
            return self.hundred(cx);
        }
        self.grab = Some(e.position);
    }

    /// A point of the window as a fraction of the frame shown.
    fn framed(&self, at: Point<Pixels>, cx: &Context<Self>) -> Option<(f64, f64)> {
        let (full, view, backing) = self.frame(cx)?;
        let (x, y, w, h) = self.viewport.placement(full, view).image;
        let (px, py) = self.on_canvas(at, backing);
        Some(((px - x) / w, (py - y) / h))
    }

    /// The point under the hand joins the gesture, two points from the last at least.
    fn trace(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(f) = self.framed(at, cx) else { return };
        let near = |p: &Point<Pixels>| (p.x - at.x).abs() < px(2.0) && (p.y - at.y).abs() < px(2.0);
        if self.stroke.last().is_some_and(|(p, _)| near(p)) {
            return;
        }
        self.stroke.push((at, f));
        cx.notify();
    }

    /// The gesture handed to the armed mode as the hand lifts, or at once for a press.
    fn lay_stroke(&mut self, cx: &mut Context<Self>) {
        self.painting = false;
        let framed: Vec<(f64, f64)> = self.stroke.drain(..).map(|(_, f)| f).collect();
        if let Some(scan) = self.canvas.read(cx).shown.as_ref().map(|l| l.scan) {
            self.gestured(&framed, scan, cx);
        }
        cx.notify();
    }

    /// The brush's radius on the window, when the armed mode draws one.
    pub fn brush_shown(&self, cx: &Context<Self>) -> Option<Pixels> {
        let scan = self.canvas.read(cx).shown.as_ref()?.scan;
        let radius = self.armed_mode()?.brush(self.prefs, scan)?;
        let (full, view, backing) = self.frame(cx)?;
        let w = self.viewport.placement(full, view).image.2;
        Some(px((radius * w / full.0 / backing).round() as f32))
    }

    pub fn canvas_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.splitting {
            if e.dragging() {
                self.move_split(e.position, window, cx);
            }
            return;
        }
        if self.held.is_some() {
            if e.dragging() {
                self.drag_frame(e.position, cx);
            }
            return;
        }
        if let Some(m) = self.armed_mode() {
            self.pointer = Some(e.position);
            cx.notify();
            if m.hand() == Hand::Stroke {
                if self.painting && e.dragging() {
                    self.trace(e.position, cx);
                }
                return;
            }
        }
        let Some(from) = self.grab.filter(|_| e.dragging()) else { return };
        self.grab = Some(e.position);
        let b = f64::from(window.scale_factor());
        let (dx, dy) = (f64::from(e.position.x - from.x), f64::from(e.position.y - from.y));
        self.navigate(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
    }

    pub fn canvas_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.splitting = false;
        self.release_frame(cx);
        if self.painting {
            self.lay_stroke(cx);
        }
        self.grab = None;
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
