//! A frame drawn over a picture, the crop's and the measuring window's: the outside veiled or hatched, a bracket at each
//! corner and a bar across each edge, a cursor at each handle; and the handle a press takes.

use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, App, Bounds, ContentMask, CursorStyle, Div, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, size};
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

/// A box at `(l, t)` of `(wd, ht)`, each edge on a whole point so the veils and marks laid side by side still meet.
fn at(l: f64, t: f64, wd: f64, ht: f64) -> Div {
    let (l0, t0, r, b) = (l.round(), t.round(), (l + wd.max(0.0)).round(), (t + ht.max(0.0)).round());
    div().absolute().left(px(l0 as f32)).top(px(t0 as f32)).w(px((r - l0) as f32)).h(px((b - t0) as f32))
}

/// The four bands outside a frame shown at `(x, y, w, h)` in a box `(cw, ch)`: above, below, left and right of it.
fn outside((x, y, w, h): (f64, f64, f64, f64), (cw, ch): (f64, f64)) -> [(f64, f64, f64, f64); 4] {
    [(0.0, 0.0, cw, y), (0.0, y + h, cw, ch - y - h), (0.0, y, x, h), (x + w, y, cw - x - w, h)]
}

/// A frame shown at `(x, y, w, h)` in a box `(cw, ch)`: the outside veiled, the crop's thirds, its border, a bracket in
/// each corner and a bar across each edge's middle, each on a dark edge so it reads over any photo, and a cursor at each.
/// The handle under the hand, `active`, thickens its marks and lights the border; `held` closes the body's hand.
pub fn marks(frame: (f64, f64, f64, f64), room: (f64, f64), crop: bool, active: Option<Handle>, held: bool) -> Vec<AnyElement> {
    let mut marks: Vec<AnyElement> = outside(frame, room).into_iter().map(|(l, t, wd, ht)| at(l, t, wd, ht).bg(c(theme::CROP_SCRIM)).into_any_element()).collect();
    marks.extend(framed(frame, crop, active, held));
    marks
}

/// The measuring window as Prepare lays it over a whole frame: its outside hatched in its ink rather than veiled, so the
/// film's border it leaves out reads apart from what it measures, then its marks.
pub fn hatched(frame: (f64, f64, f64, f64), room: (f64, f64), active: Option<Handle>, held: bool) -> Vec<AnyElement> {
    let mut marks = vec![hatch(outside(frame, room))];
    marks.extend(framed(frame, false, active, held));
    marks
}

/// The hatch's tile and stroke, and the share of the window's ink it is drawn at, the film showing through it.
const HATCH_TILE: f64 = 12.0;
const HATCH_STROKE: f32 = 2.0;
const HATCH_INK: f32 = 0.6;

/// The share of the window's ink that lines what is read inside it, its margin left out.
const READ_INK: f32 = 0.4;

/// `bands` hatched with stripes rising to the right, each on a dark shade a point below, anchored on the box's corner
/// so they hold still as the window moves.
fn hatch(bands: [(f64, f64, f64, f64); 4]) -> AnyElement {
    let paint = move |bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App| {
        let o = bounds.origin;
        let on = |x: f64, y: f64| point(o.x + gpui::px(x as f32), o.y + gpui::px(y as f32));
        for band in bands.into_iter().filter(|b| b.2 > 0.0 && b.3 > 0.0) {
            let mask = ContentMask { bounds: Bounds::new(on(band.0, band.1), size(gpui::px(band.2 as f32), gpui::px(band.3 as f32))) };
            window.with_content_mask(Some(mask), |window| {
                for (drop, ink) in [(1.0, c(theme::CONTRAST_IDLE)), (0.0, theme::brand::faded(theme::WINDOW_INK, HATCH_INK))] {
                    let mut path = PathBuilder::stroke(gpui::px(HATCH_STROKE));
                    for ((x0, y0), (x1, y1)) in stripes(band) {
                        path.move_to(on(x0, y0 + drop));
                        path.line_to(on(x1, y1 + drop));
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                }
            });
        }
    };
    canvas(|_, _, _| (), paint).absolute().top_0().left_0().size_full().into_any_element()
}

/// The stripes x + y = a tile's multiple crossing the band `(l, t, w, h)`, each from below its foot to past its head.
fn stripes((l, t, w, h): (f64, f64, f64, f64)) -> Vec<((f64, f64), (f64, f64))> {
    let (first, last) = (((l + t) / HATCH_TILE).floor() as i64, ((l + w + t + h) / HATCH_TILE).ceil() as i64);
    let reach = HATCH_TILE;
    (first..=last).map(|n| n as f64 * HATCH_TILE).map(|s| ((s - t - h - reach, t + h + reach), (s - t + reach, t - reach))).collect()
}

/// A badge of `text` centred on `bx`, its foot on `by`, over a picture, as a step's keys are told under its frame.
pub fn badge(text: String, (bx, by): (f64, f64)) -> AnyElement {
    let badge = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS / 2.0)).rounded(theme::radius_badge()).bg(c(theme::FLAT)).whitespace_nowrap();
    let badge = badge.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT)).child(text);
    let anchor = div().absolute().left(px(bx.round() as f32)).top(px(by.round() as f32)).w(px(0.0)).h(px(0.0)).flex().items_end().justify_center();
    anchor.child(badge).into_any_element()
}

/// A frame's crop thirds, or the line round what the measuring window reads, then its border, brackets, bars and cursors
/// over its outside, as `marks` says.
fn framed((x, y, w, h): (f64, f64, f64, f64), crop: bool, active: Option<Handle>, held: bool) -> Vec<AnyElement> {
    let mut marks = Vec::new();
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
    if !crop {
        let m = oni_settings::geometry::MEASURE_MARGIN;
        let read = at(x + w * m, y + h * m, w * (1.0 - 2.0 * m), h * (1.0 - 2.0 * m));
        marks.push(read.border(px(theme::GUIDE_LINE)).border_color(theme::brand::faded(theme::WINDOW_INK, READ_INK)).into_any_element());
    }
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

    /// Every stripe through a band crosses it on the box's tile, the band's corners between the first and the last.
    #[test]
    fn the_hatch_crosses_every_band_on_the_tile_s_multiples() {
        let band = (30.0, 50.0, 100.0, 40.0);
        let lines = stripes(band);
        let sums: Vec<f64> = lines.iter().map(|((x, y), _)| x + y).collect();
        assert!(sums.iter().all(|s| (s / HATCH_TILE).fract() == 0.0), "{sums:?}");
        assert!(lines.iter().all(|((x0, y0), (x1, y1))| (x0 + y0 - x1 - y1).abs() < 1e-9 && *y0 > 90.0 && *y1 < 50.0));
        let (low, high) = (sums[0], sums[sums.len() - 1]);
        assert!(low <= 30.0 + 50.0 && high >= 130.0 + 90.0, "every corner of the band lies between the stripes");
        let on_band: Vec<f64> = (0..3).map(|n| 30.0 + 50.0 + f64::from(n) * HATCH_TILE).collect();
        assert!(on_band.iter().any(|s| (s / HATCH_TILE).fract() != 0.0), "twin: stripes anchored on the band drift with it");
    }
}
