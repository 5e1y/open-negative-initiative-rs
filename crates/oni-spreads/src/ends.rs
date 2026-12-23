//! Readings of where the layers end: the lightest places of the scene, and the axis its greys lie on.

use crate::math::{line, ranked, sorted};
use crate::{Picture, Ratios, ratios};

/// The densities of a cell counted as its light, a share of its pixels left past it.
const TAIL: f64 = 0.08;
/// The chroma past which a place's light is a coloured one, no white.
const COLOURED: f64 = 25.0;
/// The channels read against green.
const SIDES: [usize; 2] = [0, 2];

/// The picture on 72 cells of its long side: each one's median, and its tail.
pub struct Cells {
    middle: Vec<[f64; 3]>,
    tail: Vec<[f64; 3]>,
    /// The highest tail of each channel, wherever it lies.
    highest: [f64; 3],
}

impl Cells {
    pub fn of(p: &Picture) -> Cells {
        let k = ((p.w.max(p.h) as f64 / 72.0).round_ties_even() as usize).max(3);
        let n = k * k;
        let past = n - 1 - (TAIL * n as f64) as usize;
        let (mut middle, mut tail) = (Vec::new(), Vec::new());
        let mut cell = vec![0.0f32; n];
        for r in 0..p.h / k {
            for c in 0..p.w / k {
                let (mut m, mut t) = ([0.0; 3], [0.0; 3]);
                for ch in 0..3 {
                    for (i, v) in cell.iter_mut().enumerate() {
                        *v = p.v[(r * k + i / k) * p.w + c * k + i % k][ch];
                    }
                    cell.sort_unstable_by(f32::total_cmp);
                    m[ch] = f64::from(cell[n / 2]);
                    t[ch] = f64::from(cell[past]);
                }
                middle.push(m);
                tail.push(t);
            }
        }
        let highest = most(tail.iter());
        Cells { middle, tail, highest }
    }
}

fn most<'a>(of: impl Iterator<Item = &'a [f64; 3]>) -> [f64; 3] {
    of.fold([f64::NEG_INFINITY; 3], |a, b| [0, 1, 2].map(|c| a[c].max(b[c])))
}

/// The three whites read at one place, the lightest in the three layers at once.
pub fn one_place(c: &Cells) -> Option<Ratios> {
    let least = |m: &[f64; 3]| (0..3).map(|i| m[i] / c.highest[i]).fold(f64::INFINITY, f64::min);
    let mut best: Option<(f64, &[f64; 3])> = None;
    for m in &c.middle {
        let l = least(m);
        if best.is_none_or(|b| l > b.0) {
            best = Some((l, m));
        }
    }
    ratios(*best?.1)
}

fn chroma(share: [f64; 3]) -> f64 {
    const XYZ: [[f64; 3]; 3] = [[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]];
    const WHITE: [f64; 3] = [0.9505, 1.0, 1.089];
    let light = share.map(|s| s.clamp(0.0, 1.0)).map(|s| if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) });
    let f: [f64; 3] = std::array::from_fn(|r| {
        let x = (0..3).map(|c| XYZ[r][c] * light[c]).sum::<f64>() / WHITE[r];
        if x > 0.008856 { x.cbrt() } else { 7.787 * x + 16.0 / 116.0 }
    });
    (500.0 * (f[0] - f[1])).hypot(200.0 * (f[1] - f[2]))
}

/// Each channel's end, a place that comes out strongly coloured (a lamp, a sign) giving none.
pub fn no_coloured_light(c: &Cells) -> Option<Ratios> {
    let kept: Vec<[f64; 3]> = c.tail.iter().filter(|t| chroma([0, 1, 2].map(|i| t[i] / c.highest[i])) <= COLOURED).copied().collect();
    if kept.len() < 8 { None } else { ratios(most(kept.iter())) }
}

/// How far the axis of greys is looked for as it is refined, then how near it a pixel counts.
const REACH: f64 = 0.24;
const NEAR: f64 = 0.08;
const BANDS: usize = 16;

/// Each side's value at no green, and its slope over green.
type Axis = [(f64, f64); 2];

/// The axis of greys, refined sixteen times, a pixel counting less as it lies off it; where none is clear, the line
/// through the frame's two ends.
pub fn grey_axis(p: &Picture) -> Option<Ratios> {
    let all = p.reduced(3).v;
    let ends = [0, 1, 2].map(|c| {
        let s = sorted(all.iter().map(|p| f64::from(p[c])));
        (ranked(&s, 0.001), ranked(&s, 0.999))
    });
    if ends.iter().any(|(lo, hi)| hi - lo < 0.05) {
        return None;
    }
    let (low, wide) = (ends[1].0, ends[1].1 - ends[1].0);
    let n = all.len() as f64;
    let on: Vec<(usize, [f64; 3])> = all
        .iter()
        .map(|p| p.map(f64::from))
        .filter_map(|p| {
            let b = ((p[1] - low) / wide * BANDS as f64).floor();
            (0.0..BANDS as f64).contains(&b).then_some((b as usize, p))
        })
        .collect();
    let first: Axis = SIDES.map(|c| {
        let slope = (ends[c].1 - ends[c].0) / wide;
        (ends[c].0 - slope * low, slope)
    });
    let refined = refine(&on, n, first);
    let settled = if clear(&refined) {
        refined.0
    } else {
        let again = from_medians(&on, n).map(|a| refine(&on, n, a)).filter(clear);
        again.map_or(first, |a| a.0)
    };
    ratios([settled[0].1, 1.0, settled[1].1])
}

/// An axis found, the share of the pixels it holds and the bands of tone it was read on.
type Found = (Axis, f64, usize);

fn clear(f: &Found) -> bool {
    f.1 >= 0.2 && f.2 >= 8 && f.0.iter().all(|(_, s)| (0.5..=2.0).contains(s))
}

fn biweight(p: &[f64; 3], axis: &Axis, reach: f64) -> f64 {
    let u: f64 = SIDES.iter().zip(axis).map(|(c, (o, s))| (p[*c] - o - s * p[1]).powi(2)).sum::<f64>() / (reach * reach);
    if u < 1.0 { (1.0 - u) * (1.0 - u) } else { 0.0 }
}

fn refine(on: &[(usize, [f64; 3])], n: f64, from: Axis) -> Found {
    let held: Vec<f64> = on.iter().map(|(_, p)| biweight(p, &from, REACH)).collect();
    let mut axis = from;
    for turn in 0..=16 {
        let mut bands = [[0.0f64; 5]; BANDS];
        let mut all = 0.0;
        for ((b, p), h) in on.iter().zip(&held) {
            let near = biweight(p, &axis, NEAR);
            all += near;
            let w = near * h;
            let o = &mut bands[*b];
            o[0] += w;
            o[1] += w * w;
            (0..3).for_each(|c| o[2 + c] += w * p[c]);
        }
        let read: Vec<[f64; 3]> = bands
            .iter()
            .filter(|o| o[0] / n >= 0.0025 && o[0] * o[0] >= 25.0 * o[1].max(1e-30))
            .map(|o| [o[2] / o[0], o[3] / o[0], o[4] / o[0]])
            .collect();
        if turn == 16 || read.len() < 2 {
            return (axis, all / n, read.len());
        }
        axis = through(&read);
    }
    unreachable!("the last turn returns")
}

fn through(read: &[[f64; 3]]) -> Axis {
    SIDES.map(|c| {
        let (s, mx, my) = line(read.iter().map(|m| (m[1], m[c], 1.0)));
        (my - s * mx, s)
    })
}

fn from_medians(on: &[(usize, [f64; 3])], n: f64) -> Option<Axis> {
    let mut bands: [Vec<[f64; 3]>; BANDS] = Default::default();
    on.iter().for_each(|(b, p)| bands[*b].push(*p));
    let read: Vec<[f64; 3]> = bands
        .iter()
        .filter(|b| b.len() as f64 >= (0.0025 * n).max(25.0))
        .map(|b| [0, 1, 2].map(|c| crate::math::median(&mut b.iter().map(|p| p[c]).collect::<Vec<_>>())))
        .collect();
    (read.len() >= 2).then(|| through(&read))
}
