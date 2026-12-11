//! A picture already rendered follows its view by arithmetic alone: a pan, a zoom or a resize moves the texture shown at
//! once, the render asked for the new view refining it once it lands.

use super::{RANGE, Size, Viewport};

/// A rectangle in drawable pixels: x, y, width, height.
pub type Rect = (f64, f64, f64, f64);

/// How long the hand rests before the view is rendered sharp again, and a resize renders at its new size.
pub const SETTLE: std::time::Duration = std::time::Duration::from_millis(150);

/// The texture's rectangle `t`, laid within the whole image at `from`, moved to the same share of `to`.
pub fn followed(t: Rect, from: Rect, to: Rect) -> Rect {
    let k = to.2 / from.2.max(1e-9);
    (to.0 + (t.0 - from.0) * k, to.1 + (t.1 - from.1) * k, t.2 * k, t.3 * k)
}

/// `t`, laid by the view `from` of an image of `full` pixels, moved to where the view `to` puts the same part of it.
pub fn moved(t: Rect, full: Size, from: (Viewport, Size), to: (Viewport, Size)) -> Rect {
    if from == to {
        return t;
    }
    followed(t, from.0.placement(full, from.1).image, to.0.placement(full, to.1).image)
}

/// A zoomed `start`, laid in `from`, scaled so that what it showed covers `to`; a fitted one stays fitted.
pub fn covering(start: Viewport, from: Size, to: Size) -> Viewport {
    let Some(scale) = start.scale else { return start };
    let wanted = scale * (to.0 / from.0.max(1.0)).max(to.1 / from.1.max(1.0));
    let k = wanted.clamp(RANGE.0, RANGE.1) / scale;
    Viewport { scale: Some(scale * k), offset: (start.offset.0 * k, start.offset.1 * k) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_follows_its_image_to_the_same_share_of_the_new_frame() {
        // Fitted: the whole image grows from 800 to 1000 wide; the texture covering it follows exactly.
        let (from, to) = ((100.0, 50.0, 800.0, 600.0), (150.0, 40.0, 1000.0, 750.0));
        assert_eq!(followed(from, from, to), to);
        // Zoomed: the image keeps its scale and moves by half the growth; a region of it with it.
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
        let p = (img.0 + 1000.0 * s, img.1 + 800.0 * s, 2000.0 * s, 1600.0 * s);
        let landed = moved(p, full, (asked, size), (now, size));
        let (k, to) = (now.effective_scale(full, size), now.placement(full, size).image);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(landed.0, to.0 + 1000.0 * k) && near(landed.1, to.1 + 800.0 * k), "{landed:?}");
        assert!(near(landed.2, 2000.0 * k) && near(landed.3, 1600.0 * k), "{landed:?}");
        // Twin: laid where the job's view put it, the picture snaps back a zoom step, a tenth of its width.
        assert!((p.2 / landed.2 - 1.0 / 1.1).abs() < 1e-9 && (p.0 - landed.0).abs() > 10.0, "{p:?}");
    }

    #[test]
    fn a_zoomed_picture_covers_the_grown_canvas_and_a_fitted_one_stays_fitted() {
        let (full, from, to) = ((6000.0, 4000.0), (1000.0, 800.0), (1500.0, 900.0));
        let start = Viewport { scale: Some(0.5), offset: (100.0, -40.0) };
        let shown = |v: Viewport| moved((0.0, 0.0, from.0, from.1), full, (start, from), (v, to));
        let covers = |r: Rect| r.0 <= 0.0 && r.1 <= 0.0 && r.0 + r.2 >= to.0 && r.1 + r.3 >= to.1;
        assert!(covers(shown(covering(start, from, to))), "{:?}", shown(covering(start, from, to)));
        // Twin: the zoom kept as it was leaves the texture's edge inside the canvas.
        assert!(!covers(shown(start)));
        assert!(covering(Viewport::default(), from, to).is_fitted());
    }
}
