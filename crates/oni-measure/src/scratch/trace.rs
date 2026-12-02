//! A scratch followed from a click: the stretch of a path through it that lets the most light through, as far along the
//! film as it shows. A click on none, or beside a stronger line that would draw the path to itself, finds nothing.

use super::{Band, median, smooth};

/// The columns read together, over which a scratch stands out of the grain.
pub const CUT: usize = 60;
/// The rows either side of a click a path may reach.
pub const HALF: usize = 90;
/// How far off its line a click may fall, in pixels of the scan.
const SNAP: usize = 8;
/// The rows a path may move from a cut to the next: one allows too little for a scratch's own drift.
const DRIFT: usize = 2;
/// The least light a scratch all along the film lets through, in its cuts' own noise, averaged along it: 1.6 to 5.2 on
/// 22 scratches, under 1 on 95 % of clicks on clean film.
const STRENGTH: f64 = 1.4;
/// The share of the film such a scratch shows along at the least, faint on the rest: at 0.4 one shown on 44 % is lost.
const LONG: f64 = 0.3;
/// A cut shows when it and the `AROUND` on each side average this past `SHOWS`: one alone may be the grain's.
const SOLID: f64 = 0.3;
const AROUND: usize = 5;
/// What a row a path moves by from a cut to the next costs where its ends are told: grain leads it aside, a scratch
/// hardly moves. At 1 a scratch that drifts loses its own ends; in the search itself, 0.25 already loses the scratch.
const ASIDE: f64 = 0.5;
/// The light a cut must let through, in its own noise, to lengthen a stretch: a path that follows the grain gains less,
/// so it ends where its scratch does, and a faint cut between two bright ones is crossed.
const SHOWS: f64 = 1.25;
/// The light past `SHOWS` a stretch adds up to at the least and the most sensitive, its middle between them by ratio.
const ASKED: (f64, f64) = (40.0, 2.5);
/// The share of a path that is another line's, passing more than `BESIDE` rows off the click, at which it was drawn there.
const DRAWN: f64 = 0.2;
const BESIDE: usize = 10;
/// The rows off a row its ground is read on, above and below.
const ABOVE: std::ops::Range<isize> = -12..-5;
const BELOW: std::ops::Range<isize> = 6..13;
/// The cuts at each end of the film a path is carried over rather than searched: 240 columns, past a frame's rebate.
const ENDS: usize = 4;
/// The cuts a stretch is carried past where its scratch stops showing, for what it still holds of it.
const PAST: usize = 2;
/// The cuts left to the film's end within which a stretch is carried on to it.
const NEAR_END: usize = 8;
/// The rows at a band's edge no ground is read past.
const MARGIN: usize = 12;

/// For each cut and row, how much more light comes through than beside it, in the cut's noise; an edge of the picture,
/// whose two sides differ, counts for less.
fn field(band: &Band) -> Vec<Vec<f64>> {
    let rows = band.height();
    let cut = |k: usize| {
        let row = |y: usize| median(&mut (k * CUT..(k + 1) * CUT).map(|x| band.at(x, y)).collect::<Vec<_>>());
        let profile: Vec<f64> = (0..rows).map(row).collect();
        let mean = |y: usize, of: std::ops::Range<isize>| of.clone().map(|o| profile[(y as isize + o) as usize]).sum::<f64>() / of.len() as f64;
        let light: Vec<f64> = (MARGIN..rows - MARGIN - 1)
            .map(|y| {
                let (up, down) = (mean(y, ABOVE), mean(y, BELOW));
                profile[y] - (up + down) / 2.0 - 0.5 * (up - down).abs()
            })
            .collect();
        let middle = median(&mut light.clone());
        let noise = (median(&mut light.iter().map(|l| (l - middle).abs()).collect::<Vec<_>>()) / super::MEDIAN_SHARE).max(1e-3);
        light.iter().map(|l| (l / noise).clamp(-3.0, 6.0)).collect()
    };
    (0..band.width / CUT).map(cut).collect()
}

/// The light past `SHOWS` a stretch adds up to before it is taken for a scratch, for a `sensitivity` from 0 to 1.
pub fn asked(sensitivity: f64) -> f64 {
    ASKED.0 * (ASKED.1 / ASKED.0).powf(sensitivity.clamp(0.0, 1.0))
}

/// The best line that ends on each row of each cut, its sum and the row it came from, none where it starts; `cuts` in
/// the order it runs.
struct Ways {
    sums: Vec<Vec<f64>>,
    from: Vec<Vec<Option<usize>>>,
}

/// `open`, a line starts wherever what leads to it adds nothing; else at the film's end.
fn ways(field: &[Vec<f64>], cuts: impl Iterator<Item = usize>, open: bool) -> Ways {
    let rows = field[0].len();
    let mut w = Ways { sums: field.to_vec(), from: vec![vec![None; rows]; field.len()] };
    let mut before: Option<usize> = None;
    for k in cuts {
        if let Some(b) = before {
            for y in 0..rows {
                let reach = y.saturating_sub(DRIFT)..(y + DRIFT + 1).min(rows);
                let best = reach.max_by(|&i, &j| w.sums[b][i].total_cmp(&w.sums[b][j])).expect("a row in reach");
                if !open || w.sums[b][best] > 0.0 {
                    w.sums[k][y] = field[k][y] + w.sums[b][best];
                    w.from[k][y] = Some(best);
                }
            }
        }
        before = Some(k);
    }
    w
}

/// The stretch through row `y` of cut `k`: its first cut and a row a cut.
fn through(left: &Ways, right: &Ways, k: usize, y: usize) -> (usize, Vec<usize>) {
    let mut path = vec![y];
    let (mut c, mut at) = (k, y);
    while let Some(row) = left.from[c][at] {
        (c, at) = (c - 1, row);
        path.push(row);
    }
    let first = c;
    path.reverse();
    (c, at) = (k, y);
    while let Some(row) = right.from[c][at] {
        (c, at) = (c + 1, row);
        path.push(row);
    }
    (first, path)
}

/// A scratch followed along a band, as far as it shows: its points, a column and its row each, and the light past
/// `SHOWS` it adds up to.
#[derive(Clone, Debug, PartialEq)]
pub struct Traced {
    pub points: Vec<(f64, f64)>,
    pub strength: f64,
}

/// The scratch along `band`'s width through a click at column `x` and row `y`; none when no stretch of a line there
/// lets through as much light as `asked`.
pub fn traced(band: &Band, x: f64, y: f64, asked: f64) -> Option<Traced> {
    let rows = band.height();
    if band.width < 4 * CUT || rows < 4 * MARGIN || !(x >= 0.0 && x < band.width as f64 && y >= 0.0 && y < rows as f64) {
        return None;
    }
    let mut field = field(band);
    let k = ((x / CUT as f64) as usize).min(field.len() - 1);
    let at = y.round() as isize - MARGIN as isize;
    let long = line(&field, k, at, false).filter(|l| l.light >= STRENGTH * field.len() as f64);
    field.iter_mut().flatten().for_each(|v| *v -= SHOWS);
    // A scratch all along the film fades in places and is followed through them; any other, as far as it shows.
    let long = long.and_then(|l| {
        let gains: Vec<f64> = l.rows.iter().enumerate().map(|(c, &y)| field[c][y]).collect();
        let light = run(&gains, |_| 0.0).0;
        (solid(&gains) as f64 >= LONG * field.len() as f64).then_some(Line { light, ..l })
    });
    let found = long.or_else(|| line(&field, k, at, true).and_then(|l| steady(&field, l, k))).filter(|l| l.light >= asked)?;
    Some(Traced { points: stretched(band, found.first, &found.rows), strength: found.light })
}

/// A line on a field: its first cut, a row a cut and what it adds up to.
struct Line {
    first: usize,
    rows: Vec<usize>,
    light: f64,
}

/// The best line through a click at cut `k` and row `at`, from end to end or, `open`, the best stretch of one. None
/// where the click is drawn to another.
fn line(field: &[Vec<f64>], k: usize, at: isize, open: bool) -> Option<Line> {
    let (cuts, inner) = (field.len(), field[0].len());
    let (left, right) = (ways(field, 0..cuts, open), ways(field, (0..cuts).rev(), open));
    let total = |k: usize, y: usize| left.sums[k][y] + right.sums[k][y] - field[k][y];
    let near = (at - SNAP as isize).max(0) as usize..(at + SNAP as isize + 1).clamp(0, inner as isize) as usize;
    let row = near.max_by(|&i, &j| total(k, i).total_cmp(&total(k, j)))?;
    let (first, rows) = through(&left, &right, k, row);
    // The strongest line of the band: one passing elsewhere than the click or short of it, yet sharing the path, drew it.
    let all = (0..cuts).flat_map(|c| (0..inner).map(move |y| (c, y)));
    let (best_cut, best) = all.max_by(|a, b| total(a.0, a.1).total_cmp(&total(b.0, b.1)))?;
    let (start, other) = through(&left, &right, best_cut, best);
    let of_other = |c: usize| c.checked_sub(start).and_then(|i| other.get(i)).copied();
    let shared = rows.iter().enumerate().filter(|(i, a)| of_other(first + i).is_some_and(|b| a.abs_diff(b) <= DRIFT)).count();
    let elsewhere = of_other(k).is_none_or(|b| (b as isize - at).unsigned_abs() > BESIDE);
    let drawn = shared as f64 >= DRAWN * rows.len() as f64 && elsewhere;
    (!drawn).then(|| Line { first, rows, light: total(k, row) })
}

/// How many cuts show on their neighbourhood, less the `AROUND` a bright one lends to each side.
fn solid(gains: &[f64]) -> usize {
    let mean = |c: usize| {
        let around = &gains[c.saturating_sub(AROUND)..(c + AROUND + 1).min(gains.len())];
        around.iter().sum::<f64>() / around.len() as f64
    };
    (0..gains.len()).filter(|&c| mean(c) > SOLID).count().saturating_sub(2 * AROUND)
}

/// `l` without the ends where it wanders as a path led by the grain does; none where the click at cut `k` lies past
/// them, led to a scratch it is not on. What it lets through stays: the ends only tell where a scratch runs.
fn steady(field: &[Vec<f64>], l: Line, k: usize) -> Option<Line> {
    let gains: Vec<f64> = l.rows.iter().enumerate().map(|(i, &y)| field[l.first + i][y]).collect();
    let (_, kept) = run(&gains, |i| ASIDE * l.rows[i].abs_diff(l.rows[i - 1]) as f64);
    let on = (l.first + kept.start).saturating_sub(PAST)..l.first + kept.end + PAST;
    on.contains(&k).then(|| Line { first: l.first + kept.start, rows: l.rows[kept].to_vec(), light: l.light })
}

/// The run of `gains` that adds up to the most, each but its first less its `cost`: its sum and where it lies.
fn run(gains: &[f64], cost: impl Fn(usize) -> f64) -> (f64, std::ops::Range<usize>) {
    let (mut best, mut sum, mut from) = ((0.0, 0..0), 0.0, 0);
    for (i, gain) in gains.iter().enumerate() {
        (sum, from) = if sum > 0.0 { (sum + gain - cost(i), from) } else { (*gain, i) };
        if sum > best.0 {
            best = (sum, from..i + 1);
        }
    }
    best
}

/// The points of the stretch that starts at cut `first`, carried past its ends, and on to the film's where it nears one.
fn stretched(band: &Band, first: usize, path: &[usize]) -> Vec<(f64, f64)> {
    let left = band.width / CUT - first - path.len();
    let more = |room: usize| if room <= NEAR_END { room } else { PAST };
    let (before, after) = (more(first), more(left));
    let row = |y: usize| (y + MARGIN) as f64;
    let rows: Vec<f64> = std::iter::repeat_n(row(path[0]), before)
        .chain(path.iter().map(|y| row(*y)))
        .chain(std::iter::repeat_n(row(path[path.len() - 1]), after))
        .collect();
    // The film along the stretch alone, whole to the last column where it ends there.
    let from = (first - before) * CUT;
    let to = if after == left { band.width } else { from + rows.len() * CUT };
    let part = Band { width: to - from, log: (0..band.height()).flat_map(|y| (from..to).map(move |x| band.at(x, y))).collect() };
    // What is carried: the film's own ends, and what lies past the stretch.
    let over = |added: usize, room: usize| if added == room { added.max(ENDS) } else { added };
    let path = carried(&part, centred(&part, &rows), [over(before, first), over(after, left)]);
    points(&part, &path).into_iter().map(|(x, y)| (x + from as f64, y)).collect()
}

/// How far off `place`'s line, over `columns`, the middle of the light about it lies, a row at most; none where too
/// little comes through to tell.
fn off(band: &Band, columns: std::ops::Range<usize>, place: &dyn Fn(usize) -> f64) -> Option<f64> {
    let (count, rows) = (columns.len() as f64, band.height() as isize);
    let mean = |o: isize| columns.clone().map(|x| band.at(x, (place(x).round_ties_even() as isize + o).clamp(0, rows - 1) as usize)).sum::<f64>() / count;
    let ground = (8..=12).map(|o| mean(o) + mean(-o)).sum::<f64>() / 10.0;
    let light: Vec<f64> = (-3..=3).map(|o| (mean(o) - ground - 0.02).max(0.0)).collect();
    let sum: f64 = light.iter().sum();
    let middle = || light.iter().zip(-3..=3).map(|(l, o)| l * f64::from(o)).sum::<f64>() / sum;
    let part = || columns.clone().map(|x| place(x) - place(x).round_ties_even()).sum::<f64>() / count;
    (sum >= 0.05).then(|| (middle() - part()).clamp(-1.0, 1.0))
}

/// The path with as many of its first and last cuts as `ends` says carried on from the others: a path follows the grain
/// there. Each cut keeps the line's slope but where the light about it says otherwise.
fn carried(band: &Band, mut path: Vec<f64>, ends: [usize; 2]) -> Vec<f64> {
    let n = path.len();
    // Two cuts of the line at least, or nothing tells its slope.
    let Some(line) = n.checked_sub(ends[0] + ends[1]).filter(|line| *line >= 2) else { return path };
    let span = ENDS.min(line - 1);
    for (from, back) in [(ends[0], false), (ends[1], true)] {
        let at = |i: usize| if back { n - 1 - i } else { i };
        let way = if back { 1.0 } else { -1.0 };
        let slope = ((path[at(from)] - path[at(from + span)]) / (span * CUT) as f64).clamp(-0.03, 0.03) * way;
        for i in (0..from).rev() {
            let (k, guess) = (at(i), path[at(i + 1)] + slope * way * CUT as f64);
            let middle = k as f64 * CUT as f64 + CUT as f64 / 2.0;
            let place = |x: usize| guess + slope * (x as f64 - middle);
            path[k] = guess + off(band, k * CUT..((k + 1) * CUT).min(band.width), &place).unwrap_or(0.0);
        }
    }
    path
}

/// A row for each cut, moved to the middle of the light about it, a cut that strays from its neighbours set on them.
fn centred(band: &Band, path: &[f64]) -> Vec<f64> {
    let middle = CUT as f64 / 2.0;
    let mut path = path.to_vec();
    for _ in 0..3 {
        let place = |x: usize| {
            let at = ((x as f64 - middle) / CUT as f64).clamp(0.0, (path.len() - 1) as f64);
            let (i, t) = ((at as usize).min(path.len() - 2), at - (at as usize).min(path.len() - 2) as f64);
            path[i] * (1.0 - t) + path[i + 1] * t
        };
        let moved: Vec<f64> = (0..path.len())
            .map(|k| path[k] + off(band, (k * CUT).saturating_sub(15)..((k + 1) * CUT + 15).min(band.width), &place).unwrap_or(0.0))
            .collect();
        let last = moved.len() as isize - 1;
        let around = |k: usize| median(&mut [-2isize, -1, 0, 1, 2].map(|o| moved[(k as isize + o).clamp(0, last) as usize]));
        let kept: Vec<f64> = (0..moved.len()).map(|k| if (moved[k] - around(k)).abs() > 1.2 { around(k) } else { moved[k] }).collect();
        path = smooth(&kept, 1);
    }
    path
}

/// The path as points along the band: a cut's middle each, then its two ends, where its last slope leads.
fn points(band: &Band, path: &[f64]) -> Vec<(f64, f64)> {
    let middle = CUT as f64 / 2.0;
    let mut points: Vec<(f64, f64)> = path.iter().enumerate().map(|(k, &y)| (k as f64 * CUT as f64 + middle, y)).collect();
    // A scratch drifts by a hundredth of a row a column at most: past it a slope is the noise of two cuts.
    let led = |(x0, y0): (f64, f64), (x1, y1): (f64, f64), x: f64| y0 + ((y0 - y1) / (x0 - x1)).clamp(-0.01, 0.01) * (x - x0);
    let (n, width) = (points.len(), band.width as f64);
    let (first, last) = (led(points[0], points[4.min(n - 1)], 0.0), led(points[n - 1], points[n - 1 - 4.min(n - 1)], width));
    let rows = band.height() as f64 - 1.0;
    points.insert(0, (0.0, first.clamp(0.0, rows)));
    points.push((width, last.clamp(0.0, rows)));
    points
}

#[cfg(test)]
mod tests;
