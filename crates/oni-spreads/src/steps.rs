//! Readings of steps: the light moves the three layers together, each by its own slope, whatever its colour; the pair of
//! slopes most steps of the picture share is the film's.

use crate::math::{Complex, Fourier, Plane, blurred, made, median, spread};
use crate::{Picture, Ratios};

mod patches;
mod waves;

pub use patches::{Mosaic, pairs, thread};
pub use waves::{in_unison, slid};

/// The film's toe in green density, undone so a step reads as one of log exposure.
const TOE: f64 = 0.10;
/// The slopes a film may have, as log ratios: past them nothing was read.
const SLOPES: std::ops::Range<f64> = -0.75..0.60;
const SIDES: [usize; 2] = [0, 2];

/// The picture as every reading of steps takes it: the toe undone, each channel over its own spread.
pub struct Scene {
    pub w: usize,
    pub h: usize,
    /// Where the three layers stand clear of their toes.
    on: Vec<bool>,
    even: Plane<[f32; 3]>,
    /// Those pixels, thinned to some sixty thousand.
    few: Vec<[f64; 3]>,
    /// The spreads taken out of red and blue, against green's.
    own: Ratios,
}

/// How widely values stand, half their mean difference: a stray one weighs little.
fn spread_of(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len() as f64;
    v.iter().enumerate().map(|(i, a)| (2.0 * i as f64 - n + 1.0) * a).sum::<f64>() / n / (n - 1.0)
}

fn straight(d: f64, knee: f64) -> f64 {
    d + knee * (-(-d.max(0.2 * knee) / knee).exp_m1()).ln()
}

fn spreads(of: &[[f64; 3]]) -> [f64; 3] {
    [0, 1, 2].map(|c| spread_of(&mut of.iter().map(|p| p[c]).collect::<Vec<_>>()))
}

impl Scene {
    pub fn of(p: &Picture) -> Option<Scene> {
        // The toe follows each layer's slope, so both are found together.
        let mut slope = [1.0f64; 3];
        let seventh: Vec<[f64; 3]> = p.v.iter().step_by(7).map(|p| p.map(f64::from)).collect();
        for _ in 0..4 {
            let kept: Vec<[f64; 3]> = seventh
                .iter()
                .filter(|p| p[1] > 0.15 && p[0] > 0.07 * slope[0] && p[2] > 0.07 * slope[2])
                .map(|p| [0, 1, 2].map(|c| straight(p[c], TOE * slope[c])))
                .collect();
            if kept.len() < 300 {
                return None;
            }
            let l = spreads(&kept);
            slope = l.map(|v| (v / l[1]).clamp(0.5, 1.8));
        }
        let clear: Vec<bool> = p.v.iter().map(|p| p[1] > 0.15 && f64::from(p[0]) > 0.07 * slope[0] && f64::from(p[2]) > 0.07 * slope[2]).collect();
        let (w, h) = (p.w, p.h);
        let on: Vec<bool> = (0..w * h)
            .map(|i| {
                let (y, x) = (i / w, i % w);
                y > 0 && x > 0 && y + 1 < h && x + 1 < w && clear[i] && clear[i - 1] && clear[i + 1] && clear[i - w] && clear[i + w]
            })
            .collect();
        let count = on.iter().filter(|o| **o).count();
        if count as f64 <= 0.01 * (w * h) as f64 {
            return None;
        }
        let laid = |p: &[f32; 3]| [0, 1, 2].map(|c| straight(f64::from(p[c]), TOE * slope[c]));
        let few: Vec<[f64; 3]> = p.v.iter().zip(&on).filter(|(_, o)| **o).step_by((count / 60000).max(1)).map(|(p, _)| laid(p)).collect();
        let s = spreads(&few);
        if s.iter().any(|v| *v <= 0.0) {
            return None;
        }
        let few = few.into_iter().map(|p| [0, 1, 2].map(|c| p[c] / s[c])).collect();
        let even = Plane { w, h, v: made(&p.v, |p| { let p = laid(p); [0, 1, 2].map(|c| (p[c] / s[c]) as f32) }) };
        Some(Scene { w, h, on, even, few, own: SIDES.map(|c| (s[c] / s[1]).ln()) })
    }

    /// Slopes read on the even picture, those of the film's own densities; none past what a film may have.
    fn back(&self, read: Option<Ratios>) -> Option<Ratios> {
        let r = read?;
        let r = [r[0] + self.own[0], r[1] + self.own[1]];
        r.iter().all(|v| SLOPES.contains(v)).then_some(r)
    }

    /// The even picture blurred, its pixels clear of the toe alone, and where they are most of the blur.
    pub fn blurred(&self, sigma: f64) -> Soft {
        let v = self.even.v.iter().zip(&self.on).map(|(p, o)| if *o { [p[0], p[1], p[2], 1.0] } else { [0.0; 4] }).collect();
        let b = blurred(&Plane { w: self.w, h: self.h, v }, sigma, 3.0);
        let on = b.v.iter().map(|p| p[3] > 0.9).collect();
        Soft { v: Plane { w: self.w, h: self.h, v: b.v.iter().map(|p| [0, 1, 2].map(|c| p[c] / p[3].max(1e-3))).collect() }, on }
    }
}

pub struct Soft {
    v: Plane<[f32; 3]>,
    on: Vec<bool>,
}

impl Soft {
    /// The step from a pixel to the one `dy`, `dx` past it, where both are held.
    fn step(&self, y: usize, x: usize, dy: usize, dx: usize) -> Option<[f64; 3]> {
        let (a, b) = (y * self.v.w + x, (y + dy) * self.v.w + x + dx);
        (self.on[a] && self.on[b]).then(|| [0, 1, 2].map(|c| f64::from(self.v.v[b][c] - self.v.v[a][c])))
    }
}

fn smallest(d: &[f64; 3]) -> f64 {
    d.iter().fold(f64::INFINITY, |a, v| a.min(v.abs()))
}

fn length(d: &[f64; 3]) -> f64 {
    d.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// The pair of slopes the most steps share, a joint mode and no mean: `width` is how near a step must point to count,
/// `need` the fewest that may speak.
fn shared(steps: &[([f64; 3], f64)], width: f64, need: usize) -> Option<Ratios> {
    const BINS: usize = 100;
    const BIN: f64 = 0.025;
    let on: Vec<(f64, f64, f64)> = steps
        .iter()
        .filter_map(|(d, w)| {
            let d = if d[1] < 0.0 { d.map(|v| -v) } else { *d };
            (*w > 0.0 && d.iter().all(|v| *v > 1e-6)).then(|| ((d[0] / d[1]).ln(), (d[2] / d[1]).ln(), *w))
        })
        .collect();
    if on.len() < need {
        return None;
    }
    let mut bins = vec![[0.0f32; 1]; BINS * BINS];
    for (u, v, w) in &on {
        let (i, j) = ((u + 1.25) / BIN, (v + 1.25) / BIN);
        if (0.0..=100.0).contains(&i) && (0.0..=100.0).contains(&j) {
            bins[(i as usize).min(BINS - 1) * BINS + (j as usize).min(BINS - 1)][0] += *w as f32;
        }
    }
    let smooth = blurred(&Plane { w: BINS, h: BINS, v: bins }, width / BIN, 4.0).v;
    let mut top = 0;
    smooth.iter().enumerate().for_each(|(i, v)| if v[0] > smooth[top][0] { top = i });
    let mut c = [(top / BINS) as f64 * BIN - 1.2375, (top % BINS) as f64 * BIN - 1.2375];
    for _ in 0..5 {
        let (mut all, mut to) = (0.0, [0.0; 2]);
        for (u, v, w) in &on {
            let g = w * (-((u - c[0]).powi(2) + (v - c[1]).powi(2)) / 2.0 / (width * width)).exp();
            all += g;
            to = [to[0] + g * u, to[1] + g * v];
        }
        c = to.map(|t| t / all);
    }
    c.iter().all(|v| v.abs() < 1.15).then_some(c)
}

/// The usual width of a vote, and the fewest steps one takes.
const WIDTH: f64 = 0.05;
const NEED: usize = 30;

/// A step's say: its length in the layer it moves least, none under `from`.
fn say(d: &[f64; 3], from: f64) -> f64 {
    let a = smallest(d);
    if a > from { a.min(1.5) } else { 0.0 }
}

/// Each histogram's own width, wherever it stands.
pub fn widths(s: &Scene) -> Option<Ratios> {
    s.back(Some([0.0; 2]))
}

/// Both sides of every contour of the picture.
pub fn contours(s: &Scene, soft: &Soft) -> Option<Ratios> {
    let (w, h) = (s.w, s.h);
    if w < 2 || h < 2 {
        return None;
    }
    let l: Vec<f32> = soft.v.v.iter().map(|p| p[0] + p[1] + p[2]).collect();
    let slope = |a: usize, i: usize, n: usize, by: usize| match i {
        0 => l[a + by] - l[a],
        _ if i + 1 == n => l[a] - l[a - by],
        _ => (l[a + by] - l[a - by]) / 2.0,
    };
    let field: Vec<[f32; 3]> = (0..w * h)
        .map(|a| {
            let (gy, gx) = (slope(a, a / w, h, w), slope(a, a % w, w, 1));
            [gy, gx, if soft.on[a] { gy.hypot(gx) } else { 0.0 }]
        })
        .collect();
    let beside = |a: usize, by: f64| {
        let [gy, gx, g] = field[a].map(f64::from);
        let to = |i: usize, d: f64, n: usize| (i as f64 + d / g * by).round_ties_even().clamp(0.0, (n - 1) as f64) as usize;
        to(a / w, gy, h) * w + to(a % w, gx, w)
    };
    // One point a contour: where the slope is steepest across it.
    let crests: Vec<usize> = (0..w * h).filter(|a| field[*a][2] > 0.06 && field[beside(*a, 1.0)][2] <= field[*a][2] && field[beside(*a, -1.0)][2] < field[*a][2]).collect();
    let steps: Vec<([f64; 3], f64)> = spread(20000, crests.len())
        .map(|i| crests[i])
        .filter_map(|a| {
            let (to, from) = (beside(a, 3.0), beside(a, -3.0));
            let d = [0, 1, 2].map(|c| f64::from(s.even.v[to][c] - s.even.v[from][c]));
            (s.on[to] && s.on[from]).then(|| (d, say(&d, 0.15)))
        })
        .collect();
    s.back(shared(&steps, WIDTH, NEED))
}

/// The glow round the eight brightest lights, which fades by the light alone.
pub fn glow(s: &Scene) -> Option<Ratios> {
    const RINGS: [f64; 9] = [0.0, 6.0, 10.0, 16.0, 25.0, 38.0, 56.0, 80.0, 112.0];
    let (w, h) = (s.w, s.h);
    let sum = |i: usize| s.even.v[i][0] + s.even.v[i][1] + s.even.v[i][2];
    let floor = (0..w * h).filter(|i| s.on[*i]).map(sum).fold(f32::INFINITY, f32::min);
    let lit = Plane { w, h, v: (0..w * h).map(|i| [if s.on[i] { sum(i) } else { floor }]).collect() };
    let mut b: Vec<f32> = blurred(&lit, 3.0, 4.0).v.into_iter().map(|v| v[0]).collect();
    let usual = median(&mut b.iter().zip(&s.on).filter(|(_, o)| **o).map(|(v, _)| f64::from(*v)).collect::<Vec<_>>());
    let mut steps = Vec::new();
    for _ in 0..8 {
        let top = (0..b.len()).fold(0, |t, i| if b[i] > b[t] { i } else { t });
        if f64::from(b[top]) < usual + 1.0 {
            break;
        }
        let (y, x) = (top / w, top % w);
        let mut rings = [[[0.0f64; 4]; 8]; 8];
        for yy in y.saturating_sub(112)..(y + 113).min(h) {
            for xx in x.saturating_sub(112)..(x + 113).min(w) {
                let (dy, dx) = (yy as f64 - y as f64, xx as f64 - x as f64);
                let d = dy.hypot(dx);
                let i = yy * w + xx;
                if d < 112.0 && s.on[i] {
                    let sector = ((dy.atan2(dx) + std::f64::consts::PI) / std::f64::consts::TAU * 8.0) as usize % 8;
                    let ring = RINGS.iter().filter(|r| **r <= d).count() - 1;
                    let o = &mut rings[sector][ring];
                    (0..3).for_each(|c| o[c] += f64::from(s.even.v[i][c]));
                    o[3] += 1.0;
                }
                if d < 60.0 {
                    b[i] = -1e9;
                }
            }
        }
        for sector in &rings {
            for i in 0..7 {
                for j in i + 1..(i + 4).min(8) {
                    let (a, z) = (sector[i], sector[j]);
                    if a[3] < 5.0 || z[3] < 5.0 {
                        break;
                    }
                    let d = [0, 1, 2].map(|c| a[c] / a[3] - z[c] / z[3]);
                    let least = d.iter().copied().fold(f64::INFINITY, f64::min);
                    // Light only falls away from its lamp.
                    if least <= 0.03 {
                        break;
                    }
                    steps.push((d, least.min(1.0)));
                }
            }
        }
    }
    if steps.len() > 12 { s.back(shared(&steps, 0.06, 12)) } else { None }
}

/// The lowest of `cost` along a log slope, between its two neighbours; none where it lies at an end.
fn lowest(cost: impl Fn(f64) -> f64 + Sync) -> Option<f64> {
    const N: usize = 61;
    let at = |i: usize| -0.75 + 1.5 * i as f64 / (N - 1) as f64;
    let mut e = vec![0.0; N];
    crate::math::across(&mut e, 1, |i, o| o[0] = cost(at(i)));
    let i = (0..N).fold(0, |l, i| if e[i] < e[l] { i } else { l });
    if i == 0 || i == N - 1 {
        return None;
    }
    let (a, b, c) = (e[i - 1], e[i], e[i + 1]);
    Some(at(i) + 1.5 / (N - 1) as f64 * 0.5 * (a - c) / (a - 2.0 * b + c).max(1e-12))
}

/// The stretch under which most of the drawing leaves the difference of two layers.
pub fn drawing_gone(s: &Scene, soft: &Soft) -> Option<Ratios> {
    let mut steps = Vec::new();
    for (dy, dx) in [(3, 0), (0, 3)] {
        for y in (0..s.h.saturating_sub(3)).step_by(2) {
            for x in (0..s.w.saturating_sub(3)).step_by(2) {
                steps.extend(soft.step(y, x, dy, dx).filter(|d| d.iter().any(|v| v.abs() > 0.08)));
            }
        }
    }
    if steps.len() < 300 {
        return None;
    }
    let every = (steps.len() / 40000).max(1);
    let steps: Vec<[f32; 3]> = steps.into_iter().step_by(every).map(|d| d.map(|v| v as f32)).collect();
    let side = |c: usize| {
        lowest(|t| {
            let (k, n) = ((-t).exp() as f32, 1.0 / (-t).exp().hypot(1.0) as f32);
            steps.iter().map(|d| f64::from(((d[c] * k - d[1]).abs() * n + 1e-3).powf(0.4))).sum::<f64>()
        })
    };
    s.back(Some([side(0)?, side(2)?]))
}

/// A shadow crossing two materials: both move by the same step, the light's, across another, the paint's.
pub fn crossings(s: &Scene) -> Option<Ratios> {
    let soft = s.blurred(1.5);
    let mut steps = Vec::new();
    for by in [8, 14, 24] {
        for y in (0..s.h.saturating_sub(by)).step_by(2) {
            for x in (0..s.w.saturating_sub(by)).step_by(2) {
                let Some(((a, b), (c, _))) = soft.step(y, x, 0, by).zip(soft.step(y, x, by, 0)).zip(soft.step(y, x + by, by, 0).zip(soft.step(y + by, x, 0, by))) else {
                    continue;
                };
                let (la, lb) = (length(&a), length(&b));
                if la <= 0.2 || lb <= 0.2 || length(&[0, 1, 2].map(|i| c[i] - b[i])) >= 0.15 * la.min(lb) {
                    continue;
                }
                let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                if length(&cross) / (la * lb + 1e-9) > 0.15 {
                    steps.push((a, la.min(1.5)));
                    steps.push((b, lb.min(1.5)));
                }
            }
        }
    }
    s.back(shared(&steps, WIDTH, NEED))
}
