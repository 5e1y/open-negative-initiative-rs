//! The view showing the latest render landed where the view now lays it: a pan, a zoom or a resize moves the texture
//! shown at once, by arithmetic alone, and the render asked refines it as it lands.

use super::{Buffer, Landed};
use crate::ds::theme;
use crate::editor::stand_in::Standing;
use gpui::{Bounds, ContentMask, Context, IntoElement, Pixels, Render, Window, canvas, div, fill, point, prelude::*, size};
use oni_engine::viewport::{self, Rect, Viewport};
use std::cell::Cell;
use std::rc::Rc;

/// Called on the interface thread when the canvas's size changes; the view the picture is then laid by.
pub type Resized = Rc<dyn Fn((u32, u32), &mut gpui::App) -> Option<Viewport>>;

/// A picture to paint: its buffer, where it lies under the view it was laid by, that view and its image's size.
#[derive(Clone)]
pub(crate) struct Shown {
    pub(crate) buffer: Buffer,
    pub(crate) placed: Rect,
    pub(crate) view: (Viewport, (f64, f64)),
    pub(crate) full: (f64, f64),
    /// A contact sheet's whole box under the same view, which its black covers.
    pub(crate) ground: Option<Rect>,
}

impl Shown {
    pub(crate) fn of(l: &Landed) -> Shown {
        Shown { buffer: l.buffer.clone(), placed: l.placed, view: l.view, full: l.full, ground: l.contact.as_ref().map(|_| super::marks::sheet_box(l)) }
    }

    /// Where it lies on a canvas of `size` drawable pixels under `viewport`, its own view's when none is given.
    fn laid(&self, viewport: Option<Viewport>, size: (f64, f64)) -> Rect {
        self.moved(self.placed, viewport, size)
    }

    /// A rectangle laid under its view, where `viewport` on a canvas of `size` now puts it.
    fn moved(&self, r: Rect, viewport: Option<Viewport>, size: (f64, f64)) -> Rect {
        viewport::moved(r, self.full, self.view, (viewport.unwrap_or(self.view.0), size))
    }
}

/// The view showing the open photo's latest render landed, at its place on the canvas.
pub struct CanvasView {
    /// The open photo's latest render, none from its opening until its first lands.
    pub shown: Option<Landed>,
    /// The canvas in drawable pixels as last laid out, and the scale it was laid at.
    pub size: Rc<Cell<((u32, u32), f32)>>,
    pub resized: Resized,
    /// When each render landed, which the benches read.
    pub landings: Vec<std::time::Instant>,
    /// Compare's split, a fraction of the canvas's width, none while Compare is off.
    pub split: Option<f32>,
    pub standing: Standing,
    /// The photo left as the editor walks to the next, stepping aside and fading.
    pub walk: Option<super::walk::Walk>,
    /// The view the open photo is laid by as the hand last moved it, which lays what stands for it too.
    pub viewport: Viewport,
    /// The full size of the photo rendered last, which a picture standing for the next is sized on.
    pub last_full: Option<viewport::Size>,
}

impl CanvasView {
    pub fn new(size: Rc<Cell<((u32, u32), f32)>>, resized: Resized) -> CanvasView {
        let standing = Standing::default();
        CanvasView { shown: None, size, resized, landings: Vec::new(), split: None, standing, walk: None, viewport: Viewport::default(), last_full: None }
    }

    /// A render landed, laid where the view `now` puts it: the hand may have moved the view since it was asked.
    pub fn landed(&mut self, mut l: Landed, now: Viewport, cx: &mut Context<Self>) -> Option<oni_measure::histogram::Histogram> {
        let counted = l.histogram.take();
        crate::scripting::records::rec("landed", l.seq);
        self.standing.landed();
        let ((w, h), _) = self.size.get();
        let view = (now, (f64::from(w), f64::from(h)));
        l.placed = viewport::moved(l.placed, l.full, l.view, view);
        l.view = view;
        (self.viewport, self.last_full) = (now, Some(l.full));
        self.shown = Some(l);
        self.landings.push(std::time::Instant::now());
        cx.notify();
        counted
    }

    /// The picture shown moved to where the view `now` on a canvas of `size` puts it, its texture as it is.
    pub fn follow(&mut self, now: Viewport, size: (u32, u32)) {
        let view = (now, (f64::from(size.0), f64::from(size.1)));
        self.viewport = now;
        if let Some(l) = self.shown.as_mut() {
            l.placed = viewport::moved(l.placed, l.full, l.view, view);
            l.view = view;
        }
    }

    /// The open photo let go of, its picture, its walk and what stands for it, a preview landing late laid no more; the
    /// next opening flies its preview from its tile where the gallery draws one.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        (self.shown, self.walk) = (None, None);
        let s = &mut self.standing;
        s.open.clear();
        (s.stand, s.flight, s.armed) = (None, None, None);
        cx.notify();
    }
}

impl Render for CanvasView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let walk = self.walk.as_ref().and_then(|w| w.going(window));
        if walk.is_none() {
            self.walk = None;
        }
        let left = self.walk.as_ref().map(|w| w.left.clone()).zip(walk);
        // A photo flying onto the canvas covers the canvas's own picture.
        let flying = self.standing.flying().is_some();
        let shown = self.shown.as_ref().filter(|_| !flying).map(|l| (Shown::of(l), l.before.clone()));
        let over = self.standing.element(self.size.get(), self.last_full, self.viewport, walk, window);
        let marks = self.shown.as_ref().filter(|_| shown.is_some()).map(|l| super::marks::marks(l, window)).unwrap_or_default();
        let seq = self.shown.as_ref().map(|l| l.seq);
        let split = self.split;
        let laid = self.size.clone();
        let resized = self.resized.clone();
        // A view past fit renders its filters' margin beyond the canvas: clipped here, it never lies over the bar or panel.
        div().size_full().overflow_hidden().bg(theme::c(theme::CANVAS)).child(
            canvas(
                move |bounds: Bounds<Pixels>, window, cx| {
                    let s = window.scale_factor();
                    let px_size = ((f32::from(bounds.size.width) * s).round() as u32, (f32::from(bounds.size.height) * s).round() as u32);
                    if laid.get().0 == px_size {
                        return None;
                    }
                    laid.set((px_size, s));
                    resized(px_size, cx)
                },
                move |bounds, viewport, window, _cx| {
                    let s = f64::from(window.scale_factor());
                    let canvas_px = (f64::from(bounds.size.width) * s, f64::from(bounds.size.height) * s);
                    // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
                    let on_screen = |(x, y, w, h): Rect, shift: f64| {
                        let at = point(bounds.origin.x + gpui::px(((x + shift) / s) as f32), bounds.origin.y + gpui::px((y / s) as f32));
                        Bounds { origin: at, size: size(gpui::px((w / s) as f32), gpui::px((h / s) as f32)) }
                    };
                    if let Some((left, (way, gone))) = &left {
                        super::walk::paint_left(window, on_screen(left.laid(None, canvas_px), -way * super::walk::step(s) * gone), left, *gone);
                    }
                    let Some((after, before)) = shown else { return };
                    crate::scripting::records::rec("frame", seq.unwrap_or_default());
                    if let Some(ground) = after.ground {
                        window.paint_quad(fill(on_screen(after.moved(ground, viewport, canvas_px), 0.0), theme::raw(theme::SHEET_INKS[0])));
                    }
                    // The photo walked to comes in from the walk's far side, out of the canvas's ground.
                    let Some((way, gone)) = left.as_ref().map(|(_, w)| *w) else {
                        let laid = on_screen(after.laid(viewport, canvas_px), 0.0);
                        let Some((before, split)) = before.zip(split) else { return after.buffer.paint(window, laid) };
                        return compared(window, bounds, laid, (&before, &after.buffer), split);
                    };
                    let laid = on_screen(after.laid(viewport, canvas_px), way * super::walk::step(s) * (1.0 - gone));
                    after.buffer.paint(window, laid);
                    window.paint_quad(fill(laid, theme::c(theme::CANVAS).opacity((1.0 - gone) as f32)));
                },
            )
            .size_full(),
        )
        .children(marks)
        .children(over)
    }
}

/// Compare's before left of the split, the photo as it stands right of it, both laid at `laid`; the split's guide lies over them.
fn compared(window: &mut Window, bounds: Bounds<Pixels>, laid: Bounds<Pixels>, (before, after): (&Buffer, &Buffer), split: f32) {
    let cut = bounds.origin.x + bounds.size.width * split;
    let left = Bounds::from_corners(bounds.origin, point(cut, bounds.bottom()));
    let right = Bounds::from_corners(point(cut, bounds.origin.y), bounds.bottom_right());
    window.with_content_mask(Some(ContentMask { bounds: left }), |w| before.paint(w, laid));
    window.with_content_mask(Some(ContentMask { bounds: right }), |w| after.paint(w, laid));
}
