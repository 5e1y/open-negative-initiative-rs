//! The canvas's gestures: a drag or a trackpad pans, a wheel, ⌘ and a trackpad or a pinch zoom about the pointer, a double
//! click lands on 100 % and back on fit. The picture shown moves at once, the render at the new view following.

use crate::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PinchEvent, Point, ScrollDelta, ScrollEvent, Window};
use oni_app::viewport::{self, Viewport};

impl Studio {
    /// The canvas in drawable pixels, and the photo shown's size in full-resolution pixels; none before a render lands.
    fn frame(&self, cx: &Context<Self>) -> Option<(viewport::Size, viewport::Size, f64)> {
        let ((w, h), scale) = self.size.get();
        let full = self.canvas.read(cx).shown.as_ref()?.full;
        Some((full, (f64::from(w), f64::from(h)), f64::from(scale)))
    }

    /// A point of the window as drawable pixels of the canvas.
    fn on_canvas(&self, at: Point<Pixels>, backing: f64) -> (f64, f64) {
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

    /// 100 % and back on fit, as a double click lays them.
    pub fn hundred(&mut self, cx: &mut Context<Self>) {
        self.navigate(|v, full, view| v.toggle_hundred(full, view), cx);
    }

    pub fn canvas_down(&mut self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.armed.is_some() {
            return self.press_photo(e.position, cx);
        }
        if e.click_count == 2 {
            return self.hundred(cx);
        }
        self.grab = Some(e.position);
    }

    /// A press while a mode is armed, as a fraction of the frame shown.
    fn press_photo(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((full, view, backing)) = self.frame(cx) else { return };
        let Some(scan) = self.canvas.read(cx).shown.as_ref().map(|l| l.scan) else { return };
        let (x, y, w, h) = self.viewport.placement(full, view).image;
        let (px, py) = self.on_canvas(at, backing);
        self.mode_pressed(((px - x) / w, (py - y) / h), scan, cx);
    }

    pub fn canvas_move(&mut self, e: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.grab.filter(|_| e.dragging()) else { return };
        self.grab = Some(e.position);
        let b = f64::from(window.scale_factor());
        let (dx, dy) = (f64::from(e.position.x - from.x), f64::from(e.position.y - from.y));
        self.navigate(|v, full, view| v.pan(viewport::pan_step(dx, dy, b), full, view), cx);
    }

    pub fn canvas_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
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
