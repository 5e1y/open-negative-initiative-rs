//! The bare film by its shape: a flat band outside the straight sides of the picture, denser film inside them.

use super::grid::{Grid, SIDES, Tone, density, distance, largest, light, median_tone, minus, quantile, reduced, smallest};
use super::{Film, Found, Scan};

const SIDE: usize = 520;
/// How far a film lies askew in its holder, up to three degrees; the straightest wins a tie.
const SLOPES: [f64; 11] = [0.0, -0.01, 0.01, -0.02, 0.02, -0.03, 0.03, -0.04, 0.04, -0.05, 0.05];
/// How far one tone reads along a side: the grain left, and the lamp's fall-off.
const SAME: f32 = 0.04;
/// The least step from the bare film to a picture seen as an edge.
const STEP: f32 = 0.045;
/// The density over the bare film past which it is a holder: a picture tops near it.
const HOLDER: f32 = 2.0;
/// The density between neighbours past which the grain hides a flat tone.
const GRAIN: f32 = 0.02;
/// The density between neighbours under which it is no film's grain but an even lamp.
const STILL: f32 = 0.002;
/// The density under the decode's white where the sensor is at its ceiling.
const CLIPPED: f32 = 0.012;
/// What a colour mask holds back from one channel more than from another.
const MASK: f32 = 0.15;
/// Where the picture's sides are sought, in shares of the lit part of the scan, and how far either way.
const BORDER: f64 = 0.09;
const REACH: f64 = 0.1;

/// The fewest rows an edge is told on: over fewer, the grain alone draws one.
const ROWS: usize = 60;

/// The best straight edge found on one side: the share of it that is one, its distance from the scan's border, its slope,
/// how much of it bare film runs along and the rows it was sought over.
#[derive(Clone, Copy, Default)]
struct Edge {
    share: f32,
    at: usize,
    slope: f64,
    bare: f32,
    rows: usize,
}

impl Edge {
    fn stands(&self) -> bool {
        self.share >= 0.55 && self.bare >= 0.45 && self.at >= 4 && self.rows >= ROWS
    }

    fn proof(&self) -> f32 {
        self.share * self.bare
    }

    /// Its column at `row`, `half` the rows' count: the slope turns about their middle.
    fn column(&self, row: usize, half: f64) -> i64 {
        (self.at as f64 + self.slope * (row as f64 - half)).round_ties_even() as i64
    }
}

/// A flat tone tried as the bare film: how many sides hold it, and what they say of it.
struct Tried {
    tone: Tone,
    sides: usize,
    proof: f32,
    best: f32,
    /// The most its sides' own tones differ.
    spread: f32,
    /// In shares of the lit part.
    at: [f64; 2],
}

/// The bare film `scan` holds along the picture's sides, sure once the lamp is told from it; none where no side holds any.
pub fn read(scan: &Scan, film: Film) -> Option<Found> {
    let (small, k) = reduced(scan, SIDE);
    let whole = small.map(density);
    let (x, y) = lit(&whole);
    let mut dense = whole.cut(x.clone(), y.clone());
    if film == Film::Silver || grained(&dense) {
        dense = smoothed(&dense);
    }
    let tried: Vec<Tried> = tones(&dense).into_iter().filter_map(|t| along(&dense, t)).collect();
    let (tried, sure) = chosen(tried, film)?;
    let (width, height) = (scan.width as f64 / k as f64, scan.height as f64 / k as f64);
    let at = [(x.start as f64 + tried.at[0] * x.len() as f64) / width, (y.start as f64 + tried.at[1] * y.len() as f64) / height];
    let sure = sure && !(film == Film::Silver && still(scan, tried.tone));
    Some(Found { scan: 0, tone: tried.tone, at, sure })
}

/// The lit part of the scan, the opaque holder round it left out.
fn lit(dense: &Grid<Tone>) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let lights = dense.map(light);
    let whole = (0..dense.width, 0..dense.height);
    let Some(brightest) = quantile(&mut lights.values.clone(), 0.99) else { return whole };
    let held = |lines: &Grid<f32>| {
        let open = |y: &usize| quantile(&mut lines.values[y * lines.width..][..lines.width].to_vec(), 0.8).is_some_and(|v| v > brightest - HOLDER * 0.75);
        let lit: Vec<usize> = (0..lines.height).filter(open).collect();
        (lit.len() > 40).then(|| lit[0]..lit[lit.len() - 1] + 1)
    };
    match (held(&lights.turned(2)), held(&lights)) {
        (Some(x), Some(y)) => (x, y),
        _ => whole,
    }
}

/// Whether the grain of the lightest part hides a flat tone.
fn grained(dense: &Grid<Tone>) -> bool {
    let lights = dense.map(light);
    let Some(bright) = quantile(&mut lights.values.clone(), 0.6) else { return false };
    let mut steps: Vec<f32> = (0..dense.height)
        .flat_map(|y| (1..dense.width).map(move |x| (x, y)))
        .filter(|(x, y)| lights.at(*x, *y) > bright)
        .map(|(x, y)| distance(dense.at(x, y), dense.at(x - 1, y)))
        .collect();
    quantile(&mut steps, 0.5).is_some_and(|m| m > GRAIN)
}

/// Each cell the mean of the three by three round it.
fn smoothed(dense: &Grid<Tone>) -> Grid<Tone> {
    let line = |g: &Grid<Tone>| {
        Grid::of(g.width, g.height, |x, y| {
            let (a, b, c) = (g.at(x.saturating_sub(1), y), g.at(x, y), g.at((x + 1).min(g.width - 1), y));
            [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0)
        })
    };
    line(&line(dense).turned(2)).turned(2)
}

/// The flat tones the scan holds, the lightest six: the peaks of its flat cells' lightness, a hundredth of density apart.
fn tones(dense: &Grid<Tone>) -> Vec<Tone> {
    const BINS: usize = 130;
    let steps = Grid::of(dense.width, dense.height, |x, y| {
        let to = |x: usize, y: usize, here: Tone| distance(dense.at(x, y), here);
        let here = dense.at(x, y);
        let across = to(x.saturating_sub(1), y, here).max(to((x + 1).min(dense.width - 1), y, here));
        across.max(to(x, y.saturating_sub(1), here)).max(to(x, (y + 1).min(dense.height - 1), here))
    });
    let flat: Vec<Tone> = dense.values.iter().zip(&steps.values).filter(|(_, s)| **s < 0.035).map(|(t, _)| *t).collect();
    if flat.len() < 50 {
        return Vec::new();
    }
    let mut lights: Vec<f32> = flat.iter().map(|t| light(*t)).collect();
    let Some(top) = quantile(&mut lights, 0.999).map(|v| v + 0.05) else { return Vec::new() };
    let mut counts = [0u32; BINS];
    for l in &lights {
        let bin = ((top - l) * 100.0).floor();
        if (0.0..BINS as f32).contains(&bin) {
            counts[bin as usize] += 1;
        }
    }
    // Ninths of a cell, so two peaks of one height compare exactly.
    let weighted = |i: usize| counts[i - 2] + 2 * counts[i - 1] + 3 * counts[i] + 2 * counts[i + 1] + counts[i + 2];
    let heights: Vec<u32> = (0..BINS).map(|i| if (2..BINS - 2).contains(&i) { weighted(i) } else { 0 }).collect();
    let mut out: Vec<Tone> = Vec::new();
    for i in 2..BINS - 2 {
        let peak = heights[i] > 0 && heights[i - 2..=i + 2].iter().all(|h| *h <= heights[i]);
        if !peak || heights[i] as f32 / 3.0 <= 0.001 * dense.values.len() as f32 {
            continue;
        }
        let middle = top - (i as f32 + 0.5) * 0.01;
        let Some(tone) = median_tone(flat.iter().copied().filter(|t| (light(*t) - middle).abs() < 0.015)) else { continue };
        let near = || flat.iter().copied().filter(|t| distance(*t, tone) < SAME);
        let tone = if near().count() > 20 { median_tone(near()).unwrap_or(tone) } else { tone };
        if out.iter().all(|t| distance(*t, tone) > 0.02) {
            out.push(tone);
        }
    }
    out.truncate(6);
    out
}

/// The straightest edge of one side turned to the left, bare film outside it and denser film inside, `from` to `to` columns in.
fn edge(bare: &Grid<bool>, picture: &Grid<bool>, columns: (f64, f64)) -> Edge {
    let (w, h) = (bare.width, bare.height);
    let (from, to) = ((BORDER * h as f64) as usize, ((1.0 - BORDER) * h as f64) as usize);
    let half = (to - from) as f64 / 2.0;
    let outside = |x: usize, y: usize| bare.at(x - 1, y) && bare.at(x - 2, y);
    let inside = |x: usize, y: usize| picture.at(x + 2, y) && (picture.at(x + 1, y) || picture.at(x + 3, y));
    let steps: Vec<(f64, f64)> = (from..to)
        .flat_map(|y| (2..w.saturating_sub(3)).map(move |x| (x, y)))
        .filter(|(x, y)| outside(*x, *y) && inside(*x, *y))
        .map(|(x, y)| (x as f64, (y - from) as f64))
        .collect();
    let mut best = Edge::default();
    for slope in SLOPES {
        let mut counts = vec![0u32; w + 2];
        for (x, y) in &steps {
            let foot = (x - slope * (y - half)).round_ties_even();
            if foot >= columns.0.max(0.0) && foot <= columns.1.min(w as f64 - 1.0) {
                counts[foot as usize] += 1;
            }
        }
        let wide = |x: usize| counts[x] + if (1..=w).contains(&x) { counts[x - 1] + counts[x + 1] } else { 0 };
        let Some(at) = (0..w + 2).rev().max_by_key(|x| wide(*x)) else { continue };
        let share = (wide(at) as f32 / (to - from) as f32).min(1.0);
        if share > best.share {
            let found = Edge { share, at, slope, bare: 0.0, rows: to - from };
            let run = (from..to).filter(|y| {
                let x = found.column(y - from, half).clamp(1, w as i64 - 1) as usize;
                let held = |x: usize| x >= 2 && outside(x, *y);
                held(x) || held(x - 1)
            });
            best = Edge { bare: run.count() as f32 / (to - from) as f32, ..found };
        }
    }
    best
}

/// `tone` tried as the bare film on the four sides; none where no side holds it, or where the picture holds a lighter one.
fn along(dense: &Grid<Tone>, tone: Tone) -> Option<Tried> {
    let (w, h) = (dense.width, dense.height);
    // Densities over the bare film, its light being the greater.
    let over = dense.map(|t| minus(tone, t));
    let bare = over.map(|d| largest(d.map(f32::abs)) < SAME);
    let picture = over.map(|d| (STEP..HOLDER).contains(&light(d)) && smallest(d) > -SAME);
    let edges: Vec<Edge> = (0..SIDES)
        .map(|side| {
            let (bare, picture) = (bare.turned(side), picture.turned(side));
            let (middle, reach) = (BORDER * bare.width as f64, REACH * bare.width as f64);
            edge(&bare, &picture, (middle - reach, middle + reach))
        })
        .collect();
    // The picture inside the edges found, the border's own place standing for the others.
    let inner = |side: usize| {
        let along = if side < 2 { w } else { h };
        if edges[side].stands() { edges[side].at + 3 } else { (BORDER * along as f64 + 0.02 * w.max(h) as f64) as usize }
    };
    let (left, top) = (inner(0), inner(2));
    let held = over.cut(left..w.saturating_sub(inner(1)).max(left + 1).min(w), top..h.saturating_sub(inner(3)).max(top + 1).min(h));
    let lighter = held.values.iter().filter(|d| largest(**d) < -SAME).count() as f32 / held.values.len().max(1) as f32;
    if lighter > 0.02 {
        return None;
    }
    let mut votes: Vec<(Tone, usize)> = Vec::new();
    let mut at = [0.5; 2];
    for (side, edge) in edges.iter().enumerate().filter(|(_, e)| e.stands()) {
        let (dense, bare) = (dense.turned(side), bare.turned(side));
        let (from, to) = ((BORDER * dense.height as f64) as usize, ((1.0 - BORDER) * dense.height as f64) as usize);
        let half = (to - from) as f64 / 2.0;
        let band: Vec<Tone> = (from..to)
            .flat_map(|y| (1..7).map(move |out| (edge.column(y - from, half) - out, y)))
            .filter(|(x, y)| (0..dense.width as i64).contains(x) && bare.at(*x as usize, *y))
            .map(|(x, y)| dense.at(x as usize, y))
            .collect();
        let Some(tone) = median_tone(band.iter().copied()) else { continue };
        if votes.iter().all(|(_, n)| *n < band.len()) {
            let (x, y) = ((edge.at.saturating_sub(2) as f64 + 0.5) / dense.width as f64, ((from + to) as f64 / 2.0 + 0.5) / dense.height as f64);
            at = [[x, y], [1.0 - x, y], [y, x], [y, 1.0 - x]][side];
        }
        votes.push((tone, band.len()));
    }
    let n = votes.iter().map(|v| v.1).sum::<usize>() as f32;
    let ends = |c: usize| votes.iter().map(|v| v.0[c]).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    (!votes.is_empty()).then(|| Tried {
        tone: [0, 1, 2].map(|c| votes.iter().map(|(t, k)| t[c] * *k as f32).sum::<f32>() / n),
        sides: edges.iter().filter(|e| e.stands()).count(),
        proof: edges.iter().filter(|e| e.stands()).map(Edge::proof).sum(),
        best: edges.iter().map(Edge::proof).fold(0.0, f32::max),
        spread: largest([0, 1, 2].map(|c| ends(c).1 - ends(c).0)),
        at,
    })
}

/// Whether the lighter tone `a` is the lamp past the film of bare tone `b`: at the sensor's ceiling, bluer by the colour
/// mask, or on one side alone.
fn lamp(a: &Tried, b: &Tried, film: Film) -> bool {
    let step = minus(a.tone, b.tone);
    smallest(a.tone) > -CLIPPED
        || match film {
            Film::Colour => largest(step) - smallest(step) >= MASK,
            Film::Silver => b.sides > 1 && (a.sides == 1 || smallest(a.tone) > -2.0 * CLIPPED),
        }
}

/// The lightest tone holding straight sides once the lamp is set aside, and whether its proof is whole.
fn chosen(mut tried: Vec<Tried>, film: Film) -> Option<(Tried, bool)> {
    tried.sort_by(|a, b| light(b.tone).total_cmp(&light(a.tone)));
    let all = tried.len();
    while tried.len() > 1 && tried[1..].iter().any(|b| lamp(&tried[0], b, film) && b.proof >= 0.8 * tried[0].proof.min(1.5)) {
        tried.remove(0);
    }
    let first = tried.first().filter(|t| smallest(t.tone) <= -CLIPPED)?;
    let under = |t: &Tried, of: &Tried| light(of.tone) - light(t.tone);
    // One strip alone may be the lamp or the picture: a denser tone whose sides are whole wins over it.
    let whole = if first.sides == 1 { tried.iter().position(|t| t.sides > 1 && under(t, first) < 0.15) } else { None };
    let held = whole.unwrap_or(0);
    let base = &tried[held];
    let straight = base.best >= 0.95;
    let framed = base.sides >= 2 && base.proof >= 1.2 && (straight || base.sides == SIDES) && base.spread <= 0.06;
    let masked = |t: &Tried| film == Film::Colour && largest(minus(base.tone, t.tone)) - smallest(minus(base.tone, t.tone)) >= MASK;
    let sure = match film {
        // The lamp seen beside it, bluer by the mask: one whole side is enough.
        Film::Colour if tried.len() < all && straight => true,
        // A film and its lamp, or a frame in the picture: without a mask between them, nothing tells which.
        _ => {
            let from = if film == Film::Colour { 2.0 * SAME } else { SAME };
            framed && !tried.iter().any(|t| t.sides > 1 && (from..0.8).contains(&under(t, base)) && !masked(t))
        }
    };
    Some((tried.swap_remove(held), sure))
}

/// Whether `tone` lies too still on `scan` to be film: silver's grain never does, an even lamp's light does.
fn still(scan: &Scan, tone: Tone) -> bool {
    let (mut steps, mut seen) = (0.0f64, 0usize);
    for row in scan.pixels.chunks_exact(scan.width).step_by(3) {
        let greens: Vec<f32> = row.iter().map(|p| density(*p)[1]).collect();
        for w in greens.windows(3).filter(|w| w.iter().all(|v| (v - tone[1]).abs() < 1.5 * SAME)) {
            steps += f64::from((w[0] + w[2] - 2.0 * w[1]).abs());
            seen += 1;
        }
    }
    seen > 0 && steps / (seen as f64) < f64::from(STILL)
}
