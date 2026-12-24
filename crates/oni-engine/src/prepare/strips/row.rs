//! One strip of film, read across: the rows its pictures share, then the row of equal frames, evenly parted, that says best
//! where it is bare and where a picture starts or ends.

use super::film::{OUT, Piece, Plane, SAME, rank, runs};

/// The long side over the short one a frame may have along its film, half frame to panorama, and what cameras make.
const WIDTHS: std::ops::RangeInclusive<f32> = 0.66..=3.2;
const FORMATS: [f32; 10] = [0.71, 0.75, 1.0, 1.24, 1.35, 1.5, 2.0, 2.15, 2.7, 3.0];
/// Those of the cameras a perforated film goes through.
const PERFORATED: [f32; 6] = [0.71, 0.75, 1.0, 1.333, 1.5, 2.7];
/// The narrowest and the widest bare film between two frames, shares of the picture's height.
const GAP: (f32, f32) = (0.012, 0.45);
/// The share of a gap's lines that must be bare film.
const CLEAR: f32 = 0.9;
/// The longest one picture may be over its film's height, past which several frames are no doubt.
const ONE: f32 = 1.65;
/// How far in from a piece's ends the holder's blur reaches, a share of the film's height.
const FRINGE: f32 = 0.02;
/// The shortest piece of film looked at, in pixels.
const LEAST: usize = 32;

/// The rows a strip's pictures share, between its perforations or its rebates.
fn band(p: &Plane, b: &Piece) -> Option<((usize, usize), bool)> {
    let (n, deep) = (b.x.1 - b.x.0, b.y.1 - b.y.0);
    let share = |y: usize| (b.x.0..b.x.1).filter(|&x| p.dense(x, y)).count() as f32 / n as f32;
    let mut s: Vec<f32> = (b.y.0..b.y.1).map(share).collect();
    let fringe = ((deep as f32 * FRINGE) as usize).max(1);
    s[..fringe].fill(0.0);
    s[deep - fringe..].fill(0.0);
    let lamp = |y: usize| (b.x.0..b.x.1).filter(|&x| p.at(x, y) == OUT).count() as f32 / n as f32;
    let l: Vec<f32> = (b.y.0..b.y.1).map(lamp).collect();
    // Perforations: a row where the lamp comes back again and again, in the outer third.
    let punched = |k: usize| {
        if !(l[k] > 0.2 && l[k] < 0.75) {
            return false;
        }
        // Holes come one after the other, all of a size: a dark thing in a picture does not.
        let holes = runs(&(b.x.0..b.x.1).map(|x| p.at(x, b.y.0 + k) == OUT).collect::<Vec<_>>(), 1, 0);
        let long = rank(holes.iter().map(|h| (h.1 - h.0) as f32).collect(), 0.5);
        let alike = holes.iter().filter(|h| ((h.1 - h.0) as f32 - long).abs() <= (long * 0.25).max(1.5)).count();
        holes.len() >= 4 && alike * 10 >= holes.len() * 6
    };
    let third = deep / 3;
    let low = (0..third).rev().find(|&k| punched(k) && punched(k.saturating_sub(1)));
    let high = (deep - third..deep).find(|&k| punched(k) && punched((k + 1).min(deep - 1)));
    if let (Some(a), Some(z)) = (low, high) {
        // The inner sides of a 35 mm film's perforations part by 25.4 mm, its picture 24 mm tall between them.
        let off = (z - a - 1) as f32 * 0.7 / 25.4;
        return Some(((b.y.0 + a + 1 + off.round() as usize, b.y.0 + z - off.round() as usize), true));
    }
    let (from, to) = (low.map_or(0, |a| a + 1), high.unwrap_or(deep));
    // The pictures' rows are those some picture is dense on; a line of edge print stands apart from them, in the rebate.
    let body = rank(s[from..to].to_vec(), 0.5);
    let on: Vec<bool> = s[from..to].iter().map(|v| *v > (body * 0.12).max(0.03)).collect();
    let held = runs(&on, 2, 1);
    let long = held.iter().map(|r| r.1 - r.0).max()?;
    let kept: Vec<_> = held.into_iter().filter(|r| (r.1 - r.0) * 8 > long).collect();
    let (top, bottom) = (from + kept.first()?.0, from + kept.last()?.1);
    (bottom > top + 12).then_some(((b.y.0 + top, b.y.0 + bottom), false))
}

pub(super) fn strip(p: &Plane, b: &Piece) -> Option<Strip> {
    let n = b.x.1 - b.x.0;
    if n < LEAST {
        return None;
    }
    let (rows, perforated) = band(p, b)?;
    let high = (rows.1 - rows.0) as f32;
    // Clear of the band's own ends, where a lean or a blur carries the rebate in.
    let margin = ((high * 0.03) as usize).max(1);
    let lines: Vec<usize> = (rows.0 + margin..rows.1 - margin).collect();
    let all = lines.len() as f32;
    let col = |x: usize| b.x.0 + x;
    let mut clear: Vec<f32> = (0..n).map(|x| lines.iter().filter(|&&y| !p.dense(col(x), y)).count() as f32 / all).collect();
    // The share of lines that turn from bare to dense just past x (`starts`), or from dense to bare just before it (`ends`).
    let turn = |x: usize, into: bool| {
        let r = 2usize;
        if x < r || x + r > n {
            return 0.0;
        }
        let hits = lines.iter().filter(|&&y| {
            let before = (x - r..x).map(|k| p.at(col(k), y)).fold(f32::MIN, f32::max);
            let after = (x..x + r).map(|k| p.at(col(k), y)).fold(f32::MIN, f32::max);
            let (bare, held) = if into { (before, after) } else { (after, before) };
            // The first column of the pair touching the edge is half of each: only the far one is asked bare.
            let far = if into { p.at(col(x - r), y) } else { p.at(col(x + r - 1), y) };
            held > SAME && far <= SAME && held - bare.min(far.max(0.0)) > SAME * 0.8
        });
        hits.count() as f32 / all
    };
    // A picture barely denser than the film still steps up from it all along its edge, once its lines are averaged.
    let mean: Vec<f32> = (0..n).map(|x| lines.iter().map(|&y| p.at(col(x), y).clamp(-0.05, 0.3)).sum::<f32>() / all).collect();
    let step = |x: usize, into: bool| {
        if x < 3 || x + 3 > n {
            return 0.0;
        }
        let (before, after) = ((mean[x - 3] + mean[x - 2]) / 2.0, (mean[x + 1] + mean[x + 2]) / 2.0);
        let (bare, held, at) = if into { (before, after, x - 3) } else { (after, before, x + 2) };
        if clear[at] > 0.96 { ((held - bare) / 0.05).clamp(0.0, 0.6) } else { 0.0 }
    };
    let mut starts: Vec<f32> = (0..=n).map(|x| turn(x, true).max(step(x, true))).collect();
    let mut ends: Vec<f32> = (0..=n).map(|x| turn(x, false).max(step(x, false))).collect();
    // The film's own ends, blurred into the holder, are no picture's.
    let fringe = ((high * FRINGE * 1.5) as usize).clamp(2, n / 8);
    for v in [&mut starts, &mut ends] {
        v[..=fringe].fill(0.0);
        v[n - fringe..].fill(0.0);
    }
    let (first, last) = (clear[fringe], clear[n - 1 - fringe]);
    clear[..fringe].fill(first);
    clear[n - fringe..].fill(last);
    // Looked for on columns gathered by `q`, then set to the pixel round what was found.
    let q = ((high / 64.0) as usize).max(1);
    let most = |v: &[f32]| v.chunks(q).map(|c| c.iter().copied().fold(0.0, f32::max)).collect::<Vec<_>>();
    let sums = gaps(&clear, &starts, &ends, high);
    let coarse = Columns {
        gaps: (0..=n.div_ceil(q)).map(|k| sums[(k * q).min(n)]).collect(),
        clear: clear.chunks(q).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect(),
        starts: most(&starts),
        ends: most(&ends),
        high: high / q as f32,
    };
    let fine = Columns { gaps: gaps(&clear, &starts, &ends, high), clear, starts, ends, high };
    Some(Strip { fine, coarse, q, rows, perforated, deep: (b.y.1 - b.y.0) as f32 })
}

/// A strip read once, its frames looked for in it at any format.
pub(super) struct Strip {
    fine: Columns,
    coarse: Columns,
    /// How many of the fine columns a coarse one gathers.
    q: usize,
    pub(super) rows: (usize, usize),
    perforated: bool,
    /// The film's own height, its rebates in.
    deep: f32,
}

/// The formats looked for, each a step apart: a frame's length over its height.
const RATIO: f32 = 1.018;
pub(super) const RATIOS: usize = 90;

fn ratio(k: usize) -> f32 {
    WIDTHS.start() * RATIO.powi(k as i32)
}

impl Strip {
    /// How far a frame's length over its height is from the nearest a camera makes.
    fn off(&self, ratio: f32) -> f32 {
        let formats: &[f32] = if self.perforated { &PERFORATED } else { &FORMATS };
        formats.iter().map(|f| (ratio / f).ln().abs()).fold(f32::MAX, f32::min)
    }

    /// How well a row of frames of each format says what the strip holds, and the gap it says it with.
    pub(super) fn scores(&self) -> Vec<(f32, f32)> {
        let by = if self.perforated { 0.02 } else { 0.035 };
        (0..RATIOS)
            .map(|k| {
                let off = self.off(ratio(k));
                let prior = 0.3 * ((off - by).max(0.0) / 0.03).min(4.0);
                let wide = (ratio(k) * self.coarse.high).round() as usize;
                let mut best = (OUT, GAP.0);
                let mut gap = GAP.0;
                while gap < GAP.1 {
                    if let Some((score, frames)) = tiled(&self.coarse, wide, gap * self.coarse.high) {
                        let score = score - prior * (frames.len() as f32).sqrt();
                        if score > best.0 {
                            best = (score, gap);
                        }
                    }
                    gap *= 1.22;
                }
                best
            })
            .collect()
    }

    /// The frames of the format `k`, `gap` apart, set to the pixel. Those that could be one picture are parted where the
    /// bare film between them is plain to see, or where the scans beside this one say so (`told`).
    pub(super) fn frames(&self, k: usize, gap: f32, told: bool) -> Option<Vec<(usize, usize)>> {
        let (n, wide) = (self.fine.clear.len(), ratio(k) * self.fine.high);
        let by = (wide * 0.03).max(self.q as f32);
        let tried = |wide: usize, by: f32| {
            let (score, frames) = tiled(&self.fine, wide.min(n), gap * self.fine.high * by)?;
            let off = self.off(wide as f32 / self.fine.high);
            let prior = if self.perforated { 0.4 } else { 0.16 } * ((off - 0.005).max(0.0) / 0.01).min(6.0);
            Some((score - prior * (frames.len() as f32).sqrt(), wide, by, frames))
        };
        // Every few pixels first, then each pixel round the best.
        let step = ((self.fine.high / 150.0) as usize).max(1);
        let mut all = Vec::new();
        for wide in ((wide - by) as usize..=(wide + by).ceil() as usize).step_by(step) {
            all.extend([0.84, 0.92, 1.0, 1.08, 1.17].into_iter().filter_map(|by| tried(wide, by)));
        }
        let (_, near, by, _) = all.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        let (near, by) = (*near, *by);
        if step > 1 {
            all.extend(((near + 1).saturating_sub(step)..near + step).filter_map(|wide| tried(wide, by)));
        }
        let best = all.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|b| (b.0, b.3));
        let frames = best?.1;
        let (from, to) = (frames[0].0, frames.last()?.1);
        let seen = |x: usize, v: &[f32]| v[x.saturating_sub(2)..(x + 3).min(v.len())].iter().copied().fold(0.0, f32::max);
        // Between two pictures every line is bare; an upright of one scene leaves some of them dense.
        let bare = |a: usize, b: usize| self.fine.clear[a..b].iter().sum::<f32>() > CLEAR * (b - a) as f32;
        let sure = |a: usize, b: usize| {
            let (end, start) = (seen(a, &self.fine.ends), seen(b, &self.fine.starts));
            if end.min(start) < 0.22 || !bare(a, b) { 0.0 } else { (end + start) / 2.0 }
        };
        let parted = frames.windows(2).map(|f| sure(f[0].1, f[1].0)).fold(1.0, f32::min);
        let one = frames.len() > 1 && !told && ((to - from) as f32) < ONE * self.deep && parted < 0.45;
        Some(if one { vec![(from, to)] } else { frames })
    }
}

/// What a strip's columns say: how bare each is, and how many of its lines turn dense or bare there.
struct Columns {
    clear: Vec<f32>,
    starts: Vec<f32>,
    ends: Vec<f32>,
    /// How much plain gap lies before each column, one at its middle.
    gaps: Vec<f32>,
    high: f32,
}

/// The plain gaps between two pictures, summed up to each column: bare from line to line, a picture ending at one side and
/// another starting at the other.
fn gaps(clear: &[f32], starts: &[f32], ends: &[f32], high: f32) -> Vec<f32> {
    let n = clear.len();
    let near = |v: &[f32], x: usize| v[x.saturating_sub(2)..(x + 3).min(v.len())].iter().copied().fold(0.0, f32::max);
    let mut sums = vec![0f32; n + 1];
    for (from, to) in runs(&clear.iter().map(|c| *c > 0.95).collect::<Vec<_>>(), (GAP.0 * high) as usize, 0) {
        let sure = near(ends, from).min(near(starts, to));
        if (to - from) as f32 <= GAP.1 * high && sure > 0.5 && from > 0 && to < n {
            sums[(from + to) / 2] = sure;
        }
    }
    let mut sum = 0.0;
    for s in &mut sums {
        sum += *s;
        *s = sum;
    }
    sums
}

/// The best row of frames `wide` pixels long over a strip's columns: every column no frame covers is bare film, but at the
/// strip's ends, where a scan may cut a frame.
fn tiled(c: &Columns, wide: usize, between: f32) -> Option<(f32, Vec<(usize, usize)>)> {
    let Columns { clear, starts, ends, gaps, high } = c;
    let high = *high;
    let peak = |v: &[f32], x: usize| v[x.saturating_sub(1)..(x + 2).min(v.len())].iter().copied().fold(0.0, f32::max);
    let n = clear.len();
    if wide > n || wide < 4 {
        return None;
    }
    let (least, most) = ((between * 0.72).max(1.0) as usize, (between * 1.4).max(2.0).ceil() as usize);
    // Dense columns no frame covers cost; the bare ones nothing.
    let cost: Vec<f32> = clear.iter().map(|c| (CLEAR - c).max(0.0) / CLEAR).collect();
    let mut sum = vec![0f32; n + 1];
    (0..n).for_each(|i| sum[i + 1] = sum[i] + cost[i]);
    let over = |a: usize, b: usize| sum[b] - sum[a];
    let inside: Vec<f32> = { let mut s = vec![0f32; n + 1]; (0..n).for_each(|i| s[i + 1] = s[i] + (1.0 - clear[i])); s };
    let per = 1.0 / high * 6.0;
    let edge = |at: usize| per * at as f32;
    // best[x]: a row of frames whose last ends at x.
    let mut best: Vec<Option<(f32, usize)>> = vec![None; n + 1];
    let none = usize::MAX;
    for x in wide..=n {
        let a = x - wide;
        let shown = (inside[x] - inside[a]) / wide as f32;
        let first = peak(starts, a).max(if a < 3 && clear[1] < 0.5 { 0.2 } else { 0.0 });
        let last = peak(ends, x).max(if x + 3 > n && clear[n - 2] < 0.5 { 0.2 } else { 0.0 });
        let own = first + last + 0.12 + (shown * 0.3).min(0.1) - 0.8 * (gaps[x] - gaps[a]);
        // The first frame: what lies before it is bare, or a frame the scan cuts, shorter than a whole one.
        let before = over(0, a);
        let cut = if a < wide { before.min(edge(0) + 0.35 + over(a.saturating_sub(least), a) * per) / 1.0 } else { before };
        let first = own - if before * per < 0.35 { before * per } else { cut.min(before * per) };
        let mut top = (first, none);
        for gap in least..=most.min(a) {
            let Some((s, _)) = best[a - gap] else { continue };
            let bare = over(a - gap, a);
            if bare > 0.25 * gap as f32 {
                continue;
            }
            let s = s + own - bare * per - { let off = (gap as f32 / between).ln(); 0.05 * off.abs() + 0.8 * off * off };
            if s > top.0 {
                top = (s, a - gap);
            }
        }
        best[x] = Some(top);
    }
    let last = |x: usize| {
        let after = over(x, n) * per;
        let cut = if n - x < wide { 0.35 + over(x, (x + least).min(n)) * per } else { after };
        after.min(cut)
    };
    let end = (wide..=n).filter(|&x| best[x].is_some()).max_by(|a, b| (best[*a].map_or(f32::MIN, |s| s.0) - last(*a)).total_cmp(&(best[*b].map_or(f32::MIN, |s| s.0) - last(*b))))?;
    let score = best[end]?.0 - last(end);
    let mut frames = Vec::new();
    let mut x = end;
    while let Some((_, before)) = best[x] {
        frames.push((x - wide, x));
        if before == none {
            break;
        }
        x = before;
    }
    frames.reverse();
    Some((score, frames))
}
