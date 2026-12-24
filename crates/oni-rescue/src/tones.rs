//! Moves of a picture's shares, 0 its black and 1 its white: its lightness, its colour, its grain, its relief.

use crate::math::{between, blurred, boxed, median, read, Plane};

pub type Shares = Plane<[f32; 3]>;

/// Each layer's part in the lightness.
pub const LIGHT: [f32; 3] = [0.30, 0.50, 0.20];

pub fn light(v: [f32; 3]) -> f32 {
    v[0] * LIGHT[0] + v[1] * LIGHT[1] + v[2] * LIGHT[2]
}

pub fn lightness(u: &Shares) -> Plane<f32> {
    u.map(light)
}

/// A blur of one plane.
pub fn calm(y: &Plane<f32>, sigma: f32) -> Plane<f32> {
    blurred(&y.map(|v| [v]), sigma).map(|v| v[0])
}

fn odds(v: f32) -> f32 {
    (v / (1.0 - v)).ln()
}

/// What moves the median of `y` onto `target` with both ends held: a gain on the odds.
pub fn centred(y: &Plane<f32>, target: f32) -> impl Fn(f32) -> f32 + use<> {
    let gain = (odds(target) - odds(median(y.sampled(1)).clamp(0.02, 0.98))).clamp(-3.0, 3.0).exp();
    move |v| if v > 0.0 && v < 1.0 { v * gain / (v * gain + 1.0 - v) } else { v }
}

/// The contrast `k` about the share the recipes lay a picture's middle on.
pub fn contrasted(v: f32, k: f32) -> f32 {
    if v <= 0.0 || v >= 1.0 {
        return v;
    }
    let middle = odds(0.3);
    1.0 / (1.0 + (-(middle + k * (odds(v.clamp(1e-4, 1.0 - 1e-4)) - middle))).exp())
}

/// The lightnesses a colour is told apart at.
const STEPS: usize = 12;

/// The colour apart from the lightness, `force` of it the mean of the pixels as light within `reach` of the long side, so
/// it never runs over an edge; what is left keeps `kept` of its strength.
pub fn coloured(u: &Shares, force: f32, reach: f32, kept: f32) -> Shares {
    let y = lightness(u);
    let seen = calm(&y, 1.5);
    let cell = u.long() as f32 * reach;
    let (w, h) = ((u.w as f32 / cell) as usize + 2, (u.h as f32 / cell) as usize + 2);
    let mut grid: Vec<Plane<[f32; 4]>> = (0..STEPS).map(|_| Plane { w, h, seen: [0, 0, w, h], v: vec![[0.0; 4]; w * h] }).collect();
    let level = |v: f32| v.clamp(0.0, 1.0) * (STEPS - 1) as f32;
    for (i, v) in u.v.iter().enumerate() {
        let (x, down) = ((i % u.w) as f32 / cell, (i / u.w) as f32 / cell);
        let o = &mut grid[level(seen.v[i]).round() as usize].v[down.round() as usize * w + x.round() as usize];
        (0..3).for_each(|c| o[c] += v[c] - y.v[i]);
        o[3] += 1.0;
    }
    let flat: Vec<_> = grid.iter().map(|g| blurred(g, 1.0)).collect();
    // Across the lightnesses, 0.8 of a step wide.
    let part = |a: usize, b: usize| (-0.5 * (a.abs_diff(b) as f32 / 0.8).powi(2)).exp();
    let mixed = |k: usize| {
        let mut o = grid[k].map(|_| [0.0f32; 4]);
        for (j, g) in flat.iter().enumerate() {
            o.v.iter_mut().zip(&g.v).for_each(|(o, v)| (0..4).for_each(|c| o[c] += part(j, k) * v[c]));
        }
        o.map(|v| [0, 1, 2].map(|c| v[c] / v[3].max(1e-6)))
    };
    let means: Vec<_> = (0..STEPS).map(mixed).collect();
    let one = |(i, v): (usize, &[f32; 3])| {
        let (x, down) = ((i % u.w) as f32 / cell, (i / u.w) as f32 / cell);
        let (a, b, t) = between(level(seen.v[i]), STEPS);
        let (a, b) = (read(&means[a], x, down), read(&means[b], x, down));
        let y = y.v[i];
        std::array::from_fn(|c| y + ((v[c] - y) * (1.0 - force) + (a[c] + (b[c] - a[c]) * t) * force) * kept)
    };
    u.of(u.v.iter().enumerate().map(one).collect())
}

/// The grain's own deviation, read off the finest differences, which an edge hardly moves.
pub fn grain(y: &Plane<f32>) -> f32 {
    let [x0, y0, x1, y1] = y.seen;
    let at = |x: usize, r: usize| y.v[r * y.w + x];
    let fine = |x: usize, r: usize| {
        let sides = at(x, r - 1) + at(x, r + 1) + at(x - 1, r) + at(x + 1, r);
        let corners = at(x - 1, r - 1) + at(x + 1, r + 1) + at(x + 1, r - 1) + at(x - 1, r + 1);
        (4.0 * at(x, r) - 2.0 * sides + corners).abs()
    };
    // 0.6745 is a normal law's median deviation, 6 the filter's own gain on white noise.
    median((y0.max(1)..y1.min(y.h - 1)).step_by(2).flat_map(|r| (x0.max(1)..x1.min(y.w - 1)).step_by(2).map(move |x| fine(x, r)))) / 0.6745 / 6.0
}

/// `y` flattened over `reach` pixels where it moves less than `under`, its edges kept: a guided filter on itself.
pub fn guided(y: &Plane<f32>, reach: usize, under: f32) -> Plane<f32> {
    let lines = boxed(&y.map(|v| [v, v * v]), reach).map(|[m, s]| {
        let moves = (s - m * m).max(0.0);
        let slope = moves / (moves + under);
        [slope, m - slope * m]
    });
    boxed(&lines, reach).with(y, |[slope, foot], v| slope * v + foot)
}

/// The grain calmed by `k` where nothing stands above it, close by, then wider.
pub fn smooth(y: &Plane<f32>, k: f32) -> Plane<f32> {
    let grain = k * grain(y);
    guided(&guided(y, 2, (1.2 * grain).powi(2)), 6, (0.72 * grain).powi(2))
}

/// The colour laid by `force` over `reach`, the grain calmed by `k`.
pub fn cleaned(u: &Shares, k: f32, (force, reach, kept): (f32, f32, f32)) -> Shares {
    let u = coloured(u, force, reach, kept);
    let y = lightness(&u);
    let moved = smooth(&y, k).with(&y, |a, b| a - b);
    u.with(&moved, |v, m| v.map(|v| v + m))
}

/// The shares a place's own curve is drawn on.
const BINS: usize = 64;

/// Each place of `y` equalised for itself by `force`, `tiles` of them along the picture's long side, no curve steeper than
/// `limit`.
pub fn equalised(y: &Plane<f32>, force: f32, tiles: usize, limit: f32) -> Plane<f32> {
    let [x0, y0, x1, y1] = y.seen;
    let (wide, high) = (x1 - x0, y1 - y0);
    let side = wide.max(high) as f32 / tiles as f32;
    let count = |n: usize| ((n as f32 / side).round() as usize).max(2);
    let (w, h) = (count(wide), count(high));
    let bin = |v: f32| v.clamp(0.0, 1.0) * (BINS - 1) as f32;
    let curve = |i: usize| {
        let (x, r) = (i % w, i / w);
        let mut seen = [0.0f32; BINS];
        for line in y.v[(y0 + r * high / h) * y.w..(y0 + (r + 1) * high / h) * y.w].chunks_exact(y.w) {
            line[x0 + x * wide / w..x0 + (x + 1) * wide / w].iter().for_each(|v| seen[bin(*v) as usize] += 1.0);
        }
        let all: f32 = seen.iter().sum::<f32>().max(1.0);
        let held = seen.map(|n| (n / all).min(limit / BINS as f32));
        let spare = (1.0 - held.iter().sum::<f32>()) / BINS as f32;
        let mut sum = 0.0;
        held.map(|n| {
            sum += n + spare;
            sum - (n + spare) / 2.0
        })
    };
    let curves: Vec<[f32; BINS]> = (0..w * h).map(curve).collect();
    let one = |(i, v): (usize, &f32)| {
        let on = |at: usize, from: usize, long: usize, n: usize| between((at as f32 + 0.5 - from as f32) / long as f32 * n as f32 - 0.5, n);
        let ((ax, bx, tx), (ay, by, ty), (a, b, t)) = (on(i % y.w, x0, wide, w), on(i / y.w, y0, high, h), between(bin(*v), BINS));
        let read = |x: usize, y: usize| {
            let k = &curves[y * w + x];
            k[a] + (k[b] - k[a]) * t
        };
        let (top, bottom) = (read(ax, ay) + (read(bx, ay) - read(ax, ay)) * tx, read(ax, by) + (read(bx, by) - read(ax, by)) * tx);
        v * (1.0 - force) + (top + (bottom - top) * ty) * force
    };
    y.of(y.v.iter().enumerate().map(one).collect())
}
