//! A window resized: the picture shown follows its frame at once, by arithmetic alone, and one render
//! at the new size is asked once the hand rests; nothing renders meanwhile. A zoomed picture covers the
//! canvas as a background does, its zoom growing with the frame, so no edge of its texture shows.

use super::*;
use std::cell::Cell;

thread_local! {
    /// The canvas size the picture shown was laid for, and whether a resize is under way.
    static LAID_IN: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static RESIZING: Cell<bool> = const { Cell::new(false) };
    /// The viewport and canvas size when the resize began, which every step scales from.
    static BEGAN: Cell<Option<(Viewport, (f64, f64))>> = const { Cell::new(None) };
    /// The screen's density the plots were last traced at; zero before the first resize.
    static SCALE: Cell<f32> = const { Cell::new(0.0) };
}

/// The picture was laid for a canvas of `view`, so a resize knows where it stood.
pub(super) fn laid_in(view: Option<(f64, f64)>) {
    LAID_IN.with(|l| l.set(view));
}

/// A resize under way: no render is asked until it rests.
pub(in crate::app) fn resizing() -> bool {
    RESIZING.with(Cell::get)
}

type Rect = (f64, f64, f64, f64);

/// A zoomed `start`, laid in `from`, scaled so that what it showed covers `to`; a fitted one stays fitted.
fn covering(start: Viewport, from: (f64, f64), to: (f64, f64)) -> Viewport {
    let Some(scale) = start.scale else { return start };
    let wanted = scale * (to.0 / from.0).max(to.1 / from.1);
    let k = wanted.clamp(viewport::RANGE.0, viewport::RANGE.1) / scale;
    Viewport { scale: Some(scale * k), offset: (start.offset.0 * k, start.offset.1 * k) }
}

/// The texture's rectangle `t`, laid within the whole image at `from`, moved to the same share of `to`.
pub(super) fn followed(t: Rect, from: Rect, to: Rect) -> Rect {
    let k = to.2 / from.2.max(1e-9);
    (to.0 + (t.0 - from.0) * k, to.1 + (t.1 - from.1) * k, t.2 * k, t.3 * k)
}

/// `p`, laid by the view `from` of its image, moved to where the view `to` puts the same part of it.
pub(super) fn moved(p: Placed, from: (Viewport, (f64, f64)), to: (Viewport, (f64, f64))) -> Placed {
    let r = followed((p.x, p.y, p.width, p.height), from.0.placement(p.full, from.1).image, to.0.placement(p.full, to.1).image);
    Placed { x: r.0, y: r.1, width: r.2, height: r.3, ..p }
}

impl Ctl {
    /// The canvas took a new size: the picture shown is laid again where the view now puts it, the
    /// same texture stretched or moved, and the render at the new size waits for the hand to rest.
    pub(in crate::app) fn resized(self: &Rc<Self>) {
        // A screen of another density: the plots' rasters are traced again at it.
        if let Some(scale) = self.window().map(|w| w.window().scale_factor()) {
            let before = SCALE.with(|s| s.replace(scale));
            if before != 0.0 && before != scale {
                crate::editors::Plot::ALL.into_iter().for_each(|plot| self.plot_resized(plot));
            }
        }
        let Some(view) = self.canvas_size() else { return };
        let moved = {
            let mut s = self.state.borrow_mut();
            let before = s.viewport;
            if !RESIZING.with(|r| r.replace(true)) {
                BEGAN.with(|b| b.set(Some((before, LAID_IN.with(Cell::get).unwrap_or(view)))));
            }
            if let Some((start, from)) = BEGAN.with(Cell::get) {
                s.viewport = covering(start, from, view);
            }
            if let Some(full) = s.full_size() {
                s.viewport.clamp(full, view);
            }
            match (s.placed(), LAID_IN.with(Cell::get)) {
                (Some(p), Some(old)) => Some(moved(p, (before, old), (s.viewport, view))),
                _ => None,
            }
        };
        let unplaced = self.state.borrow().placed().is_none();
        match (moved, self.window()) {
            // A contact sheet's overlays follow the view with its texture, not at its next render.
            _ if self.lay_together() => {}
            (Some(p), _) => self.lay(Some(p), (0, 0)),
            // A thumbnail waiting for its render is laid again in the new frame.
            (None, Some(w)) if unplaced => {
                let size = w.global::<Canvas>().get_frame().size();
                if size.width > 0 {
                    self.lay(None, (size.width as usize, size.height as usize));
                }
            }
            _ => {}
        }
        self.publish_framing();
        let me = Rc::downgrade(self);
        self.settle.start(TimerMode::SingleShot, viewport::SETTLE, move || {
            RESIZING.with(|r| r.set(false));
            BEGAN.with(|b| b.set(None));
            if let Some(me) = me.upgrade() {
                me.request_render();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_follows_its_image_to_the_same_share_of_the_new_frame() {
        // Fitted: the whole image grows from 800 to 1000 wide; the texture covering it follows exactly.
        let (from, to) = ((100.0, 50.0, 800.0, 600.0), (150.0, 40.0, 1000.0, 750.0));
        assert_eq!(followed(from, from, to), to);
        // Zoomed: the image keeps its scale and moves by the half of the growth; a region of it with it.
        let (from, to) = ((-500.0, -300.0, 4000.0, 3000.0), (-400.0, -250.0, 4000.0, 3000.0));
        assert_eq!(followed((0.0, 0.0, 900.0, 700.0), from, to), (100.0, 50.0, 900.0, 700.0));
        // Twin: a region left where it was would sit off its image.
        assert_ne!(followed((0.0, 0.0, 900.0, 700.0), from, to), (0.0, 0.0, 900.0, 700.0));
    }

    #[test]
    fn a_render_landing_after_the_hand_moved_is_laid_where_the_view_now_puts_it() {
        let (full, size) = ((6000.0, 4000.0), (2000.0, 1200.0));
        let asked = Viewport { scale: Some(0.6), offset: (150.0, -80.0) };
        let mut now = asked;
        now.zoom_by(1.1, (700.0, 500.0), full, size);
        // The render covers full-resolution pixels 1000 to 3000 across and 800 to 2400 down.
        let (s, img) = (asked.effective_scale(full, size), asked.placement(full, size).image);
        let p = Placed { x: img.0 + 1000.0 * s, y: img.1 + 800.0 * s, width: 2000.0 * s, height: 1600.0 * s, full, geometry: None, whole: false, at_full_resolution: true };
        let landed = moved(p, (asked, size), (now, size));
        let (k, to) = (now.effective_scale(full, size), now.placement(full, size).image);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(landed.x, to.0 + 1000.0 * k) && near(landed.y, to.1 + 800.0 * k), "{landed:?}");
        assert!(near(landed.width, 2000.0 * k) && near(landed.height, 1600.0 * k), "{landed:?}");
        // Twin: laid where the job's view put it, the picture snaps back a zoom step, a tenth of its width.
        assert!((p.width / landed.width - 1.0 / 1.1).abs() < 1e-9 && (p.x - landed.x).abs() > 10.0, "{p:?}");
    }

    #[test]
    fn a_zoomed_picture_covers_the_grown_canvas_and_a_fitted_one_stays_fitted() {
        let (full, from, to) = ((6000.0, 4000.0), (1000.0, 800.0), (1500.0, 900.0));
        let start = Viewport { scale: Some(0.5), offset: (100.0, -40.0) };
        let shown = |v: Viewport| followed((0.0, 0.0, from.0, from.1), start.placement(full, from).image, v.placement(full, to).image);
        let covers = |r: Rect| r.0 <= 0.0 && r.1 <= 0.0 && r.0 + r.2 >= to.0 && r.1 + r.3 >= to.1;
        assert!(covers(shown(covering(start, from, to))), "{:?}", shown(covering(start, from, to)));
        // Twin: the zoom kept as it was leaves the texture's edge inside the canvas.
        assert!(!covers(shown(start)));
        assert!(covering(Viewport::default(), from, to).is_fitted());
    }
}
