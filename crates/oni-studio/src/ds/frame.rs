//! A frame drawn over a picture, the crop's and the measuring window's: the outside veiled, a bracket at each corner
//! and a bar across each edge, a cursor at each handle; and the handle a press takes.

use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, CursorStyle, div, prelude::*};
use oni_settings::geometry::handles::Handle;

/// How near a corner or an edge a press takes it, in points.
const REACH: f64 = 12.0;

/// The handle under `p` on a frame shown at `(x, y, w, h)`, corners before edges and edges before the body.
pub fn handle_at((x, y, w, h): (f64, f64, f64, f64), p: (f64, f64)) -> Option<Handle> {
    let near = |a: f64, b: f64| (a - b).abs() <= REACH;
    let (left, right, top, bottom) = (near(p.0, x), near(p.0, x + w), near(p.1, y), near(p.1, y + h));
    let across = p.0 > x - REACH && p.0 < x + w + REACH;
    let along = p.1 > y - REACH && p.1 < y + h + REACH;
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => Handle::TopLeft,
        (_, true, true, _) => Handle::TopRight,
        (true, _, _, true) => Handle::BottomLeft,
        (_, true, _, true) => Handle::BottomRight,
        (true, ..) | (_, true, ..) if along => if left { Handle::Left } else { Handle::Right },
        (_, _, true, _) | (.., true) if across => if top { Handle::Top } else { Handle::Bottom },
        _ if p.0 > x && p.0 < x + w && p.1 > y && p.1 < y + h => Handle::Body,
        _ => return None,
    })
}

/// A frame shown at `(x, y, w, h)` in a box `(cw, ch)`: the outside veiled, the crop's thirds, its border, a bracket in
/// each corner and a bar across each edge's middle, each on a dark edge so it reads over any photo, and a cursor at each.
/// The handle under the hand, `active`, thickens its marks and lights the border; `held` closes the body's hand.
pub fn marks((x, y, w, h): (f64, f64, f64, f64), (cw, ch): (f64, f64), crop: bool, active: Option<Handle>, held: bool) -> Vec<AnyElement> {
    // Each edge on a whole point, so the veils and marks laid side by side still meet.
    let at = |l: f64, t: f64, wd: f64, ht: f64| {
        let (l0, t0, r, b) = (l.round(), t.round(), (l + wd.max(0.0)).round(), (t + ht.max(0.0)).round());
        div().absolute().left(px(l0 as f32)).top(px(t0 as f32)).w(px((r - l0) as f32)).h(px((b - t0) as f32))
    };
    let veil = |l, t, wd, ht| at(l, t, wd, ht).bg(c(theme::CROP_SCRIM)).into_any_element();
    let mut marks = vec![veil(0.0, 0.0, cw, y), veil(0.0, y + h, cw, ch - y - h), veil(0.0, y, x, h), veil(x + w, y, cw - x - w, h)];
    let (line, edge) = (f64::from(theme::GUIDE_LINE), c(theme::CONTRAST_EDGE));
    for k in [1.0, 2.0].into_iter().filter(|_| crop) {
        let (gx, gy) = (x + w * k / 3.0, y + h * k / 3.0);
        marks.push(at(gx - 1.5 * line, y, 3.0 * line, h).bg(edge).child(at(line, 0.0, line, h).bg(c(theme::GUIDE))).into_any_element());
        marks.push(at(x, gy - 1.5 * line, w, 3.0 * line).bg(edge).child(at(0.0, line, w, line).bg(c(theme::GUIDE))).into_any_element());
    }
    // The measuring window keeps its own ink, the crop the guides'.
    let ink = if crop { theme::GUIDE } else { theme::WINDOW_INK };
    let (border, frame) = match (active, crop) {
        (Some(_), _) => (theme::GUIDE_LINE + 1.0, if crop { theme::SELECTED } else { theme::WINDOW_INK }),
        (None, true) => (theme::GUIDE_LINE, theme::FRAME),
        (None, false) => (theme::GUIDE_LINE, theme::WINDOW_INK),
    };
    marks.push(at(x, y, w, h).border(px(border)).border_color(c(frame)).into_any_element());
    let (stroke, halo) = (f64::from(theme::CROP_STROKE), f64::from(theme::CROP_HALO));
    let corner = f64::from(theme::CROP_CORNER).min(w.min(h) / 3.0);
    let span = f64::from(theme::CROP_EDGE).min((w.min(h) - 2.0 * corner).max(4.0 * stroke));
    // A bar a pixel thicker into the frame while its handle is under the hand.
    let bar = |l: f64, t: f64, wd: f64, ht: f64, of: Handle| {
        let grow = if active == Some(of) { 1.0 } else { 0.0 };
        let (wd, ht) = (if wd < ht { wd + grow } else { wd }, if ht <= wd { ht + grow } else { ht });
        let lit = at(l, t, wd, ht).bg(c(ink));
        [at(l - halo / 2.0, t - halo / 2.0, wd + halo, ht + halo).bg(c(theme::CONTRAST_IDLE)).into_any_element(), lit.into_any_element()]
    };
    let corners = [(false, false, Handle::TopLeft), (true, false, Handle::TopRight), (false, true, Handle::BottomLeft), (true, true, Handle::BottomRight)];
    for (right, bottom, of) in corners {
        let (cx0, cy0) = (if right { x + w - stroke } else { x }, if bottom { y + h - stroke } else { y });
        let (hx, vy) = (if right { x + w - corner } else { x }, if bottom { y + h - corner } else { y });
        marks.extend(bar(hx, cy0, corner, stroke, of));
        marks.extend(bar(cx0, vy, stroke, corner, of));
    }
    marks.extend(bar(x + (w - span) / 2.0, y - stroke / 2.0, span, stroke, Handle::Top));
    marks.extend(bar(x + (w - span) / 2.0, y + h - stroke / 2.0, span, stroke, Handle::Bottom));
    marks.extend(bar(x - stroke / 2.0, y + (h - span) / 2.0, stroke, span, Handle::Left));
    marks.extend(bar(x + w - stroke / 2.0, y + (h - span) / 2.0, stroke, span, Handle::Right));
    let r = REACH;
    let body = if held && active == Some(Handle::Body) { CursorStyle::ClosedHand } else { CursorStyle::OpenHand };
    marks.push(at(x, y, w, h).cursor(body).into_any_element());
    let zones = [
        (x - r, y - r, 2.0 * r, 2.0 * r, CursorStyle::ResizeUpLeftDownRight),
        (x + w - r, y + h - r, 2.0 * r, 2.0 * r, CursorStyle::ResizeUpLeftDownRight),
        (x + w - r, y - r, 2.0 * r, 2.0 * r, CursorStyle::ResizeUpRightDownLeft),
        (x - r, y + h - r, 2.0 * r, 2.0 * r, CursorStyle::ResizeUpRightDownLeft),
        (x - r, y + r, 2.0 * r, h - 2.0 * r, CursorStyle::ResizeLeftRight),
        (x + w - r, y + r, 2.0 * r, h - 2.0 * r, CursorStyle::ResizeLeftRight),
        (x + r, y - r, w - 2.0 * r, 2.0 * r, CursorStyle::ResizeUpDown),
        (x + r, y + h - r, w - 2.0 * r, 2.0 * r, CursorStyle::ResizeUpDown),
    ];
    marks.extend(zones.into_iter().map(|(l, t, wd, ht, cursor)| at(l, t, wd, ht).cursor(cursor).into_any_element()));
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_takes_a_corner_before_an_edge_and_an_edge_before_the_body() {
        let frame = (100.0, 100.0, 400.0, 300.0);
        assert_eq!(handle_at(frame, (104.0, 96.0)), Some(Handle::TopLeft));
        assert_eq!(handle_at(frame, (505.0, 402.0)), Some(Handle::BottomRight));
        assert_eq!(handle_at(frame, (300.0, 395.0)), Some(Handle::Bottom));
        assert_eq!(handle_at(frame, (92.0, 250.0)), Some(Handle::Left));
        assert_eq!(handle_at(frame, (300.0, 250.0)), Some(Handle::Body));
        // Twin: a press past the reach outside the frame takes nothing, beside an edge but off its length too.
        assert_eq!(handle_at(frame, (60.0, 250.0)), None);
        assert_eq!(handle_at(frame, (92.0, 450.0)), None);
    }
}
