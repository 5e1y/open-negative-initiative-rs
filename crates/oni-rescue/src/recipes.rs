//! The recipes: eight ways of bringing a negative's three layers together, none told what the negative suffers from, then one
//! same finish, which measures how much light, contrast and calm each picture asks for.

use crate::math::{between, blurred, layers, median, ranked, Plane};
use crate::tones::{calm, centred, cleaned, contrasted, equalised, grain, light, lightness, smooth, Shares};
use crate::{Densities, SIDE};
use oni_spreads::{Method, Picture};

/// A share held within half a window of the film's own: a holder's edge or a hole stands far past them, and a blur would
/// carry it into the picture.
fn held(v: f32) -> f32 {
    v.clamp(-0.5, 1.5)
}

/// Each layer from `low` to `high`, 0 to 1.
fn between_ends(d: &Densities, low: [f32; 3], high: [f32; 3]) -> Shares {
    d.map(|v| std::array::from_fn(|c| held((v[c] - low[c]) / (high[c] - low[c]).max(0.02))))
}

/// Each layer's own darkest and lightest, read under a blur, so neither its grain nor a speck sets them.
fn ends(d: &Densities) -> [[f32; 3]; 2] {
    let read = layers(&blurred(d, 2.0), &[0.005, 0.997]);
    [0, 1].map(|i| std::array::from_fn(|c| read[c][i]))
}

/// The three votes of the conversion (`oni_spreads`): how far each layer spreads by its whites, its contrasts and its even
/// exposures, each from its own darkest.
pub fn votes(d: &Densities) -> Shares {
    let [low, high] = ends(d);
    let [x0, y0, x1, y1] = d.seen;
    let seen = d.v.chunks_exact(d.w).take(y1).skip(y0).flat_map(|r| &r[x0..x1]).map(|v| std::array::from_fn(|c| v[c] - low[c])).collect();
    let reach: [f32; 3] = std::array::from_fn(|c| (high[c] - low[c]).max(0.02));
    let read = oni_spreads::read(&Picture::held(x1 - x0, y1 - y0, seen), reach.map(f64::from));
    let of = Method::Regards.of(&read).map_or([1.0; 3], |[r, b]| [r.exp() as f32, 1.0, b.exp() as f32]);
    let scale = (0..3).map(|c| reach[c] / of[c]).fold(0.0, f32::max);
    between_ends(d, low, std::array::from_fn(|c| low[c] + scale * of[c]))
}

/// Each layer stretched from its own darkest to its own lightest.
pub fn extremes(d: &Densities) -> Shares {
    let [low, high] = ends(d);
    between_ends(d, low, high)
}

/// Every tone of a layer on the same tone of the two others: as many pixels darker in each.
pub fn ranks(d: &Densities) -> Shares {
    const RANKS: [f32; 15] = [0.005, 0.02, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.95, 0.98, 0.997];
    const LAST: usize = RANKS.len() - 1;
    let seen = layers(&blurred(d, 2.0), &RANKS);
    let one = |r: usize| light(std::array::from_fn(|c| (seen[c][r] - seen[c][0]) / (seen[c][LAST] - seen[c][0]).max(0.02)));
    let shared: [f32; RANKS.len()] = std::array::from_fn(one);
    let laid_on = |v: f32, q: &[f32]| {
        if v <= q[0] {
            return (v - q[0]) / (q[LAST] - q[0]).max(0.02);
        }
        if v >= q[LAST] {
            return 1.0 + (v - q[LAST]) * (shared[LAST] - shared[LAST - 2]) / (q[LAST] - q[LAST - 2]).max(0.02);
        }
        let i = q.partition_point(|q| *q <= v) - 1;
        shared[i] + (shared[i + 1] - shared[i]) * (v - q[i]) / (q[i + 1] - q[i]).max(1e-5)
    };
    d.map(|v| std::array::from_fn(|c| held(laid_on(v[c], &seen[c]))))
}

/// The layers' middles brought together, then their mean departure from it, whatever their ends hold.
pub fn middles(d: &Densities) -> Shares {
    let calmed = blurred(d, 2.0);
    let middle: [f32; 3] = std::array::from_fn(|c| median(calmed.sampled(3).map(|v| v[c])));
    let count = calmed.sampled(3).count() as f32;
    let away: [f32; 3] = std::array::from_fn(|c| (calmed.sampled(3).map(|v| (v[c] - middle[c]).abs()).sum::<f32>() / count).max(0.005));
    let even = |v: [f32; 3]| std::array::from_fn(|c| (v[c] - middle[c]) / away[c]);
    let reach = ranked(calmed.sampled(3).map(|v| light(even(v))).collect(), &[0.005, 0.997]);
    d.map(|v| even(v).map(|v| held((v - reach[0]) / (reach[1] - reach[0]).max(0.02))))
}

/// The lightnesses the cast of the greys is read at.
const STEPS: usize = 12;

/// The cast taken off tone by tone, read on what stands nearest a grey there, over the layers between their own ends.
pub fn greys(d: &Densities) -> Shares {
    let mut u = extremes(d);
    for near in [0.25f32, 0.15, 0.10, 0.10] {
        let seen = blurred(&u, 2.0);
        let mut cast = [[0.0f32; 4]; STEPS];
        for v in seen.sampled(2) {
            let y = light(v);
            let c = v.map(|v| v - y);
            let w = (-(c[0] * c[0] + c[1] * c[1] + c[2] * c[2]) / (near * near)).exp();
            let (a, b, t) = between(y.clamp(0.0, 1.0) * (STEPS - 1) as f32, STEPS);
            for (i, w) in [(a, w * (1.0 - t)), (b, w * t)] {
                (0..3).for_each(|k| cast[i][k] += w * c[k]);
                cast[i][3] += w;
            }
        }
        // A tone few greys stand at borrows from the ones beside it.
        let all: f32 = cast.iter().map(|c| c[3]).sum();
        let read: [[f32; 3]; STEPS] = std::array::from_fn(|i| {
            let of = |k: usize| (0..STEPS).map(|j| cast[j][k] * (-0.5 * (i.abs_diff(j) as f32 / 1.2).powi(2)).exp()).sum::<f32>();
            let sure = of(3);
            [0, 1, 2].map(|k| of(k) / (sure + 0.002 * all))
        });
        let tones = lightness(&seen);
        u = u.with(&tones, |v, y| {
            let (a, b, t) = between(y.clamp(0.0, 1.0) * (STEPS - 1) as f32, STEPS);
            std::array::from_fn(|k| v[k] - (read[a][k] + (read[b][k] - read[a][k]) * t))
        });
    }
    u
}

/// What drifts slowly across the picture taken off, its colour nearly whole and a third of its light, over even middles.
pub fn places(d: &Densities) -> Shares {
    let u = middles(d);
    let k = (d.long() / 150).max(1);
    let (w, h) = (d.w.div_ceil(k), d.h.div_ceil(k));
    let calmed = blurred(&u, k as f32 / 2.0);
    let seen = [d.seen[0] / k, d.seen[1] / k, d.seen[2].div_ceil(k), d.seen[3].div_ceil(k)];
    let small = Plane { w, h, seen, v: (0..w * h).map(|i| calmed.v[i / w * k * d.w + i % w * k]).collect() };
    let slow = blurred(&small, d.long() as f32 * 0.09 / k as f32);
    let middle: [f32; 3] = std::array::from_fn(|c| median(slow.sampled(1).map(|v| v[c])));
    let off = slow.map(|v| {
        let away: [f32; 3] = std::array::from_fn(|c| v[c] - middle[c]);
        let y = light(away);
        away.map(|v| 0.85 * (v - y) + 0.35 * y)
    });
    let one = |(i, v): (usize, &[f32; 3])| {
        let o = crate::math::read(&off, (i % d.w) as f32 / k as f32, (i / d.w) as f32 / k as f32);
        std::array::from_fn(|c| v[c] - o[c])
    };
    d.of(u.v.iter().enumerate().map(one).collect())
}

/// Two layers alone: the one standing least above its grain is drawn again from the two others, as two-colour film did.
pub fn pair(d: &Densities) -> Shares {
    let [low, high] = ends(d);
    let holds = |c: usize| (high[c] - low[c]) / grain(&d.map(|v| v[c])).max(1e-6);
    let weakest = (0..3).min_by(|a, b| holds(*a).total_cmp(&holds(*b))).unwrap_or(2);
    between_ends(d, low, high).map(|[r, g, b]| match weakest {
        0 => [1.25 * g - 0.25 * b, g, b],
        1 => [r, 0.5 * (r + b), b],
        _ => [r, g, 0.85 * g + 0.15 * r],
    })
}

/// One grey, each layer weighed by how little grain it holds.
pub fn silver(d: &Densities) -> Shares {
    let u = extremes(d);
    let sure: [f32; 3] = std::array::from_fn(|c| grain(&u.map(|v| v[c])).max(1e-3).powi(-2));
    u.map(|v| [(0..3).map(|c| v[c] * sure[c]).sum::<f32>() / sure.iter().sum::<f32>(); 3])
}

/// The grain, in shares, a picture is calmed whole at.
const ROUGH: f32 = 0.015;
/// The reach, between its tenths, a picture's lightness is brought to.
const REACH: f32 = 0.55;

/// The finish every recipe shares: grain and colour noise calmed as far as they show, the middle laid where a print holds
/// it, and a flat picture's contrast raised, place by place where it is flattest.
pub fn finished(u: &Shares) -> Shares {
    let rough = |of: f32| (of / ROUGH).min(1.0);
    let y = lightness(u);
    let colour = (0..3).map(|c| grain(&u.with(&y, |v, y| v[c] - y))).fold(0.0, f32::max);
    let reach = 0.03 * SIDE as f32 / u.long().max(1) as f32;
    let u = cleaned(u, 1.2 * rough(grain(&y)), (0.3 + 0.65 * rough(colour), reach.clamp(0.03, 0.06), 1.0 - 0.25 * rough(colour / 4.0)));
    let on = centred(&lightness(&u), 0.30);
    let u = u.map(|v| v.map(&on));
    let tenths = ranked(lightness(&u).sampled(3).collect(), &[0.1, 0.9]);
    let short = (1.0 - (tenths[1] - tenths[0]) / REACH).clamp(0.0, 1.0);
    let y = lightness(&u);
    let calmed = calm(&y, 0.8);
    let local = equalised(&calmed, 0.8 * short, 6, 3.0);
    let moved = local.with(&calmed, |to, y| to - y);
    u.with(&moved, |v, m| v.map(|v| contrasted(v + m, 1.0 + 0.25 * short)))
}

/// `silver`'s own calm before the finish: a grey has no colour to hide its grain in.
pub fn quiet(u: &Shares) -> Shares {
    smooth(&lightness(u), 0.6).map(|y| [y; 3])
}
