//! Where the photo lies on the surface: the stage the bands leave, the mat round it, and the view's place in them.

use super::*;

/// The bands the interface lays over the surface's edges, in its pixels: a sheet, a panel, a rail, a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct Bands {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Where the photo is fitted on the surface: its corner from the surface's top left and its size, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Stage {
    pub(super) at: (f64, f64),
    pub(super) size: (f64, f64),
}

impl Stage {
    /// `canvas` less its four `bands`, a pixel across and down at least: the near band first, the far one within what
    /// it leaves.
    pub(super) fn of(canvas: (f64, f64), bands: Bands) -> Stage {
        let (w, h) = canvas;
        let cut = |len: f64, near: f64, far: f64| {
            let near = near.clamp(0.0, (len - 1.0).max(0.0));
            (near, far.clamp(0.0, (len - 1.0 - near).max(0.0)))
        };
        let ((left, right), (top, bottom)) = (cut(w, bands.left, bands.right), cut(h, bands.top, bands.bottom));
        Stage { at: (left, top), size: ((w - left - right).max(0.0), (h - top - bottom).max(0.0)) }
    }

    /// A point of the surface in the stage's own pixels.
    pub(super) fn local(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (x - self.at.0, y - self.at.1)
    }

    fn bounds(&self) -> Bounds {
        Bounds { left: self.at.0, top: self.at.1, right: self.at.0 + self.size.0, bottom: self.at.1 + self.size.1 }
    }
}

/// A rectangle of the surface, in its pixels from its top left.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What the screen shows of the photo: the whole photo's rectangle, past the stage once zoomed, the stage it is fitted
/// in, its scale against its full resolution (1 at 100 %) and the scale fitting it, and that full resolution in pixels.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Displayed {
    pub photo: Bounds,
    pub stage: Bounds,
    pub scale: f64,
    pub fit: f64,
    pub fitted: bool,
    pub full_width: f64,
    pub full_height: f64,
    /// The quarter turns counter-clockwise, 0 to 3, and the mirror the frame lays: a turn of a square photo moves no bound.
    pub quarters: u8,
    pub mirrored: bool,
    /// The deepest scale a pinch reaches, its hard stop.
    pub most: f64,
}

impl Displayed {
    /// `viewport` as `framing` lays it, turned by `turn`, as the screen shows it.
    pub(super) fn of(viewport: &Viewport, framing: &Framing, turn: Turn) -> Displayed {
        let (x, y, w, h) = framing.image(viewport);
        let (x, y) = (x + framing.stage.at.0, y + framing.stage.at.1);
        Displayed {
            photo: Bounds { left: x, top: y, right: x + w, bottom: y + h },
            stage: framing.stage.bounds(),
            scale: framing.scale(viewport),
            fit: framing.fit(),
            fitted: viewport.is_fitted(),
            full_width: framing.full.0,
            full_height: framing.full.1,
            quarters: turn.quarters,
            mirrored: turn.mirrored,
            most: hand::most(framing.fit()),
        }
    }
}

/// The margin kept around the photo at fit, in surface pixels on each side, melting as it is zoomed.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Mat {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// The zoom, in fitted scales, from which no mat is left: whole at fit, melting evenly to there.
    pub release: f64,
    /// The share of the height to spare above a photo fitted by its width, at most `panorama` wide over high.
    pub bias: f64,
    pub panorama: f64,
}

/// No mat: the photo fitted to the stage's edges and centred in it.
impl Default for Mat {
    fn default() -> Mat {
        Mat { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0, release: 1.0, bias: 0.5, panorama: 0.0 }
    }
}

/// How a view lays a photo of `full` pixels in `stage` within `mat`; every rectangle in the stage's own pixels. A view's
/// offset is the photo's centre from the centre of the region the mat leaves at its scale, along an axis it overflows.
#[derive(Clone, Copy, Debug)]
pub(super) struct Framing {
    pub(super) full: (f64, f64),
    pub(super) stage: Stage,
    pub(super) mat: Mat,
}

impl Framing {
    /// The region left inside `share` of the mat: its corner and size, a pixel across at least.
    pub(super) fn region(&self, share: f64) -> (f64, f64, f64, f64) {
        let (m, (w, h)) = (&self.mat, self.stage.size);
        let (left, top) = (m.left.max(0.0) * share, m.top.max(0.0) * share);
        let (right, bottom) = (m.right.max(0.0) * share, m.bottom.max(0.0) * share);
        (left, top, (w - left - right).max(1.0), (h - top - bottom).max(1.0))
    }

    /// The scale fitting the photo whole inside the full mat.
    pub(super) fn fit(&self) -> f64 {
        let (.., w, h) = self.region(1.0);
        Viewport::default().effective_scale(self.full, (w, h))
    }

    pub(super) fn scale(&self, v: &Viewport) -> f64 {
        v.scale.unwrap_or_else(|| self.fit())
    }

    /// The share of the mat left at scale `s`: whole at fit, none from `release` times it.
    pub(super) fn melted(&self, s: f64) -> f64 {
        let (fit, release) = (self.fit(), self.mat.release);
        if release > 1.0 { (1.0 - (s / fit - 1.0) / (release - 1.0)).clamp(0.0, 1.0) } else { f64::from(u8::from(s <= fit)) }
    }

    /// The share of the height to spare laid above the photo: the mat's bias for a photo fitted by its width whose
    /// width over height is at most the mat's panorama, a half for any other.
    fn above(&self) -> f64 {
        let ((w, h), (.., rw, rh)) = (self.full, self.region(1.0));
        let by_width = w * rh > h * rw;
        if by_width && h > 0.0 && w / h <= self.mat.panorama { self.mat.bias.clamp(0.0, 1.0) } else { 0.5 }
    }

    /// The photo's corner and size at `v`, in the stage's pixels.
    pub(super) fn image(&self, v: &Viewport) -> (f64, f64, f64, f64) {
        let s = self.scale(v);
        let (iw, ih) = (self.full.0 * s, self.full.1 * s);
        let (rx, ry, rw, rh) = self.region(self.melted(s));
        let share = if ih < rh { self.above() } else { 0.5 };
        (rx + (rw - iw) / 2.0 + v.offset.0, ry + share * (rh - ih) + v.offset.1, iw, ih)
    }

    /// The photo's corner and size at `v`, in the surface's pixels.
    pub(super) fn placed(&self, v: &Viewport) -> (f64, f64, f64, f64) {
        let (x, y, w, h) = self.image(v);
        (x + self.stage.at.0, y + self.stage.at.1, w, h)
    }

    /// How far a pan reaches at scale `s` along each axis: the photo still covering the region it overflows.
    pub(super) fn limit(&self, s: f64) -> (f64, f64) {
        let (.., rw, rh) = self.region(self.melted(s));
        ((self.full.0 * s - rw).max(0.0) / 2.0, (self.full.1 * s - rh).max(0.0) / 2.0)
    }

    /// `v`'s offset held where the photo still covers the region it overflows, none along an axis it fits.
    pub(super) fn clamp(&self, v: &mut Viewport) {
        let limit = self.limit(self.scale(v));
        v.offset = (v.offset.0.clamp(-limit.0, limit.0), v.offset.1.clamp(-limit.1, limit.1));
    }

    /// The offset laying the photo's point under `around`, in the stage's pixels, where it lay at `v`, once at scale `to`;
    /// unheld, so a hand's pinch may carry it past an edge.
    pub(super) fn about(&self, v: &Viewport, to: f64, around: (f64, f64)) -> (f64, f64) {
        let from = self.scale(v);
        let (x, y, ..) = self.image(v);
        let held = ((around.0 - x) / from, (around.1 - y) / from);
        let centre = (around.0 - held.0 * to + self.full.0 * to / 2.0, around.1 - held.1 * to + self.full.1 * to / 2.0);
        self.offset_for(to, centre)
    }

    /// The offset laying the photo's centre at `centre`, in the stage's pixels, at scale `s`.
    fn offset_for(&self, s: f64, centre: (f64, f64)) -> (f64, f64) {
        let (rx, ry, rw, rh) = self.region(self.melted(s));
        (centre.0 - (rx + rw / 2.0), centre.1 - (ry + rh / 2.0))
    }

    /// The photo's point at the stage's centre under `v`, in fractions from its top left.
    pub(super) fn centred(&self, v: &Viewport) -> (f64, f64) {
        let (x, y, w, h) = self.image(v);
        let (sw, sh) = self.stage.size;
        ((sw / 2.0 - x) / w.max(1e-9), (sh / 2.0 - y) / h.max(1e-9))
    }

    /// The view that lays the photo's point `cx`, `cy` at the stage's centre at scale `s`, fitted when `s` is none.
    pub(super) fn at(&self, s: Option<f64>, (cx, cy): (f64, f64)) -> Viewport {
        let to = s.unwrap_or_else(|| self.fit());
        let (w, h) = self.stage.size;
        let offset = self.offset_for(to, (w / 2.0 - (cx - 0.5) * self.full.0 * to, h / 2.0 - (cy - 0.5) * self.full.1 * to));
        Viewport { scale: s, offset }
    }

    /// The lawful view `v` comes to rest at: no smaller than fitted, no deeper than its stop, every edge covered.
    pub(super) fn rest(&self, v: &Viewport) -> Viewport {
        let (fit, s) = (self.fit(), self.scale(v));
        let mut rest = if s <= fit { Viewport { scale: None, offset: v.offset } } else { Viewport { scale: Some(s.min(hand::most(fit))), offset: v.offset } };
        self.clamp(&mut rest);
        rest
    }

    /// `v` at the scale `wanted`, the photo's point under `around`, in the stage's pixels, held there as far as a pan
    /// reaches.
    pub(super) fn zoom_to(&self, v: &mut Viewport, wanted: f64, around: (f64, f64)) {
        let (from, to) = (self.scale(v), wanted.clamp(viewport::RANGE.0, viewport::RANGE.1));
        if to == from || self.full.0 <= 0.0 {
            return;
        }
        let (x, y, ..) = self.image(v);
        let held = ((around.0 - x) / from, (around.1 - y) / from);
        v.scale = Some(to);
        let (corner, size) = ((around.0 - held.0 * to, around.1 - held.1 * to), (self.full.0 * to, self.full.1 * to));
        self.centre(v, (corner.0 + size.0 / 2.0, corner.1 + size.1 / 2.0));
    }

    /// `v` laying the photo's centre at `centre`, in the stage's pixels, as far as a pan reaches.
    pub(super) fn centre(&self, v: &mut Viewport, centre: (f64, f64)) {
        let (rx, ry, rw, rh) = self.region(self.melted(self.scale(v)));
        v.offset = (centre.0 - (rx + rw / 2.0), centre.1 - (ry + rh / 2.0));
        self.clamp(v);
    }

    /// What of a surface of `canvas` pixels the photo is rendered over at `v`: the stage while it lies within it, as
    /// fitted, else the whole surface, so a zoomed photo lies under the bands.
    pub(super) fn drawn(&self, v: &Viewport, canvas: (f64, f64)) -> Stage {
        let (x, y, w, h) = self.image(v);
        let (sw, sh) = self.stage.size;
        // Half a pixel past the stage's edge is still within it: a fitted photo meets its edges to the rounding.
        let within = x >= -0.5 && y >= -0.5 && x + w <= sw + 0.5 && y + h <= sh + 0.5;
        if within { self.stage } else { Stage { at: (0.0, 0.0), size: canvas } }
    }

    /// The engine's view over `over`, a rectangle of the surface, laying the photo where `v` does.
    pub(super) fn engine(&self, v: &Viewport, over: Stage) -> Viewport {
        let (x, y, w, h) = self.image(v);
        let (x, y) = (x + self.stage.at.0 - over.at.0, y + self.stage.at.1 - over.at.1);
        let (ow, oh) = over.size;
        Viewport { scale: Some(self.scale(v)), offset: (x + w / 2.0 - ow / 2.0, y + h / 2.0 - oh / 2.0) }
    }
}

/// The rectangle `x`, `y`, `w`, `h` of a surface of `size` pixels as the blit's clip-space corners.
pub(super) fn corners((x, y, w, h): (f64, f64, f64, f64), size: (f64, f64)) -> [f32; 4] {
    let (sw, sh) = (size.0.max(1.0), size.1.max(1.0));
    [(x / sw * 2.0 - 1.0) as f32, (1.0 - y / sh * 2.0) as f32, ((x + w) / sw * 2.0 - 1.0) as f32, (1.0 - (y + h) / sh * 2.0) as f32]
}
