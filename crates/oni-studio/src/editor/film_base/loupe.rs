//! The loupe the film base's pick shows under the pointer: the canvas's own surface painted again, magnified nearest
//! neighbour about the pointer and clipped to a square, the picker's disc in it, what to do above.

use crate::ds::geom;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Bounds, Context, IntoElement, ParentElement, Styled, canvas, div, point, size};
use crate::ds::theme::px;

/// The loupe's side, in points.
pub const SIDE: f64 = 160.0;
/// The fewest of the canvas's pixels the loupe spans, so a small disc still shows its surround.
const LEAST: f64 = 64.0;

/// How many times the loupe enlarges the canvas: `LEAST` of its pixels across at least, or twice the disc of
/// `radius` points, on a screen of `backing` pixels a point.
pub fn magnification(backing: f64, radius: f64) -> f64 {
    let span = LEAST.max((4.0 * radius * backing).ceil());
    SIDE * backing / span
}

impl Studio {
    /// The loupe over the canvas while the pick is armed and the pointer is over the photo.
    pub fn loupe(&self, cx: &Context<Self>) -> Option<AnyElement> {
        (self.armed() == Some(crate::editor::tools::Armed::FilmBase)).then_some(())?;
        let at = self.editor.pointer?;
        let (buffer, (x, y, w, h)) = self.canvas.read(cx).shown.as_ref().map(|l| (l.buffer.clone(), l.placed))?;
        let (_, _, backing) = self.frame(cx)?;
        let origin = geom::get("canvas")?.origin;
        let (sx, sy, sw, sh) = (x / backing, y / backing, w / backing, h / backing);
        let (ax, ay) = (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
        if ax < sx || ay < sy || ax > sx + sw || ay > sy + sh {
            return None;
        }
        let radius = self.brush_shown(cx).map_or(0.0, f64::from);
        let m = magnification(backing, radius) / backing;
        let half = SIDE / 2.0;
        // The photo enlarged about the pointer, which lands on the loupe's centre.
        let (ox, oy, mw, mh) = (half - (ax - sx) * m, half - (ay - sy) * m, sw * m, sh * m);
        let picture = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let at = point(bounds.origin.x + px(ox as f32), bounds.origin.y + px(oy as f32));
                window.paint_surface(Bounds { origin: at, size: size(px(mw as f32), px(mh as f32)) }, buffer.0);
            },
        )
        .absolute()
        .size_full();
        let disc = radius * m;
        let ring = div()
            .absolute()
            .left(px((half - disc) as f32))
            .top(px((half - disc) as f32))
            .size(px((2.0 * disc) as f32))
            .rounded_full()
            .border_1()
            .border_color(c(theme::SELECTED));
        let side = px(SIDE as f32);
        let glass = div()
            .absolute()
            .left(px((ax - half) as f32))
            .top(px((ay - half) as f32))
            .size(side)
            .rounded(theme::radius_card())
            .overflow_hidden()
            .bg(c(theme::CANVAS))
            .child(picture)
            .child(ring)
            .child(div().absolute().size_full().rounded(theme::radius_card()).border_1().border_color(c(theme::SELECTED)));
        let tip = div()
            .px(px(theme::SPACE_SM))
            .py(px(theme::SPACE_XS))
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .text_size(px(theme::LABEL_SIZE))
            .text_color(c(theme::TEXT))
            .child(oni_i18n::tr("Pick the film base"));
        let above = div()
            .absolute()
            .left(px((ax - SIDE) as f32))
            .top(px((ay - half - f64::from(theme::SPACE_XS) - SIDE) as f32))
            .w(px((2.0 * SIDE) as f32))
            .h(side)
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .child(tip);
        Some(div().absolute().top_0().left_0().size_full().child(glass).child(above).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small disc spans the least of 64 pixels, a large one twice its diameter.
    #[test]
    fn spans_the_least_or_twice_the_disc() {
        assert!((magnification(2.0, 2.0) - 5.0).abs() < 1e-9);
        assert!((magnification(2.0, 20.0) - 2.0).abs() < 1e-9);
        assert!((magnification(1.0, 8.0) - 160.0 / 64.0).abs() < 1e-9);
    }

    /// The twin: a span counted in points rather than pixels enlarges a Retina screen twice too little.
    #[test]
    fn twin_points_not_pixels() {
        let wrong = |backing: f64, radius: f64| SIDE * backing / LEAST.max((4.0 * radius).ceil());
        assert!((wrong(2.0, 20.0) - magnification(2.0, 20.0)).abs() > 0.5);
    }
}
