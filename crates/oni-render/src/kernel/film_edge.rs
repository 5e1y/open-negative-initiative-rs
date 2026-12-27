//! The film round a digital photo and the holder it is scanned in: its margin of bare film, the perforations its holder
//! cuts, and the white past it. Drawn in millimetres of a 135 frame, `along` the film then `across` it, from the photo's centre.

use super::*;

/// A perforation's half sides along and across the film, its corners' radius, and the way from one to the next (ISO 1007, KS).
const HOLE: V2 = [0.99, 1.4];
const HOLE_CORNER: f32 = 0.51;
const PITCH: f32 = 4.75;
/// The film between the photo and its perforations.
const TO_HOLE: f32 = 0.5;
/// The film the holder leaves past the photo, along it and across, where it cuts the perforations a fifth in.
pub const HELD: V2 = [0.86, 0.74];
/// How far from the photo's edge, inside it, nothing of the film is drawn.
const CLEAR: f32 = 0.4;

/// The photo in its film, its holder, or both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilmEdge {
    /// The photo's rectangle, in the render's pixels: its corner, then its size.
    pub photo: [i32; 4],
    pub film: bool,
    pub white: bool,
    /// A silver film's edge holds no colour.
    pub silver: bool,
    /// The print's own black, which its bare film never lies under.
    pub black: V3,
    /// The photo's own arrangement: where its perforations fall, how its holder lies, its grain.
    pub seed: [u32; 2],
}

/// A word's uniform on −1…1.
fn even(w: u32) -> f32 {
    (w >> 8) as f32 / 8_388_607.5 - 1.0
}

fn hash(v: [u32; 4]) -> [u32; 4] {
    super::grain::hash(v)
}

impl FilmEdge {
    /// A pixel's count to a millimetre of the film, whose frame is 24 across.
    pub fn per_mm(&self) -> f32 {
        self.photo[2].min(self.photo[3]) as f32 / 24.0
    }

    pub fn head(&self) -> [u32; 4] {
        [self.seed[0], self.seed[1], u32::from(self.film) | u32::from(self.white) << 1 | u32::from(!self.silver) << 2, 0]
    }

    pub fn rows(&self) -> Vec<V4> {
        let [x, y, w, h] = self.photo.map(|v| v as f32);
        let k = self.per_mm();
        let upright = h > w;
        let half = if upright { [h / 2.0 / k, w / 2.0 / k] } else { [w / 2.0 / k, h / 2.0 / k] };
        // As many whole perforations as the film shown holds, centred on it, then moved within what they leave.
        let room = 2.0 * (half[0] + HELD[0]) - 2.0 * HOLE[0] - 0.7;
        let count = (room / PITCH).floor() + 1.0;
        let a = hash([self.seed[0], self.seed[1], 0, 91]).map(even);
        let b = hash([self.seed[0], self.seed[1], 1, 91]).map(even);
        let moved = a[0] * (room - (count - 1.0) * PITCH) / 2.0;
        let phase = if count % 2.0 == 0.0 { 0.5 } else { 0.0 };
        // Rec. 2020 light: the bare film of a colour negative scanned at home, a deep blue, its holes' green glow and warm rim.
        let (bare, glow, rim) = match self.silver {
            true => ([0.0027; 3], [0.02; 3], [0.88; 3]),
            false => ([0.0019, 0.0020, 0.0065], [0.0208, 0.0465, 0.0152], [0.863, 0.912, 0.650]),
        };
        vec![
            [x + w / 2.0, y + h / 2.0, k, f32::from(u8::from(upright))],
            [half[0], half[1], moved, phase],
            // Each side of the holder lies a little off the film's line.
            [a[1] * 0.05, a[2] * 0.05, a[3] * 0.05, b[0] * 0.05],
            v3(map(bare, |c, v| v + self.black[c]), 0.0),
            v3(glow, 0.0),
            v3(rim, 0.0),
        ]
    }
}

/// What a pixel reads of the uniform.
struct Laid {
    seed: [u32; 2],
    film: bool,
    white: bool,
    chroma: f32,
    rows: Vec<V4>,
}

/// A line's slow, even draw at `t`, −1 to 1, the line named by `line`.
fn wander(t: f32, line: u32, k: &Laid) -> f32 {
    let i = t.floor();
    let f = smoothstep(0.0, 1.0, t - i);
    let at = |i: i32| even(hash([i as u32, line, k.seed[0], k.seed[1]])[0]);
    mix(at(i as i32), at(i as i32 + 1), f)
}

/// The film's own grain at `q` cells, a normal's worth on each layer.
fn specks(q: V2, k: &Laid) -> V3 {
    let i = q.map(f32::floor);
    let f = [q[0] - i[0], q[1] - i[1]];
    let at = |x: i32, y: i32| {
        let h = hash([(i[0] as i32 + x) as u32, (i[1] as i32 + y) as u32, k.seed[0], k.seed[1].wrapping_add(7)]);
        [even(h[0]), even(h[1]), even(h[2])]
    };
    let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
    map(a, |n, _| 2.4 * mix(mix(a[n], b[n], f[0]), mix(c[n], d[n], f[0]), f[1]))
}

/// A signed distance to a box of half sides `half` round its corners by `r`, negative inside.
fn rounded(at: V2, half: V2, r: f32) -> f32 {
    let q = [at[0].abs() - half[0] + r, at[1].abs() - half[1] + r];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - r
}

/// 1 well inside a distance, 0 well out of it, over `soft` either side.
fn within(d: f32, soft: f32) -> f32 {
    1.0 - smoothstep(-soft, soft, d)
}

/// One pixel at `p`, the photo's own there, or its nearest, being `s`.
fn pixel(s: V4, p: [i32; 2], k: &Laid) -> V4 {
    let [centre, frame, lie, bare, glow, rim] = [k.rows[0], k.rows[1], k.rows[2], k.rows[3], k.rows[4], k.rows[5]];
    let from = [(p[0] as f32 + 0.5 - centre[0]) / centre[2], (p[1] as f32 + 0.5 - centre[1]) / centre[2]];
    let m = if centre[3] > 0.5 { [from[1], from[0]] } else { from };
    if m[0].abs() < frame[0] - CLEAR && m[1].abs() < frame[1] - CLEAR {
        return s;
    }
    let px = 1.0 / centre[2];
    let (mut out, mut hole, mut turn) = (rgb(s), 1.0e3, 0.0);
    if k.film {
        // The camera's gate, soft and a little uneven, on the photo's own first pixels.
        let uneven = 0.010 * wander(m[0] * 0.6 + m[1] * 0.8, 1, k) + 0.006 * wander((m[0] - m[1]) * 5.0, 2, k);
        let gate = within(rounded(m, [frame[0] - 0.05, frame[1] - 0.05], 0.22) + uneven, (0.6 * px).max(0.045));
        // Grains finer than a pixel average in it.
        let cell = px.max(0.014);
        let grain = map(specks([m[0] / cell, m[1] / cell], k), |_, v| v * 0.014 / cell);
        let u = (m[0] - frame[2]) / PITCH + frame[3];
        turn = (u - (u + 0.5).floor()) * PITCH;
        hole = rounded([turn, m[1].abs() - (frame[1] + TO_HOLE + HOLE[1])], HOLE, HOLE_CORNER);
        let open = within(hole, (0.6 * px).max(0.01));
        // The hole's cut edge bends the light: a bright line on it, and a glow on the film beside.
        let width = (0.5 * px).max(0.012);
        let line = (-((hole - 0.012) / width).powi(2)).exp() * 0.012 / width * (0.62 + 0.38 * wander(m[0] * 1.1 + m[1] * 1.9, 3, k));
        let lit = if hole > 0.0 { (-hole / 0.04).exp() * (0.7 + 0.5 * wander(m[0] * 1.7 + m[1] * 2.3, 4, k)) } else { 0.0 };
        let warm = k.chroma * wander(m[0] * 0.8 - m[1], 5, k);
        let deviation = [1.05, 0.95, 0.75];
        let tint = [1.0 + 0.12 * warm, 1.0, 1.0 - 0.2 * warm];
        let film = map(rgb(bare), |c, v| {
            let g = if k.chroma > 0.5 { grain[c] * deviation[c] } else { grain[0] };
            let held = (v * (g - 0.35 * 0.014 / cell).exp() + glow[c] * lit * (0.9 * g).exp()) * (1.0 - open);
            held + rim[c] * line * tint[c]
        });
        out = map(film, |c, v| mix(v, out[c], gate));
    }
    if k.white {
        let held = if k.film { [frame[0] + HELD[0], frame[1] + HELD[1]] } else { [frame[0] - 0.04, frame[1] - 0.04] };
        let (top, left) = (m[1] < 0.0, m[0] < 0.0);
        // The holder's corners close in on the film's ends, and lie further off it, out of focus.
        let corner = if k.film { ((m[0].abs() - (frame[0] - 0.29)) / 1.15).max(0.0) } else { 0.0 };
        let across = m[1].abs() - held[1] + (if top { lie[0] } else { lie[1] }) * m[0] / frame[0]
            + 0.020 * wander(m[0] * 0.45, if top { 6 } else { 7 }, k)
            + 0.006 * wander(m[0] * 4.0, if top { 8 } else { 9 }, k)
            + corner * if top { 0.05 } else { 0.11 };
        let along = m[0].abs() - held[0] + (if left { lie[2] } else { lie[3] }) * m[1] / frame[1] + 0.02 * wander(m[1] * 0.5, if left { 10 } else { 11 }, k);
        let soft_across = (0.7 * px).max(0.022 + 0.05 * corner * corner);
        let soft_along = (0.7 * px).max(if k.film { 0.075 } else { 0.05 });
        // Blue whitens first over the film and red over a hole, as the holder's blurred edge parts them.
        let over = k.chroma * if k.film { within(hole, 0.02) } else { 0.0 };
        let cut = |c: usize| {
            let fringe = k.chroma * [0.003, 0.002, -0.008][c] * (1.0 - over) + over * [-0.007, 0.002, 0.003][c];
            let side = k.chroma * [0.006, 0.007, -0.014][c];
            within(across - fringe, soft_across) * within(along - side, soft_along)
        };
        out = map(out, |c, v| 1.0 + (v - 1.0) * cut(c));
        // The hole's cut edge runs on over the white, a hair fading out.
        if k.film && across > 0.0 && turn.abs() > 0.6 {
            let width = (0.45 * px).max(0.009);
            let hair = (-((hole - 0.004) / width).powi(2)).exp() * 0.009 / width * (1.0 - smoothstep(0.0, 0.16, across));
            out = map(out, |_, v| v * (1.0 - 0.85 * hair));
        }
    }
    with_alpha(out, 1.0)
}

/// The photo `input` in its film and its holder, over `out`'s rectangle: its corner, then its size.
pub fn film_edge(input: &Grid, out: [i32; 4], k: &FilmEdge) -> Grid {
    let laid = Laid { seed: k.seed, film: k.film, white: k.white, chroma: if k.silver { 0.0 } else { 1.0 }, rows: k.rows() };
    Grid::generated(out[0], out[1], out[2] as usize, out[3] as usize, |p| pixel(input.load(p), p, &laid))
}
