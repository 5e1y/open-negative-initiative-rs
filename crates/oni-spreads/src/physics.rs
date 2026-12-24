//! Readings by the physics of a negative: each pixel a surface under a light, laid by three layers of unknown slopes. Every
//! pair of slopes is weighed, the light left as it is; surfaces, lights and films come from a simulation, never from photos.

use crate::math::{Complex, log_sum, share, spline, spread};
use crate::{Picture, Ratios};
use simulated::{direction, simulated};

mod shades;
mod simulated;

/// The 4000 films' mean slope.
const USUAL: Ratios = [-0.109_544_01, 0.083_198_55];

/// The toe's knee in green density, the simulated films' median, and the density a layer is clear of it at.
const KNEE: f64 = 0.10;
const CLEAR: f64 = 0.07;

/// The slopes weighed, red's then blue's, as log ratios to green's.
const REDS: usize = 17;
const BLUES: usize = 24;
const STEP: f64 = 0.05;
fn red(i: usize) -> f64 {
    -0.55 + STEP * i as f64
}
fn blue(j: usize) -> f64 {
    -0.60 + STEP * j as f64
}

/// A log weight on each pair of slopes.
type Weights = Vec<[f64; BLUES]>;

/// The chroma's bins, wrapped, and their width in density.
const BINS: usize = 64;
const BIN: f64 = 0.025;

/// How many pixels a picture counts for, its own never being independent: under one light, by its palette, by its shades.
const UNDER_ONE_LIGHT: f64 = 40.0;
const PALETTE: f64 = 40.0;
const SHADES: f64 = 20.0;

pub fn inverse(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |r: usize, k: usize| m[(r + 1) % 3][(k + 1) % 3] * m[(r + 2) % 3][(k + 2) % 3] - m[(r + 1) % 3][(k + 2) % 3] * m[(r + 2) % 3][(k + 1) % 3];
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    std::array::from_fn(|r| std::array::from_fn(|k| c(k, r) / det))
}

/// A bin's place, wrapped: the first half past zero, the second under it.
fn placed(i: usize) -> f64 {
    (if i < BINS / 2 { i as f64 } else { i as f64 - BINS as f64 }) * BIN
}

/// The toe undone: linear in log exposure, and the toe's log slope there.
fn unbent(d: f64) -> (f64, f64) {
    let y = d.max(0.01) / KNEE;
    let q = (-(-y).exp_m1()).ln();
    (KNEE * (y + q), q)
}

fn row(f: impl Fn(usize) -> f64) -> [f64; BLUES] {
    std::array::from_fn(f)
}

/// The blur a picture's own colours are read through, on their transform.
fn softened() -> Vec<f32> {
    let f = |k: usize| placed(k) / BIN / BINS as f64;
    let at = |i: usize| f(i / BINS).powi(2) + f(i % BINS).powi(2);
    (0..BINS * BINS).map(|i| (-2.0 * std::f64::consts::PI.powi(2) * at(i) * (0.02f64 / BIN).powi(2)).exp() as f32).collect()
}

/// The picture reduced to 220 points, its pixels clear of the toe, and what each pair of slopes makes of them.
pub struct Work {
    small: Picture,
    on: Vec<bool>,
    pixels: Vec<[f64; 3]>,
    green: Vec<f64>,
    reds: Vec<Vec<f64>>,
    blues: Vec<Vec<f64>>,
    /// What the change of variable costs each pair of slopes.
    cost: Weights,
    /// Each slope's own middle chroma, in bins: its colours are counted about it, so none gathers at an edge.
    red_middle: Vec<isize>,
    blue_middle: Vec<isize>,
    counts: Vec<Vec<f32>>,
}

impl Work {
    pub fn of(p: &Picture) -> Option<Work> {
        let k = ((p.w.max(p.h) as f64 / 220.0).round_ties_even() as usize).max(1);
        let small = p.reduced(k);
        let least = |p: &[f32; 3]| f64::from(p[0].min(p[1]).min(p[2]));
        let film = [USUAL[0].exp(), 1.0, USUAL[1].exp()];
        let tone: Vec<f64> = small.v.iter().map(|p| (0..3).map(|c| f64::from(p[c]) / film[c]).sum::<f64>() / 3.0).collect();
        let mut order: Vec<usize> = (0..tone.len()).collect();
        order.sort_unstable_by(|a, b| tone[*b].total_cmp(&tone[*a]));
        // Kept by brightness alone, down to where one in ten sinks in the toe: one dropped for its own weak layer would
        // flatten that layer's slope.
        let (mut sunk, mut kept) = (0usize, 0);
        for (i, at) in order.iter().enumerate() {
            sunk += usize::from(least(&small.v[*at]) <= CLEAR);
            if i >= 200 && (sunk as f64) < 0.10 * (i + 1) as f64 {
                kept = i;
            }
        }
        let mut on = vec![false; tone.len()];
        order[..kept.max(tone.len() / 20)].iter().for_each(|i| on[*i] = least(&small.v[*i]) > 0.02);
        if on.iter().filter(|o| **o).count() < 300 {
            on = small.v.iter().map(|p| least(p) > 0.005).collect();
        }
        let pixels: Vec<[f64; 3]> = small.v.iter().zip(&on).filter(|(_, o)| **o).map(|(p, _)| p.map(f64::from)).collect();
        if pixels.len() < 200 {
            return None;
        }
        let green: Vec<f64> = pixels.iter().map(|p| unbent(p[1]).0).collect();
        let laid = |c: usize, slope: f64| {
            let k = (-slope).exp();
            let mut toe = 0.0;
            let u: Vec<f64> = pixels
                .iter()
                .map(|p| {
                    let (u, q) = unbent(p[c] * k);
                    toe += q;
                    u
                })
                .collect();
            let mut chroma: Vec<f64> = u.iter().zip(&green).map(|(u, g)| u - g).collect();
            let middle = (crate::math::median(&mut chroma) / BIN / 2.0).round_ties_even() as isize * 2;
            (u, toe / pixels.len() as f64, middle)
        };
        let r: Vec<_> = (0..REDS).map(|i| laid(0, red(i))).collect();
        let b: Vec<_> = (0..BLUES).map(|j| laid(2, blue(j))).collect();
        let cost = (0..REDS).map(|i| row(|j| -(red(i) + blue(j)) - r[i].1 - b[j].1)).collect();
        let bins = |u: &[f64], middle: isize| -> Vec<u16> {
            u.iter()
                .zip(&green)
                .map(|(u, g)| {
                    let k = ((u - g - middle as f64 * BIN) / BIN).round_ties_even() as isize;
                    k.clamp(-(BINS as isize) / 2, BINS as isize / 2 - 1).rem_euclid(BINS as isize) as u16
                })
                .collect()
        };
        let at_red: Vec<_> = r.iter().map(|(u, _, m)| bins(u, *m)).collect();
        let at_blue: Vec<_> = b.iter().map(|(u, _, m)| bins(u, *m)).collect();
        let one = 1.0 / pixels.len() as f32;
        let counts = (0..REDS * BLUES)
            .map(|g| {
                let mut h = vec![0.0f32; BINS * BINS];
                for (a, b) in at_red[g / BLUES].iter().zip(&at_blue[g % BLUES]) {
                    h[usize::from(*a) * BINS + usize::from(*b)] += one;
                }
                h
            })
            .collect();
        let (red_middle, blue_middle) = (r.iter().map(|r| r.2).collect(), b.iter().map(|b| b.2).collect());
        let (reds, blues) = (r.into_iter().map(|r| r.0).collect(), b.into_iter().map(|b| b.0).collect());
        Some(Work { small, on, pixels, green, reds, blues, cost, red_middle, blue_middle, counts })
    }

    /// Two counts transformed as one, the second its imaginary part: what is slid over them is real, so they stay apart.
    fn transformed(&self, pair: usize) -> Vec<Complex> {
        let mut t: Vec<Complex> = self.counts[pair].iter().zip(&self.counts[pair + 1]).map(|(a, b)| Complex(*a, *b)).collect();
        simulated().waves.square(&mut t, false);
        t
    }

    /// `each` run on every pair of slopes, two at a time and one's `Work::transformed` for both: two weights a slope pair.
    fn weights(&self, each: impl Fn(usize, &[Complex]) -> [(f64, f64); 2] + Sync) -> [Weights; 2] {
        let mut out = vec![[[0.0; 2]; BLUES]; REDS];
        crate::math::across(&mut out, 1, |i, row| {
            for j in (0..BLUES).step_by(2) {
                let [first, second] = each(i * BLUES + j, &self.transformed(i * BLUES + j));
                (row[0][j], row[0][j + 1]) = ([first.0, second.0], [first.1, second.1]);
            }
        });
        [0, 1].map(|k| out.iter().map(|r| r.map(|v| v[k])).collect())
    }

    /// Two weights on each pair of slopes: whether the picture's colours are real surfaces' under one light, that light
    /// looked for, and how few colours it then holds.
    fn colours(&self) -> [Weights; 2] {
        let soft = softened();
        self.weights(|pair, t| [self.one_light(pair, t), self.palette(pair, t.to_vec(), &soft)])
    }

    /// The slopes under which the picture's colours are real surfaces' under one light, that light looked for.
    fn one_light(&self, pair: usize, t: &[Complex]) -> (f64, f64) {
        let s = simulated();
        let slid: Vec<Vec<Complex>> = s
            .palettes
            .iter()
            .map(|p| {
                let mut o: Vec<Complex> = t.iter().zip(p.chunks_exact(2)).map(|(a, k)| Complex(a.0 * k[0] - a.1 * k[1], a.0 * k[1] + a.1 * k[0])).collect();
                s.waves.square(&mut o, true);
                o
            })
            .collect();
        let of = |g: usize, part: fn(&Complex) -> f32| {
            let (i, j) = (g / BLUES, g % BLUES);
            let wrapped = |v: isize| v.rem_euclid(BINS as isize) as usize;
            let (or, ob) = (self.red_middle[i], wrapped(self.blue_middle[j]));
            let mut prior = Vec::with_capacity(BINS * BINS);
            for k in 0..BINS {
                let row = &s.light[wrapped(k as isize + or) * BINS..][..BINS];
                prior.extend_from_slice(&row[ob..]);
                prior.extend_from_slice(&row[..ob]);
            }
            log_sum(slid.iter().flat_map(|p| p.iter().zip(&prior).map(|(v, l)| UNDER_ONE_LIGHT * f64::from(part(v)) + l))) + UNDER_ONE_LIGHT * self.cost[i][j]
        };
        (of(pair, |c| c.0), of(pair + 1, |c| c.1))
    }

    /// The slopes under which the picture holds the fewest colours, their own density read on it through `soft`.
    fn palette(&self, pair: usize, mut t: Vec<Complex>, soft: &[f32]) -> (f64, f64) {
        t.iter_mut().zip(soft).for_each(|(v, k)| *v = Complex(v.0 * k, v.1 * k));
        simulated().waves.square(&mut t, true);
        let of = |g: usize, part: fn(&Complex) -> f32| {
            let h = &self.counts[g];
            let e: f64 = h.iter().zip(&t).filter(|(h, _)| **h > 0.0).map(|(h, q)| f64::from(*h) * f64::from(part(q)).max(1e-9).ln()).sum();
            PALETTE * (e + self.cost[g / BLUES][g % BLUES])
        };
        (of(pair, |c| c.0), of(pair + 1, |c| c.1))
    }

    /// What cannot be: a negative dye, a colour past any real surface's under every light, and, for the second, a layer
    /// lighter than white under a common light.
    fn bounds(&self) -> [Weights; 2] {
        let s = simulated();
        let few: Vec<[f64; 3]> = spread(600, self.pixels.len()).map(|i| self.pixels[i]).collect();
        let possible: Vec<f64> = s
            .unmix
            .iter()
            .map(|m| {
                // The worst hundredth of the pixels says how far under none a dye is asked.
                let mut worst = [0.0f64; 6];
                for p in &few {
                    let under = m.iter().map(|r| -0.03 - (r[0] * p[0] + r[1] * p[1] + r[2] * p[2])).fold(0.0, f64::max);
                    if under > worst[0] {
                        worst[0] = under;
                        worst.sort_unstable_by(f64::total_cmp);
                    }
                }
                (-worst.iter().sum::<f64>() / 6.0 / 0.03).exp()
            })
            .collect();
        let films = |r: f64, b: f64| {
            let (mut all, mut sum) = (0.0, 0.0);
            for (f, p) in s.slopes.iter().zip(&possible) {
                let w = (-((r - f[0]).powi(2) + (b - f[1]).powi(2)) / 2.0 / 0.0025).exp() + 1e-4;
                all += w;
                sum += w * p;
            }
            (sum / all).ln()
        };
        let lights: Vec<(f64, f64, f64, [f64; 16])> = (0..19 * 19)
            .map(|i| {
                let (x, y) = (-0.45 + 0.05 * (i / 19) as f64, -0.45 + 0.05 * (i % 19) as f64);
                let at = |v: f64| ((v / BIN).round_ties_even() as isize).rem_euclid(BINS as isize) as usize;
                let edge = std::array::from_fn(|k| x * direction(k).0 + y * direction(k).1 + s.reach[k]);
                (x, y, s.light[at(x) * BINS + at(y)], edge)
            })
            .collect();
        let top = [0, 1, 2].map(|c| share(&mut self.pixels.iter().map(|p| p[c]).collect::<Vec<_>>(), 0.998));
        let n = self.pixels.len();
        let k = n.min(2000);
        let on: Vec<usize> = (0..k).map(|i| (i as f64 * (n - 1) as f64 / (k - 1) as f64) as usize).collect();
        let past = (k / 200).max(3);
        let green = unbent(top[1]).0;
        let away: Vec<(f64, f64)> = (0..16).map(direction).collect();
        // Each slope's part of a colour's reach is the same for every other's: kept, not made again at each pair.
        let along = |u: &[f64], part: fn(&(f64, f64)) -> f64| -> Vec<Vec<f32>> { away.iter().map(|d| on.iter().map(|i| ((u[*i] - self.green[*i]) * part(d)) as f32).collect()).collect() };
        let blues: Vec<_> = self.blues.iter().map(|u| along(u, |d| d.1)).collect();
        let mut out = [vec![[0.0; BLUES]; REDS], vec![[0.0; BLUES]; REDS]];
        let mut reach = vec![0.0f32; k];
        for i in 0..REDS {
            let reds = along(&self.reds[i], |d| d.0);
            let r = unbent(top[0] * (-red(i)).exp()).0 - green;
            for j in 0..BLUES {
                let far: [f64; 16] = std::array::from_fn(|d| {
                    for ((o, a), b) in reach.iter_mut().zip(&reds[d]).zip(&blues[j][d]) {
                        *o = a + b;
                    }
                    f64::from(*reach.select_nth_unstable_by(k - past, f32::total_cmp).1)
                });
                let b = unbent(top[2] * (-blue(j)).exp()).0 - green;
                let over: Vec<f64> = lights.iter().map(|(_, _, _, edge)| far.iter().zip(edge).map(|(f, e)| (f - e).max(0.0)).sum::<f64>() / 0.05).collect();
                let dyes = films(red(i), blue(j));
                out[0][i][j] = log_sum(over.iter().map(|o| -o)) + dyes;
                let white = lights.iter().zip(&over).map(|((x, y, l, _), o)| {
                    let e = [r - x, b - y, 0.0];
                    let most = e[0].max(e[1]).max(0.0);
                    l - o - (3.0 * most - e[0] - e[1]) / 0.10
                });
                out[1][i][j] = log_sum(white) + dyes;
            }
        }
        out
    }
}

/// The middle of the weights laid as chances, each slope's own, read between the grid's points; none where `loose`, how
/// much they are trusted, leaves them spread as wide as the grid itself: the picture then says nothing.
fn settled(w: &Weights, loose: f64) -> Option<Ratios> {
    let most = w.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
    let fine_reds: Vec<f64> = (0..=80).map(|i| f64::from(i) / 5.0).collect();
    let fine_blues: Vec<f64> = (0..=115).map(|i| f64::from(i) / 5.0).collect();
    let rows: Vec<Vec<f64>> = w.iter().map(|r| spline(&r.map(|v| v - most), &fine_blues)).collect();
    let columns: Vec<Vec<f64>> = (0..fine_blues.len()).map(|j| spline(&rows.iter().map(|r| r[j]).collect::<Vec<_>>(), &fine_reds)).collect();
    let read = |trust: f64| {
        let top = columns.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
        let chance = |v: f64| (trust * (v - top)).exp();
        let blues: Vec<f64> = columns.iter().map(|c| c.iter().map(|v| chance(*v)).sum()).collect();
        let reds: Vec<f64> = (0..fine_reds.len()).map(|i| columns.iter().map(|c| chance(c[i])).sum()).collect();
        let at = |p: &[f64], from: f64| {
            let all: f64 = p.iter().sum();
            let mut run = 0.0;
            let up: Vec<f64> = p
                .iter()
                .map(|v| {
                    run += v;
                    (run - v / 2.0) / all
                })
                .collect();
            [0.5, 0.16, 0.84].map(|q| {
                let i = up.partition_point(|u| *u < q);
                if i == 0 {
                    return from;
                }
                if i == up.len() {
                    return from + 0.01 * (up.len() - 1) as f64;
                }
                from + 0.01 * ((i - 1) as f64 + (q - up[i - 1]) / (up[i] - up[i - 1]))
            })
        };
        [at(&reds, red(0)), at(&blues, blue(0))]
    };
    // Chances loosened are the weights scaled, their spline scaled alike.
    let wide = read(loose).iter().map(|q| (q[2] - q[1]) / 2.0).fold(0.0, f64::max);
    (wide < 0.20).then(|| read(1.0).map(|q| q[0]))
}

/// The five readings, in the order `crate::Reading` names them: shades, palette, white held, all as one, one light.
pub fn all(w: &Work) -> [Option<Ratios>; 5] {
    let mut bounds = [Weights::new(), Weights::new()];
    let (mut one_light, mut palette) = (Weights::new(), Weights::new());
    let shades = std::thread::scope(|s| {
        s.spawn(|| bounds = w.bounds());
        s.spawn(|| [one_light, palette] = w.colours());
        w.shades()
    });
    // How far each reading's chances are loosened for their width to match their errors on simulated frames.
    let together: Weights = (0..REDS).map(|i| row(|j| 0.105 * shades.as_ref().map_or(0.0, |s| s[i][j]) + 0.085 * palette[i][j] + 2.0 * bounds[0][i][j])).collect();
    [shades.as_ref().and_then(|s| settled(s, 0.18)), settled(&palette, 0.33), settled(&bounds[1], 2.0), settled(&together, 1.0), settled(&one_light, 0.25)]
}
