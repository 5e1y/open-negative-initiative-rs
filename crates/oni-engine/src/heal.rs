//! A dust correction's patch, copied from the place on the frame whose
//! surroundings match the stroke's best, its tone matched by a gain on each channel. The search
//! runs in a frame whose y rises; rectangles come in and go out y down.

use oni_pipeline::corrections::{self, Area};
use oni_settings::frame::Correction;

mod awaited;
mod cost;
mod ensure;
pub use ensure::{Made, ensure, ensure_reduced, pending, pending_reduced};
use awaited::lowest;
use cost::{Candidate, Costs};

/// A region of the framed frame read back to the CPU: its rectangle in the frame, y down, and its pixels.
pub struct Region {
    pub x: i64,
    pub y: i64,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
    /// The framed frame's own size; its height turns a row down into Core Image's y up.
    pub frame_width: f64,
    pub frame_height: f64,
    /// The pixels under the strokes of the search's own gesture still awaiting their patch, dust like its own: never
    /// matched on, measured or copied. Empty while none awaits.
    pub awaited: Vec<bool>,
}

impl Region {
    /// The pixel whose centre-anchored square holds `(x, y)`, y up, edge-clamped inside the region;
    /// past the frame it is clear, as Core Image reads an image beyond its extent.
    fn texel(&self, col: i64, row_up: i64) -> [f32; 4] {
        if col < 0 || row_up < 0 || col as f64 >= self.frame_width || row_up as f64 >= self.frame_height {
            return [0.0; 4];
        }
        let row_down = self.frame_height as i64 - 1 - row_up;
        let c = (col - self.x).clamp(0, self.width as i64 - 1) as usize;
        let r = (row_down - self.y).clamp(0, self.height as i64 - 1) as usize;
        self.pixels[r * self.width + c]
    }

    /// `coreimage::sample`: bilinear, texel centres on the half pixel.
    fn sample(&self, x: f64, y: f64) -> [f32; 3] {
        let (u, v) = (x - 0.5, y - 0.5);
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = ((u - x0) as f32, (v - y0) as f32);
        let (x0, y0) = (x0 as i64, y0 as i64);
        // The four taps inside the region, itself inside the frame, are read with no clamp: the
        // search's hot path.
        let (col, top) = (x0 - self.x, self.frame_height as i64 - 2 - y0 - self.y);
        let (a, b, c, d) = if col >= 0 && top >= 0 && ((col + 1) as usize) < self.width && ((top + 1) as usize) < self.height {
            let i = top as usize * self.width + col as usize;
            (self.pixels[i + self.width], self.pixels[i + self.width + 1], self.pixels[i], self.pixels[i + 1])
        } else {
            (self.texel(x0, y0), self.texel(x0 + 1, y0), self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1))
        };
        std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }

    /// `CIAreaAverage`'s sum and count over a rectangle, y up, of the pixels `kept` keeps: those whose centres fall inside
    /// it and inside the frame, none awaiting a patch, so a ring past the edge reads the frame's part alone.
    fn summed(&self, r: Rect, kept: impl Fn(f64, f64) -> bool) -> ([f64; 3], f64) {
        let r = r.intersection(Rect { x: 0.0, y: 0.0, w: self.frame_width, h: self.frame_height });
        let (x0, x1) = ((r.x - 0.5).ceil() as i64, (r.x + r.w - 0.5).floor() as i64);
        let (y0, y1) = ((r.y - 0.5).ceil() as i64, (r.y + r.h - 0.5).floor() as i64);
        let (mut sum, mut n) = ([0.0f64; 3], 0.0f64);
        for row in y0..=y1 {
            for col in x0..=x1 {
                if self.awaits(col, row) || !kept(col as f64 + 0.5, row as f64 + 0.5) {
                    continue;
                }
                let p = self.texel(col, row);
                for k in 0..3 {
                    sum[k] += f64::from(p[k]);
                }
                n += 1.0;
            }
        }
        (sum, n)
    }
}

/// A rectangle in Core Image's frame, y up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn up(a: Area, height: f64) -> Rect {
        Rect { x: a[0], y: height - a[1] - a[3], w: a[2], h: a[3] }
    }

    fn intersection(self, o: Rect) -> Rect {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        Rect { x: x0, y: y0, w: (x1 - x0).max(0.0), h: (y1 - y0).max(0.0) }
    }
}

/// The frame's extent and the correction's places in it, y up.
struct Frame {
    extent: Rect,
    tile: Rect,
    centre: (f64, f64),
    hole: Rect,
}

fn frame(c: &Correction, width: f64, height: f64, at: f64) -> Option<Frame> {
    let extent = [0.0, 0.0, width, height];
    let tile = Rect::up(corrections::context_on(c, extent, at), height);
    let hole = Rect::up(corrections::stroke_bounding_rect(c, extent)?, height);
    let xs = c.stroke.iter().map(|p| p.x * width);
    let ys = c.stroke.iter().map(|p| (1.0 - p.y) * height);
    let (x0, x1) = xs.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let (y0, y1) = ys.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    Some(Frame { extent: Rect { x: 0.0, y: 0.0, w: width, h: height }, tile, centre: ((x0 + x1) / 2.0, (y0 + y1) / 2.0), hole })
}

/// The largest half-extent keeping `centre ± half` inside the extent.
fn edge_clamped_half(desired: (f64, f64), centre: (f64, f64), e: Rect) -> (f64, f64) {
    let hw = (centre.0 - e.x).min(e.x + e.w - centre.0).max(0.0);
    let hh = (centre.1 - e.y).min(e.y + e.h - centre.1).max(0.0);
    (desired.0.min(hw), desired.1.min(hh))
}

/// `contextRing`: the template the search matches, three holes wide.
fn context_ring(centre: (f64, f64), hole: Rect, e: Rect) -> Rect {
    let desired = (hole.w.max(hole.h) * 3.0).min(e.w.min(e.h));
    let half = edge_clamped_half((desired / 2.0, desired / 2.0), centre, e);
    let side = half.0.min(half.1) * 2.0;
    Rect { x: centre.0 - side / 2.0, y: centre.1 - side / 2.0, w: side, h: side }
}

/// The two passes' grids: the coarse ring, radius and step about the stroke, the fine about its best.
struct Plan {
    half: (f64, f64),
    min_radius: f64,
    coarse_radius: f64,
    coarse_size: usize,
    fine_half: (f64, f64),
    fine_n: usize,
    fine_radius: f64,
    fine_size: usize,
}

const COARSE_STEP: f64 = 8.0;
const COARSE_N: usize = 8;

impl Plan {
    fn of(f: &Frame) -> Plan {
        let ring = context_ring(f.centre, f.hole, f.extent);
        let half = (ring.w / 2.0, ring.h / 2.0);
        let min_radius = half.0.max(half.1) * 1.2;
        let coarse_radius = (f.tile.w.max(f.tile.h) * 1.6).max(min_radius * 1.5);
        let fine_half = edge_clamped_half((30f64.max(f.hole.w * 0.75), 30f64.max(f.hole.h * 0.75)), f.centre, f.extent);
        let fine_radius = half.0.max(half.1) / COARSE_N as f64 * 2.0 + COARSE_STEP;
        Plan {
            half,
            min_radius,
            coarse_radius,
            coarse_size: (coarse_radius * 2.0 / COARSE_STEP).round() as usize + 1,
            fine_half,
            fine_n: ((fine_half.0.max(fine_half.1) / 1.25).ceil() as usize).clamp(24, 64),
            fine_radius,
            fine_size: (fine_radius * 2.0).round() as usize + 1,
        }
    }

    /// The farthest a candidate's offset goes on either axis: the coarse grid's last cell, the
    /// fine grid's about it, and a pixel for the parabola's half and the rounding's.
    fn farthest(&self) -> f64 {
        let coarse = (self.coarse_size as f64 - 0.5) * COARSE_STEP - self.coarse_radius;
        coarse.max(self.coarse_radius - 0.5 * COARSE_STEP) + (self.fine_size as f64 - 0.5) - self.fine_radius + 1.0
    }
}

/// The offset, and whether the search found no match and fell back on the tile beside itself.
fn search(src: &Region, c: &Correction, width: f64, height: f64, at: f64) -> ((f64, f64), bool) {
    let Some(f) = frame(c, width, height, at) else { return (fallback(&frame_without_stroke(c, width, height)), true) };
    let Plan { half, min_radius, coarse_radius, coarse_size, fine_half, fine_n, fine_radius, fine_size } = Plan::of(&f);
    let costs = Costs::of(src);
    let coarse = costs.map(&f, half, (-coarse_radius, -coarse_radius), COARSE_STEP, COARSE_N, coarse_size, min_radius);
    let Some(best_coarse) = lowest(&coarse, src, c).map(|i| coarse[i]) else { return (fallback(&f), true) };

    let fine_min = fine_half.0.max(fine_half.1) * 1.2;
    let origin = (best_coarse.offset.0 - fine_radius, best_coarse.offset.1 - fine_radius);
    let fine = costs.map(&f, fine_half, origin, 1.0, fine_n, fine_size, fine_min);
    let Some(at) = lowest(&fine, src, c) else { return ((best_coarse.offset.0.round(), best_coarse.offset.1.round()), false) };

    let mut best = fine[at].offset;
    let (row, col) = (at / fine_size, at % fine_size);
    if row > 0 && row < fine_size - 1 && col > 0 && col < fine_size - 1 {
        let centre_cost = fine[at].cost;
        let refine = |minus: Candidate, plus: Candidate, current: f64, axis: fn((f64, f64)) -> f64| {
            let denom = minus.cost - 2.0 * centre_cost + plus.cost;
            if !(denom > 0.0 && minus.cost.is_finite() && plus.cost.is_finite()) {
                return current;
            }
            let delta = (0.5 * (minus.cost - plus.cost) / denom).clamp(-0.5, 0.5);
            current + f64::from(delta) * (axis(plus.offset) - axis(minus.offset)) / 2.0
        };
        best.0 = refine(fine[row * fine_size + col - 1], fine[row * fine_size + col + 1], best.0, |o| o.0);
        best.1 = refine(fine[(row - 1) * fine_size + col], fine[(row + 1) * fine_size + col], best.1, |o| o.1);
    }
    ((best.0.round(), best.1.round()), false)
}

fn frame_without_stroke(c: &Correction, width: f64, height: f64) -> Frame {
    let tile = Rect::up(corrections::context_rect(c, [0.0, 0.0, width, height]), height);
    Frame { extent: Rect { x: 0.0, y: 0.0, w: width, h: height }, tile, centre: (0.0, 0.0), hole: tile }
}

/// The tile beside itself, the side with room: what the search falls back to.
fn fallback(f: &Frame) -> (f64, f64) {
    if f.tile.x + 2.0 * f.tile.w > f.extent.x + f.extent.w { (-f.tile.w, 0.0) } else { (f.tile.w, 0.0) }
}

/// `maskedMeanColor`: a rectangle's mean less the hole's pixels, counted as read, unless the hole fills it.
fn masked_mean(src: &Region, r: Rect, hole: Rect) -> Option<[f32; 3]> {
    let outside = |x: f64, y: f64| x < hole.x || x >= hole.x + hole.w || y < hole.y || y >= hole.y + hole.h;
    let ((all, n), (rest, m)) = (src.summed(r, |_, _| true), src.summed(r, outside));
    let (sum, count) = if m <= n * 0.3 { (all, n) } else { (rest, m) };
    (count > 0.0).then(|| sum.map(|s| (s / count) as f32))
}

/// The gain each channel of the copy takes to meet its ground: the band's mean over the source band's, the hole and its
/// counterpart left out of each. Light on a scan is a product: a gain keeps the copy's grain and edges as sharp as its source.
fn gain(src: &Region, band: Rect, source: Rect, hole: Rect) -> [f32; 3] {
    let twin = Rect { x: hole.x + source.x - band.x, y: hole.y + source.y - band.y, ..hole };
    match (masked_mean(src, band, hole), masked_mean(src, source, twin)) {
        (Some(d), Some(s)) => std::array::from_fn(|k| if s[k] > 0.0 { d[k] / s[k] } else { 1.0 }),
        _ => [1.0; 3],
    }
}

/// The patch: its rectangle on the frame, y down as the pipeline places it, and its pixels row by
/// row from the top, copied from `offset` away and gained to its ground's tone.
pub struct Patch {
    pub rect: Area,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 4]>,
    /// Where the copy was taken, as a fraction of the frame's extent, y down.
    pub offset: (f64, f64),
    /// No match was found: the patch is the plain tile beside the stroke.
    pub fallback: bool,
}

/// `CorrectionRenderer.generate` on a frame `width` × `height` whose region `src` holds the search
/// window and the patch's source, the framed frame with this correction left out.
pub fn generate(src: &Region, c: &Correction, width: f64, height: f64) -> Patch {
    generate_on(src, c, width, height, 1.0)
}

/// `generate` on the scan reduced to `at`, whose pixels `c` counts: the search reaches as far over the image.
pub(crate) fn generate_on(src: &Region, c: &Correction, width: f64, height: f64, at: f64) -> Patch {
    let (offset, fallback) = search(src, c, width, height, at);
    copied(src, c, (width, height), offset, fallback)
}

/// The patch copied from `(dx, dy)` away, y up, on a frame of `width` × `height`.
fn copied(src: &Region, c: &Correction, (width, height): (f64, f64), (dx, dy): (f64, f64), fallback: bool) -> Patch {
    let rect = corrections::patch_rect(c, [0.0, 0.0, width, height]);
    // The tone is matched on the band the patch's feather shows about the hole, where its seam meets the ground.
    let band = Rect::up(rect, height);
    let gain = frame(c, width, height, 1.0).map_or([1.0; 3], |f| gain(src, band, Rect { x: band.x + dx, y: band.y + dy, ..band }, f.hole));
    let (w, h) = (rect[2] as usize, rect[3] as usize);
    let mut pixels = Vec::with_capacity(w * h);
    for row in 0..h {
        for col in 0..w {
            // The destination pixel's centre, y up, and the source pixel `offset` away.
            let x = rect[0] + col as f64 + 0.5;
            let y_up = height - (rect[1] + row as f64 + 0.5);
            let s = src.texel((x + dx - 0.5).floor() as i64, (y_up + dy - 0.5).floor() as i64);
            pixels.push([s[0] * gain[0], s[1] * gain[1], s[2] * gain[2], s[3]]);
        }
    }
    Patch { rect, width: w, height: h, pixels, offset: (dx / width, -dy / height), fallback }
}

/// The patch copied from `offset`, a fraction of the frame, y down, where a search on a reduced decode found its match.
pub(crate) fn copied_from(src: &Region, c: &Correction, width: f64, height: f64, offset: (f64, f64)) -> Patch {
    copied(src, c, (width, height), ((offset.0 * width).round(), (-offset.1 * height).round()), false)
}

/// The rectangle of the frame, y down, `copied_from` reads: the patch and the place it is copied from.
pub(crate) fn copy_window(c: &Correction, width: f64, height: f64, offset: (f64, f64)) -> Area {
    let to = corrections::patch_rect(c, [0.0, 0.0, width, height]);
    let (dx, dy) = ((offset.0 * width).round(), (offset.1 * height).round());
    let (x0, y0) = ((to[0] + dx.min(0.0)).max(0.0), (to[1] + dy.min(0.0)).max(0.0));
    let (x1, y1) = ((to[0] + to[2] + dx.max(0.0)).min(width), (to[1] + to[3] + dy.max(0.0)).min(height));
    [x0, y0, x1 - x0, y1 - y0]
}

/// The rectangle of the framed frame reduced to `at`, y down, a search for `c` reads: the farthest candidate's
/// rings, the patch's source and the bilinear taps' two pixels, inside the frame.
pub(crate) fn search_window(c: &Correction, width: f64, height: f64, at: f64) -> Area {
    let extent = [0.0, 0.0, width, height];
    let tile = corrections::context_on(c, extent, at);
    let (cx, cy, reach) = match frame(c, width, height, at) {
        Some(f) => {
            let p = Plan::of(&f);
            let (cx, cy) = (f.centre.0, height - f.centre.1);
            let r = corrections::patch_rect(c, extent);
            let patch = (cx - r[0]).max(r[0] + r[2] - cx).max(cy - r[1]).max(r[1] + r[3] - cy);
            (cx, cy, p.farthest() + p.half.0.max(p.half.1).max(p.fine_half.0).max(p.fine_half.1).max(patch) + 2.0)
        }
        None => (tile[0] + tile[2] / 2.0, tile[1] + tile[3] / 2.0, (tile[2].max(tile[3]) * 2.6) * 1.5 + 16.0),
    };
    let (x0, y0) = ((cx - reach).max(0.0).floor(), (cy - reach).max(0.0).floor());
    let (x1, y1) = ((cx + reach).min(width).ceil(), (cy + reach).min(height).ceil());
    [x0, y0, x1 - x0, y1 - y0]
}

/// The pending correction (indices in order) to heal next on a framed `width` × `height`: the newest, after
/// the earlier ones lying in its search window and theirs, earliest first, so each search holds them.
pub fn next(corrections: &[Correction], pending: &[usize], width: f64, height: f64, at: f64) -> Option<usize> {
    let &newest = pending.last()?;
    let extent = [0.0, 0.0, width, height];
    let meets = |a: Area, b: Area| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    let mut before = vec![false; corrections.len()];
    let mut asked = vec![newest];
    while let Some(k) = asked.pop() {
        let window = search_window(&corrections[k], width, height, at);
        for &j in pending.iter().take_while(|&&j| j < k) {
            if !before[j] && meets(corrections::patch_rect(&corrections[j], extent), window) {
                before[j] = true;
                asked.push(j);
            }
        }
    }
    pending.iter().copied().find(|&j| before[j]).or(Some(newest))
}

#[cfg(test)]
mod reduced_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tone_tests;
