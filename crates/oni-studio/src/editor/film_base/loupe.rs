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
        let m = magnification(backing, radius);
        let half = SIDE / 2.0;
        // The photo enlarged about the pointer, which lands on the loupe's centre.
        let (ox, oy, mw, mh) = (half - (ax - sx) * m, half - (ay - sy) * m, sw * m, sh * m);
        let picture = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                // The photo lies on the screen's own pixels, wherever the pointer puts it.
                let at = point(bounds.origin.x + gpui::px(ox as f32), bounds.origin.y + gpui::px(oy as f32));
                buffer.paint(window, Bounds { origin: at, size: size(gpui::px(mw as f32), gpui::px(mh as f32)) });
            },
        )
        .absolute()
        .size_full();
        let ring = guide_ring(half, 2.0 * (radius * m).round());
        let side = px(SIDE as f32);
        let glass = div()
            .absolute()
            .left(px((ax - half).round() as f32))
            .top(px((ay - half).round() as f32))
            .size(side)
            .rounded(theme::radius_card())
            .overflow_hidden()
            .bg(c(theme::CANVAS))
            .child(picture)
            .child(ring)
            .child(div().absolute().size_full().rounded(theme::radius_card()).border_1().border_color(c(theme::WHITE)));
        let words = div().text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT));
        let tip = crate::ds::outward(theme::TIP, theme::radius_track(), 0.0).px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS));
        let tip = tip.child(words.child(oni_i18n::tr("Pick the film base")));
        let above = div()
            .absolute()
            .left(px((ax - SIDE).round() as f32))
            .top(px((ay - half - f64::from(theme::SPACE_XS) - SIDE).round() as f32))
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

/// The guide ring round a disc of `diameter` centred at `centre` of the loupe: a white line straddling the disc's edge
/// on a dark halo either side, so it reads on any film.
fn guide_ring(centre: f64, diameter: f64) -> impl IntoElement {
    let (line, halo) = (2.0 * theme::GUIDE_LINE, theme::GUIDE_LINE);
    let outer = diameter + f64::from(line + 2.0 * halo);
    let place = div().absolute().left(px((centre - outer / 2.0) as f32)).top(px((centre - outer / 2.0) as f32)).size(px(outer as f32));
    // Two siblings, as a child would be laid inside its parent's border.
    let dark = div().absolute().inset_0().rounded_full().border(px(line + 2.0 * halo)).border_color(c(theme::CONTRAST_EDGE));
    let white = div().absolute().left(px(halo)).top(px(halo)).size(px((diameter + f64::from(line)) as f32)).rounded_full();
    place.child(dark).child(white.border(px(line)).border_color(c(theme::WHITE)))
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

    /// A disc past the least span fills half the loupe on any screen, the enlargement read in points a point.
    #[test]
    fn a_large_disc_spans_half_the_loupe() {
        for backing in [1.0, 2.0] {
            assert!((2.0 * 20.0 * magnification(backing, 20.0) - SIDE / 2.0).abs() < 1e-9, "{backing}");
        }
        // Twin: the enlargement divided by the backing again shows a Retina disc a quarter of the loupe.
        assert!((2.0 * 20.0 * magnification(2.0, 20.0) / 2.0 - SIDE / 2.0).abs() > 10.0);
    }
}
