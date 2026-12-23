//! Readings of the contrast inside small tiles: where the light alone moves, each layer moves by its own slope.

use crate::math::{Complex, Fourier, median, ranked, sorted};
use crate::{Picture, Ratios};

/// How closely two layers must move together for a tile to speak, and how much green must move in it.
const TOGETHER: f64 = 0.7;
const STIRRED: f64 = 0.0003;
/// The least density a tile is read at: under it a layer lies in its film's toe.
const TOE: f64 = 0.04;
const LEAST: usize = 20;

/// One tile: each layer's mean, and the layers' covariance.
struct Tile {
    mean: [f64; 3],
    cov: [[f64; 3]; 3],
}

fn tiles(p: &Picture, side: usize) -> Vec<Tile> {
    let n = (side * side) as f64;
    let mut out = Vec::new();
    for r in 0..p.h / side {
        for c in 0..p.w / side {
            let (mut sum, mut two) = ([0.0f64; 3], [[0.0f64; 3]; 3]);
            for y in r * side..(r + 1) * side {
                for v in &p.v[y * p.w + c * side..][..side] {
                    let v = v.map(f64::from);
                    for a in 0..3 {
                        sum[a] += v[a];
                        for b in a..3 {
                            two[a][b] += v[a] * v[b];
                        }
                    }
                }
            }
            let mean = sum.map(|s| s / n);
            let cov = std::array::from_fn(|a| std::array::from_fn(|b| two[a.min(b)][a.max(b)] / n - mean[a] * mean[b]));
            out.push(Tile { mean, cov });
        }
    }
    out
}

/// Red's and blue's contrast against green where both layers are as exposed, so a layer a coloured light starves is not
/// taken for a short one: read on tiles of `side` points, never past the exposures the picture holds.
fn evenly_exposed(p: &Picture, side: usize, together: f64) -> Option<Ratios> {
    let tiles = tiles(p, side);
    let side = |k: usize| {
        let on: Vec<(f64, f64)> = tiles
            .iter()
            .filter(|t| {
                let (v, g) = (t.cov[k][k], t.cov[1][1]);
                t.cov[k][1] / (v * g + 1e-12).sqrt() > together && g > STIRRED && t.mean[k].min(t.mean[1]) > TOE
            })
            .map(|t| ((t.mean[k] / t.mean[1]).ln(), 0.5 * (t.cov[k][k] / t.cov[1][1]).ln()))
            .collect();
        if on.len() < LEAST {
            return None;
        }
        let shares = sorted(on.iter().map(|t| t.0));
        let middle = ranked(&shares, 0.5);
        let held = 0.01 * on.len() as f64;
        let mut fit = (0.0, 0.0);
        for turn in 0..15 {
            let [mut w0, mut w1, mut w2, mut s0, mut s1] = [0.0f64; 5];
            for (u, s) in &on {
                let y = u - middle;
                let w = if turn == 0 { 1.0 } else { 1.0 / (1.0 + ((s - fit.0 - fit.1 * y) / 0.1f64).powi(2)) };
                w0 += w;
                w1 += w * y;
                w2 += w * y * y;
                s0 += w * s;
                s1 += w * y * s;
            }
            w2 += held;
            let det = w0 * w2 - w1 * w1;
            fit = ((s0 * w2 - s1 * w1) / det, (w0 * s1 - w1 * s0) / det);
        }
        Some(fit.0 + fit.1 * (0f64.max(ranked(&shares, 0.02)).min(ranked(&shares, 0.98)) - middle))
    };
    Some([side(0)?, side(2)?])
}

/// `evenly_exposed` on tiles of 24 pixels, the layers closely together.
pub fn even(p: &Picture) -> Option<Ratios> {
    evenly_exposed(&p.reduced(2), 12, 0.85)
}

/// `evenly_exposed` at five scales, the middle of those that speak.
pub fn even_at_five_scales(p: &Picture) -> Option<Ratios> {
    let (two, four) = (p.reduced(2), p.reduced(4));
    let read: Vec<Ratios> = [(8, &two), (12, &two), (20, &two), (12, &four), (6, &four)].into_iter().filter_map(|(t, p)| evenly_exposed(p, t, TOGETHER)).collect();
    crate::middle(&read)
}

/// The side of a tile whose texture is weighed against its grain.
const N: usize = 16;

/// The texture of small tiles freed of their grain: its slow waves less its fast ones, each layer's against green's.
pub fn beside_grain(p: &Picture) -> Option<Ratios> {
    let hann: Vec<f64> = (0..N).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos()).collect();
    let window: Vec<f64> = (0..N * N).map(|i| hann[i / N] * hann[i % N]).collect();
    // The tile's plane, its fit weighed by the window, taken off before its waves are read.
    let place = |i: usize| [1.0, (i / N) as f64 - (N - 1) as f64 / 2.0, (i % N) as f64 - (N - 1) as f64 / 2.0];
    let mut normal = [[0.0f64; 3]; 3];
    for (i, w) in window.iter().enumerate() {
        let a = place(i);
        (0..3).for_each(|r| (0..3).for_each(|c| normal[r][c] += w * w * a[r] * a[c]));
    }
    let back = crate::physics::inverse(normal);
    let half = |i: usize| if i > N / 2 { i as f64 - N as f64 } else { i as f64 };
    let band = |from: f64, to: f64| -> Vec<usize> {
        (0..N * N).filter(|i| i % N <= N / 2).filter(|i| (from..to).contains(&half(i / N).hypot((i % N) as f64))).collect()
    };
    let (slow, fast) = (band(1.0, 4.0), band(6.0, 8.1));
    let power: f64 = window.iter().map(|w| w * w).sum();
    let f = Fourier::new(N);
    let mut out: [Vec<f64>; 2] = Default::default();
    for r in 0..p.h / N {
        for c in 0..p.w / N {
            let mut mean = [0.0f64; 3];
            let mut waves: [Vec<Complex>; 3] = Default::default();
            for ch in 0..3 {
                let t: Vec<f64> = (0..N * N).map(|i| f64::from(p.v[(r * N + i / N) * p.w + c * N + i % N][ch])).collect();
                mean[ch] = t.iter().sum::<f64>() / (N * N) as f64;
                let mut q = [0.0f64; 3];
                for (i, v) in t.iter().enumerate() {
                    let a = place(i);
                    (0..3).for_each(|k| q[k] += window[i] * window[i] * a[k] * v);
                }
                let fit: [f64; 3] = std::array::from_fn(|r| (0..3).map(|c| back[r][c] * q[c]).sum());
                waves[ch] = t
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let a = place(i);
                        Complex(((v - fit[0] - fit[1] * a[1] - fit[2] * a[2]) * window[i]) as f32, 0.0)
                    })
                    .collect();
                f.square(&mut waves[ch], false);
            }
            let cov = |on: &[usize], a: usize, b: usize| {
                on.iter().map(|i| f64::from(waves[a][*i].0 * waves[b][*i].0 + waves[a][*i].1 * waves[b][*i].1)).sum::<f64>() / on.len() as f64 / power
            };
            let texture = |a: usize, b: usize| cov(&slow, a, b) - cov(&fast, a, b);
            let v = [0, 1, 2].map(|k| texture(k, k).max(1e-9));
            let as_one = |k: usize| texture(1, k) / (v[k] * v[1]).sqrt();
            let straight = mean[1] > 0.3 && mean[1] < 1.2 && mean.iter().all(|m| *m > 0.15);
            if straight && v[1] > 4.0 * cov(&fast, 1, 1).max(1e-4) && as_one(0).min(as_one(2)) > 0.95 {
                out[0].push(0.5 * (v[0] / v[1]).ln());
                out[1].push(0.5 * (v[2] / v[1]).ln());
            }
        }
    }
    (out[0].len() >= 25).then(|| out.map(|mut v| median(&mut v)))
}
