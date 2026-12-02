//! A long scratch's repair: the light it lets through, read as a share of the silver it took, fitted along its
//! path and taken away, so the film's own detail and grain stay. It writes nothing and invents no pixel.

pub mod base;
pub mod trace;

/// How far off its path a scratch is repaired, in pixels of the scan.
pub const REACH: f64 = 4.5;
/// The film beside a scratch its tone is read on, in pixels off the path: past its light, close enough to share it.
const FLANK: (f64, f64) = (6.0, 12.0);
/// The columns fitted together: shorter pieces fit the grain, longer ones miss how the scratch varies.
pub const PIECE: usize = 30;
/// The least silver a scratch is measured on, in natural log light over the bare film: at 0.05 the share divides by
/// almost nothing and the smoothing carries that error into the picture.
pub const SILVER: f64 = 0.1;
/// The fewest columns with silver that make a piece.
const FEWEST: usize = 10;
/// The columns either side the flanks' tone is averaged over, below a piece's own length.
const SMOOTH: usize = 7;
/// The columns a repair fades out over where its path ends within the film, past where the scratch shows.
const FADE: f64 = 60.0;
/// What a piece's smoothing leaves of its noise: the root of the squares of its three weights.
const SMOOTHED: f64 = 0.61;
/// The normal deviation's share of the median one.
const MEDIAN_SHARE: f64 = 0.6745;

/// One channel of a band of the scan about a scratch, as natural log light in rows.
pub struct Band {
    pub width: usize,
    pub log: Vec<f64>,
}

impl Band {
    pub fn height(&self) -> usize {
        self.log.len() / self.width.max(1)
    }

    fn at(&self, x: usize, y: usize) -> f64 {
        self.log[y * self.width + x]
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// The mean over `k` values either side, the ends repeated.
fn smooth(v: &[f64], k: usize) -> Vec<f64> {
    let (k, last) = (k as isize, v.len() as isize - 1);
    (0..=last).map(|i| (-k..=k).map(|o| v[(i + o).clamp(0, last) as usize]).sum::<f64>() / (2 * k + 1) as f64).collect()
}

/// The film's own tone beside the path in each column; none where the band holds no row of it.
fn flanks(band: &Band, path: &[f64]) -> Option<Vec<f64>> {
    let mean = |x: usize| {
        let beside = |y: &usize| (FLANK.0..=FLANK.1).contains(&(*y as f64 - path[x]).abs());
        let (sum, n) = (0..band.height()).filter(beside).fold((0.0, 0), |(s, n), y| (s + band.at(x, y), n + 1));
        (n > 0).then(|| sum / f64::from(n))
    };
    (0..band.width).map(mean).collect()
}

/// The width of the scratch's light across it, a normal curve's: the one nearest its median profile on film with silver.
fn spread(band: &Band, path: &[f64], flank: &[f64], silver: &[bool]) -> f64 {
    let (tone, rows) = (smooth(flank, 3), band.height() as isize);
    let mut profile = [0.0; 9];
    for (i, p) in profile.iter_mut().enumerate() {
        let row = |x: usize| (path[x].round_ties_even() as isize + i as isize - 4).clamp(0, rows - 1) as usize;
        let mut excess: Vec<f64> = (0..band.width).filter(|&x| silver[x]).map(|x| band.at(x, row(x)) - tone[x]).collect();
        *p = median(&mut excess);
    }
    let ground = median(&mut [profile[0], profile[1], profile[7], profile[8]]);
    let off = |sigma: f64| {
        let curve: [f64; 9] = std::array::from_fn(|i| (-(i as f64 - 4.0).powi(2) / 2.0 / (sigma * sigma)).exp());
        let dot = |a: &dyn Fn(usize) -> f64, b: &dyn Fn(usize) -> f64| (0..9).map(|i| a(i) * b(i)).sum::<f64>();
        let (p, c) = (|i: usize| profile[i] - ground, |i: usize| curve[i]);
        let amount = dot(&p, &c) / dot(&c, &c);
        (0..9).map(|i| (p(i) - amount * c(i)).powi(2)).sum::<f64>()
    };
    (0..=30).map(|i| 0.5 + 0.05 * f64::from(i)).min_by(|a, b| off(*a).total_cmp(&off(*b))).expect("thirty-one widths")
}

/// `a x = b` for three unknowns, by elimination on the largest pivot; none when no single answer fits.
fn solved(mut a: [[f64; 4]; 3]) -> Option<[f64; 3]> {
    for c in 0..3 {
        let top = (c..3).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).expect("a row left");
        a.swap(c, top);
        if a[c][c].abs() < 1e-12 {
            return None;
        }
        for r in (0..3).filter(|&r| r != c) {
            let share = a[r][c] / a[c][c];
            for k in c..4 {
                a[r][k] -= share * a[c][k];
            }
        }
    }
    Some([0, 1, 2].map(|i| a[i][3] / a[i][i]))
}

/// How much light lies at `d` off the path: its amount, then what a small error of its place and of its width adds.
fn light(d: f64, sigma: f64) -> [f64; 3] {
    if d.abs() > REACH {
        return [0.0; 3];
    }
    let curve = (-d * d / 2.0 / (sigma * sigma)).exp();
    [curve, curve * d, curve * (d * d / (sigma * sigma) - 1.0)]
}

/// `values` at each column, between the pieces' middles in a straight line, the first and last held past them.
fn between(middles: &[usize], values: &[f64], x: usize) -> f64 {
    let next = middles.partition_point(|&m| m <= x);
    if next == 0 || next == middles.len() {
        return values[next.saturating_sub(1)];
    }
    let (a, b) = (middles[next - 1], middles[next]);
    values[next - 1] + (values[next] - values[next - 1]) * (x - a) as f64 / (b - a) as f64
}

/// `band` with the scratch along `path` (its row in each column) taken away, on film whose bare base reads `base`.
/// `open` tells the ends, first and last, that lie within the film, where it fades out. None when the path leaves the
/// band or too little of it lies on silver to be measured.
pub fn repaired(band: &Band, path: &[f64], base: f64, open: [bool; 2]) -> Option<Vec<f64>> {
    repaired_above(band, path, base, open, SILVER)
}

fn repaired_above(band: &Band, path: &[f64], base: f64, open: [bool; 2], limit: f64) -> Option<Vec<f64>> {
    if path.len() != band.width || path.iter().any(|y| !(*y >= REACH && *y <= band.height() as f64 - 1.0 - REACH)) {
        return None;
    }
    let flank = flanks(band, path)?;
    let silver: Vec<bool> = flank.iter().map(|f| base - f > limit).collect();
    let middles: Vec<usize> = (PIECE / 2..(band.width + 1).saturating_sub(PIECE / 2)).step_by(PIECE).collect();
    let tone = smooth(&flank, SMOOTH);
    let scale: Vec<f64> = tone.iter().map(|t| (base - t).max(limit / 2.0)).collect();
    if !silver.contains(&true) {
        return None;
    }
    let sigma = spread(band, path, &flank, &silver);
    let rows = |x: usize| (path[x] - REACH).ceil() as usize..=(path[x] + REACH).floor() as usize;
    let fitted = |&m: &usize| {
        let columns: Vec<usize> = (m - PIECE / 2..m + PIECE / 2).filter(|&x| silver[x]).collect();
        if columns.len() < FEWEST {
            return None;
        }
        // Beside bare film the averaged tone runs across the picture's edge: each column's own is read there.
        let near = m.saturating_sub(PIECE / 2 + SMOOTH + 1)..(m + PIECE / 2 + SMOOTH + 1).min(band.width);
        let ground = if silver[near].contains(&false) { &flank } else { &tone };
        let mut sums = [[0.0; 4]; 3];
        for x in columns {
            for y in rows(x) {
                let basis = light(y as f64 - path[x], sigma).map(|b| b * scale[x]);
                let excess = band.at(x, y) - ground[x];
                for i in 0..3 {
                    for j in 0..3 {
                        sums[i][j] += basis[i] * basis[j];
                    }
                    sums[i][3] += basis[i] * excess;
                }
            }
        }
        solved(sums)
    };
    let pieces: Vec<Option<[f64; 3]>> = middles.iter().map(fitted).collect();
    let known: Vec<usize> = (0..pieces.len()).filter(|&i| pieces[i].is_some()).collect();
    // Two neighbours at least, or nothing tells a piece's noise from the scratch.
    if known.len() < 3 {
        return None;
    }
    let held = |i: usize| pieces[*known.iter().min_by_key(|k| k.abs_diff(i)).expect("three at least")].expect("a known piece");
    let amounts = [0, 1, 2].map(|q| shrunk(&(0..pieces.len()).map(|i| held(i)[q]).collect::<Vec<_>>(), &known));
    let mut out = band.log.clone();
    for x in (0..band.width).filter(|&x| silver[x]) {
        let share = faded(x, band.width, open);
        let at = amounts.each_ref().map(|a| between(&middles, a, x) * share);
        for y in rows(x) {
            let basis = light(y as f64 - path[x], sigma);
            out[y * band.width + x] -= (0..3).map(|q| at[q] * basis[q]).sum::<f64>() * scale[x];
        }
    }
    Some(out)
}

/// The share of its repair a column takes: all of it but near an open end.
fn faded(x: usize, width: usize, open: [bool; 2]) -> f64 {
    let near = [x as f64 + 0.5, width as f64 - x as f64 - 0.5];
    (0..2).filter(|&end| open[end]).map(|end| near[end] / FADE).fold(1.0, f64::min)
}

/// The pieces' amounts smoothed over their neighbours, each shrunk by its own noise: one no larger than it goes to none.
fn shrunk(v: &[f64], known: &[usize]) -> Vec<f64> {
    let mut steps: Vec<f64> = known.windows(2).map(|k| (v[k[1]] - v[k[0]]).abs()).collect();
    let noise = median(&mut steps) / MEDIAN_SHARE / std::f64::consts::SQRT_2 * SMOOTHED;
    let at = |i: usize, o: isize| v[(i as isize + o).clamp(0, v.len() as isize - 1) as usize];
    let smoothed = |i| 0.25 * at(i, -1) + 0.5 * at(i, 0) + 0.25 * at(i, 1);
    (0..v.len()).map(smoothed).map(|s: f64| s * (1.0 - (noise / s.abs().max(1e-6)).powi(2)).max(0.0)).collect()
}

#[cfg(test)]
mod tests;
