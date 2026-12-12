//! The corrections ringed on the canvas while De-dust shows, each numbered as its tile is; the hand on a tile shows its
//! correction alone, with where its patch was copied from.

use crate::ds::plot::{self, Stroke};
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, div, prelude::*};
use oni_settings::cg::Point;

/// A stroke's box on the frame in fractions, left, top, width and height: its points' bounds grown by its brush,
/// `radius` and `full` in the frame's own pixels.
pub(crate) fn bounds(points: &[(f64, f64)], radius: f64, full: (f64, f64)) -> Option<[f64; 4]> {
    let (rx, ry) = (radius / full.0, radius / full.1);
    let first = points.first()?;
    let (l, t, r, b) = points.iter().fold((first.0, first.1, first.0, first.1), |(l, t, r, b), p| (l.min(p.0), t.min(p.1), r.max(p.0), b.max(p.1)));
    Some([l - rx, t - ry, r - l + 2.0 * rx, b - t + 2.0 * ry])
}

/// The middle of a stroke's points on the frame, its brush left out.
fn centre(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let [l, t, w, h] = bounds(points, 0.0, (1.0, 1.0))?;
    Some((l + w / 2.0, t + h / 2.0))
}

/// A stroke's points moved by its patch's `offset`, in fractions of the scan: where the patch was copied from.
pub(crate) fn copied_from(stroke: &[Point], offset: (f64, f64)) -> Vec<Point> {
    stroke.iter().map(|p| Point::new(p.x + offset.0, p.y + offset.1)).collect()
}

/// A ring in the sharpen tint, the side of a box's shorter edge, centred on it; in the canvas's points.
fn ring(left: f64, top: f64, wide: f64, tall: f64) -> Div {
    let side = wide.min(tall);
    let at = |v: f64| px(v.round() as f32);
    div().absolute().left(at(left + (wide - side) / 2.0)).top(at(top + (tall - side) / 2.0)).size(at(side)).rounded_full().border_1().border_color(c(theme::SHARPEN))
}

impl Studio {
    /// Each correction's ring over the box its stroke spans and its number off the ring's top right; the one under
    /// the hand alone while a tile holds it.
    pub fn correction_marks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let (Some((full, _, backing)), Some(scan)) = (self.frame(cx).filter(|_| self.editor.tab == oni_params::Tab::Dedust), self.scan(cx)) else {
            return Vec::new();
        };
        let Some((x, y, w, h)) = self.canvas.read(cx).shown.as_ref().map(|l| l.placed) else { return Vec::new() };
        let (s, numbers) = (self.settings(), self.dust_numbers());
        let placing = s.placing(scan);
        let shown = |id| self.editor.dust.hovered.is_none_or(|h| h == id);
        let mark = |(k, number): (&oni_settings::frame::Correction, &usize)| {
            let points: Vec<(f64, f64)> = k.stroke.iter().map(|p| placing.on_frame(*p)).map(|f| (f.x, f.y)).collect();
            let [l, t, bw, bh] = bounds(&points, k.radius, full)?;
            let at = |v: f64| px((v / backing).round() as f32);
            let (left, top, wide, tall) = (x + l * w, y + t * h, bw * w, bh * h);
            let ring = ring(left / backing, top / backing, wide / backing, tall / backing);
            let badge = div().absolute().left_0().bottom_0().px(px(theme::SPACE_XS + theme::SPACE_XXS)).rounded(theme::radius_badge()).bg(c(theme::MARK_BADGE));
            let badge = badge.text_size(px(theme::LABEL_SIZE)).text_color(c(theme::GUIDE)).whitespace_nowrap().child(number.to_string());
            let corner = div().absolute().left(at(left + wide) + px(1.0)).top(at(top) - px(1.0)).size_0().child(badge);
            Some([ring.into_any_element(), corner.into_any_element()])
        };
        s.corrections.iter().zip(&numbers).filter(|(k, _)| !k.stroke.is_empty() && shown(k.id)).filter_map(mark).flatten().collect()
    }

    /// The correction under the hand's source, once its patch is made: a ring where the patch was copied from and a
    /// line dashed from the stroke to it, the picture left whole under both.
    pub fn source_marks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let (Some(id), Some((full, _, backing)), Some(scan)) = (self.editor.dust.hovered, self.frame(cx), self.scan(cx)) else { return Vec::new() };
        let k = self.settings().corrections.iter().find(|k| k.id == id && !k.stroke.is_empty());
        let (Some(k), Some(copied), true) = (k, self.copied(id), self.editor.tab == oni_params::Tab::Dedust) else { return Vec::new() };
        let Some((x, y, w, h)) = self.canvas.read(cx).shown.as_ref().map(|l| l.placed) else { return Vec::new() };
        let placing = self.settings().placing(scan);
        let framed = |points: &[Point]| -> Vec<(f64, f64)> { points.iter().map(|p| placing.on_frame(*p)).map(|f| (f.x, f.y)).collect() };
        let (stroke, source) = (framed(&k.stroke), framed(&copied_from(&k.stroke, copied.offset)));
        let (Some(from), Some(to), Some([l, t, bw, bh])) = (centre(&stroke), centre(&source), bounds(&source, k.radius, full)) else { return Vec::new() };
        let on = |(fx, fy): (f64, f64)| ((x + fx * w) / backing, (y + fy * h) / backing);
        let line = Stroke { dash: Some(theme::SOURCE_DASH), ..Stroke::new(vec![on(from), on(to)], c(theme::SHARPEN), theme::GUIDE_LINE) };
        let ring = ring((x + l * w) / backing, (y + t * h) / backing, bw * w / backing, bh * h / backing);
        vec![ring.into_any_element(), plot::overlay(vec![line], Vec::new()).into_any_element()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marks_box_holds_its_stroke_and_its_brush() {
        let [l, t, w, h] = bounds(&[(0.2, 0.3), (0.4, 0.35)], 30.0, (3000.0, 2000.0)).expect("a stroke");
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(l, 0.19) && near(t, 0.285) && near(w, 0.22) && near(h, 0.08), "{l} {t} {w} {h}");
        // The brush left out, a speck painted with one press would be ringed at no size at all.
        let [.., w0, h0] = bounds(&[(0.2, 0.3)], 0.0, (3000.0, 2000.0)).expect("a press");
        assert!(w0 == 0.0 && h0 == 0.0, "twin: a box without its brush is empty");
        assert!(bounds(&[], 30.0, (3000.0, 2000.0)).is_none());
    }

    #[test]
    fn a_source_lies_its_patch_s_offset_away_y_down() {
        let copied = copied_from(&[Point::new(0.2, 0.3)], (0.1, -0.05));
        assert!((copied[0].x - 0.3).abs() < 1e-12 && (copied[0].y - 0.25).abs() < 1e-12, "{copied:?}");
        // Twin: the offset read y up would lay the source below the stroke.
        assert!((copied[0].y - 0.35).abs() > 0.05);
    }
}
