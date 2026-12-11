//! A mode's frame on the canvas: drawn over the photo shown whole, the outside veiled, its corners, edges and body taken
//! by the hand, each move laid at once and the drag one step; Escape puts it back where the press found it.

pub mod board;
pub mod dial;

use crate::ds::geom;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, CursorStyle, Pixels, Point, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::viewport::Viewport;
use oni_core::Command;
use oni_params::{Hand, Mode, Tab};
use oni_settings::cg::Rect;
use oni_settings::geometry::handles::{self, Handle};

/// How near a corner or an edge a press takes it, in points.
const REACH: f64 = 12.0;

/// A frame held: its handle, the frame at the press, the photo's frame on screen in points, where the press landed,
/// and whether Escape put it back, so the rest of the drag moves nothing.
#[derive(Clone, Copy)]
pub struct Held {
    handle: Handle,
    from: Rect,
    size: (f64, f64),
    at: Point<Pixels>,
    spent: bool,
}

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

impl Studio {
    /// The mode armed whose frame the canvas draws.
    fn framing(&self) -> Option<&'static dyn Mode> {
        self.armed_mode().filter(|m| m.hand() == Hand::Frame)
    }

    /// The ink of the canvas tool whose pane shows, ringing the card.
    pub fn ring(&self) -> Option<u32> {
        match self.tab {
            Tab::Crop => Some(crate::ds::theme::CROP),
            Tab::Dedust => Some(crate::ds::theme::DUST),
            _ => None,
        }
    }

    pub fn scan(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        self.canvas.read(cx).shown.as_ref().map(|l| l.scan)
    }

    /// The upright photo on the canvas in points, centred where the viewport lays the render.
    fn image_frame(&self, cx: &Context<Self>) -> Option<(f64, f64, f64, f64)> {
        let (full, view, backing) = self.frame(cx)?;
        let oriented = self.settings().geometry.oriented_size(self.scan(cx)?);
        let scale = self.viewport.effective_scale(full, view) / backing;
        let offset = (self.viewport.offset.0 / backing, self.viewport.offset.1 / backing);
        let (x, y) = Viewport::centre((view.0 / backing, view.1 / backing), offset);
        let (w, h) = (oriented.0 * scale, oriented.1 * scale);
        Some((x - w / 2.0, y - h / 2.0, w, h))
    }

    /// Where `handle` of the armed frame lies on the window.
    pub fn handle_point(&self, handle: Handle, cx: &Context<Self>) -> Option<Point<Pixels>> {
        let rect = self.framing()?.frame(self.settings())?;
        let (x, y, w, h) = handles::shown(rect, self.image_frame(cx)?);
        let origin = geom::get("canvas")?.origin;
        let (fx, fy) = match handle {
            Handle::Body => (0.5, 0.5),
            Handle::TopLeft => (0.0, 0.0),
            Handle::TopRight => (1.0, 0.0),
            Handle::BottomLeft => (0.0, 1.0),
            Handle::BottomRight => (1.0, 1.0),
            Handle::Left => (0.0, 0.5),
            Handle::Right => (1.0, 0.5),
            Handle::Top => (0.5, 0.0),
            Handle::Bottom => (0.5, 1.0),
        };
        Some(gpui::point(origin.x + gpui::px((x + w * fx) as f32), origin.y + gpui::px((y + h * fy) as f32)))
    }

    /// The press takes the handle under it; whether one was.
    pub fn grab_frame(&mut self, at: Point<Pixels>, cx: &Context<Self>) -> bool {
        let Some(rect) = self.framing().and_then(|m| m.frame(self.settings())) else { return false };
        let (Some(image), Some(origin)) = (self.image_frame(cx), geom::get("canvas").map(|b| b.origin)) else { return false };
        let p = (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
        let Some(handle) = handle_at(handles::shown(rect, image), p) else { return false };
        self.store.hold();
        self.held = Some(Held { handle, from: rect, size: (image.2, image.3), at, spent: false });
        true
    }

    /// The handle held moved to `at`: the frame laid there, the photo shown whole staying as it is.
    pub fn drag_frame(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(h), Some(m), Some(scan)) = (self.held.filter(|h| !h.spent), self.framing(), self.scan(cx)) else { return };
        let by = (f64::from(at.x - h.at.x), f64::from(at.y - h.at.y));
        let proposed = handles::apply(h.handle, h.from, h.size, by);
        if let Some(next) = m.framed(self.settings(), h.handle, proposed, scan) {
            self.store.apply(Command::Write(Box::new(next)));
            cx.notify();
        }
    }

    pub fn release_frame(&mut self, cx: &mut Context<Self>) {
        if self.held.take().is_some() {
            self.store.release();
            self.write_at_rest(cx);
            cx.notify();
        }
    }

    /// An arrow on the armed frame moves it as a drag does, ⇧ ten times as far, ⌥ its right and bottom edges; whether a
    /// frame took it.
    pub fn nudge_frame(&mut self, key: &str, shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        let (Some(m), Some((handle, by))) = (self.framing(), crate::prepare::window::arrow_text(key).and_then(|t| handles::arrow(t, shift, option))) else {
            return false;
        };
        let (Some(rect), Some(image), Some(scan)) = (m.frame(self.settings()), self.image_frame(cx), self.scan(cx)) else { return true };
        if let Some(next) = m.framed(self.settings(), handle, handles::apply(handle, rect, (image.2, image.3), by), scan) {
            self.command(Command::Write(Box::new(next)), cx);
        }
        true
    }

    /// Escape in a drag: the frame back where the press found it; whether a frame was held.
    pub fn cancel_frame(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(h) = self.held.as_mut().filter(|h| !h.spent) else { return false };
        h.spent = true;
        let from = h.from;
        let mut back = self.settings().clone();
        back.geometry.crop = from;
        self.store.apply(Command::Write(Box::new(back)));
        cx.notify();
        true
    }

    /// One of the mode's choices beside its frame.
    /// A canvas tool left by Done, or by Cancel with what it moves on the open photo put back as it opened: Crop's
    /// framing, De-dust's corrections; then the tab it opened from.
    pub fn leave_tool(&mut self, cancel: bool, cx: &mut Context<Self>) {
        let entry = self.tool_entry.take();
        if let Some((_, _, kept)) = entry.as_ref().filter(|(_, i, _)| cancel && *i == self.index) {
            let mut next = self.settings().clone();
            match self.tab {
                Tab::Crop => next.geometry = kept.geometry,
                _ => next.corrections = kept.corrections.clone(),
            }
            if next != *self.settings() {
                self.command(Command::Write(Box::new(next)), cx);
            }
        }
        self.tab_to(entry.map_or(Tab::Colour, |(from, _, _)| from), cx);
    }

    /// A frame's own key: armed, its frame on the photo, laid by its choice where none is placed; pressed again, the
    /// tab's own frame back.
    pub fn arm_on_frame(&mut self, m: &'static dyn Mode, label: &str, cx: &mut Context<Self>) {
        if self.armed == Some(m.id()) {
            self.arm_for_tab();
            return cx.notify();
        }
        self.choose_on_frame(m, label, cx);
        self.armed = Some(m.id());
        cx.notify();
    }

    pub fn choose_on_frame(&mut self, m: &'static dyn Mode, label: &str, cx: &mut Context<Self>) {
        let Some(scan) = self.scan(cx) else { return };
        if let Some(next) = m.choose(self.settings(), label, scan) {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }

    /// The frame drawn: the outside veiled, its border, its thirds while held, a cursor at each handle.
    pub fn frame_marks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(rect) = self.framing().and_then(|m| m.frame(self.settings())) else { return Vec::new() };
        let (Some(image), Some(bounds)) = (self.image_frame(cx), geom::get("canvas")) else { return Vec::new() };
        let shown = handles::shown(rect, image);
        marks(shown, (f64::from(bounds.size.width), f64::from(bounds.size.height)), true)
    }
}

/// A frame shown at `(x, y, w, h)` in a box `(cw, ch)`: the outside veiled, the crop's thirds, its border, a bracket in
/// each corner and a bar across each edge's middle, each on a dark edge so it reads over any photo, and a cursor at each.
pub fn marks((x, y, w, h): (f64, f64, f64, f64), (cw, ch): (f64, f64), crop: bool) -> Vec<AnyElement> {
    // Each edge on a whole point, so the veils and marks laid side by side still meet.
    let at = |l: f64, t: f64, wd: f64, ht: f64| {
        let (l0, t0, r, b) = (l.round(), t.round(), (l + wd.max(0.0)).round(), (t + ht.max(0.0)).round());
        div().absolute().left(px(l0 as f32)).top(px(t0 as f32)).w(px((r - l0) as f32)).h(px((b - t0) as f32))
    };
    let veil = |l, t, wd, ht| at(l, t, wd, ht).bg(c(theme::VEIL)).into_any_element();
    let mut marks = vec![veil(0.0, 0.0, cw, y), veil(0.0, y + h, cw, ch - y - h), veil(0.0, y, x, h), veil(x + w, y, cw - x - w, h)];
    let (line, edge) = (f64::from(theme::GUIDE_LINE), c(theme::CONTRAST_EDGE));
    for k in [1.0, 2.0].into_iter().filter(|_| crop) {
        let (gx, gy) = (x + w * k / 3.0, y + h * k / 3.0);
        marks.push(at(gx - 1.5 * line, y, 3.0 * line, h).bg(edge).child(at(line, 0.0, line, h).bg(c(theme::GUIDE))).into_any_element());
        marks.push(at(x, gy - 1.5 * line, w, 3.0 * line).bg(edge).child(at(0.0, line, w, line).bg(c(theme::GUIDE))).into_any_element());
    }
    marks.push(at(x, y, w, h).border_1().border_color(c(theme::FRAME)).into_any_element());
    let (stroke, halo) = (f64::from(theme::CROP_STROKE), f64::from(theme::CROP_HALO));
    let corner = f64::from(theme::CROP_CORNER).min(w.min(h) / 3.0);
    let span = f64::from(theme::CROP_EDGE).min((w.min(h) - 2.0 * corner).max(4.0 * stroke));
    let bar = |l: f64, t: f64, wd: f64, ht: f64| {
        let lit = at(l, t, wd, ht).bg(c(theme::GUIDE));
        [at(l - halo / 2.0, t - halo / 2.0, wd + halo, ht + halo).bg(c(theme::CONTRAST_IDLE)).into_any_element(), lit.into_any_element()]
    };
    for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
        let (cx0, cy0) = (if right { x + w - stroke } else { x }, if bottom { y + h - stroke } else { y });
        let (hx, vy) = (if right { x + w - corner } else { x }, if bottom { y + h - corner } else { y });
        marks.extend(bar(hx, cy0, corner, stroke));
        marks.extend(bar(cx0, vy, stroke, corner));
    }
    marks.extend(bar(x + (w - span) / 2.0, y - stroke / 2.0, span, stroke));
    marks.extend(bar(x + (w - span) / 2.0, y + h - stroke / 2.0, span, stroke));
    marks.extend(bar(x - stroke / 2.0, y + (h - span) / 2.0, stroke, span));
    marks.extend(bar(x + w - stroke / 2.0, y + (h - span) / 2.0, stroke, span));
    let r = REACH;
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
