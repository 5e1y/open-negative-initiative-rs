//! The arithmetic the readings share: ranks, blurs, lines, a Fourier transform and a spline.

/// A picture's plane: `h` rows of `w`.
#[derive(Clone)]
pub struct Plane<T> {
    pub w: usize,
    pub h: usize,
    pub v: Vec<T>,
}

/// The value at share `p` of `sorted`, straight between ranks.
pub fn ranked(sorted: &[f64], p: f64) -> f64 {
    let at = p * (sorted.len() - 1) as f64;
    let i = at.floor() as usize;
    let j = (i + 1).min(sorted.len() - 1);
    sorted[i] + (sorted[j] - sorted[i]) * (at - i as f64)
}

pub fn sorted(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.collect();
    v.sort_unstable_by(f64::total_cmp);
    v
}

/// The value at share `p` of `v`, which it reorders: a selection, for the long lists read at one or two ranks.
pub fn share(v: &mut [f64], p: f64) -> f64 {
    let at = p * (v.len() - 1) as f64;
    let i = at.floor() as usize;
    let (_, low, above) = v.select_nth_unstable_by(i, f64::total_cmp);
    let low = *low;
    let next = above.iter().copied().fold(f64::INFINITY, f64::min);
    if next.is_finite() { low + (next - low) * (at - i as f64) } else { low }
}

pub fn median(v: &mut [f64]) -> f64 {
    share(v, 0.5)
}

/// ln Σ exp, held off its largest term; a term too small to move the sum's last bit is left out unweighed.
pub fn log_sum(values: impl Iterator<Item = f64> + Clone) -> f64 {
    const UNHEARD: f64 = -50.0;
    let most = values.clone().fold(f64::NEG_INFINITY, f64::max);
    most + values.map(|v| if v - most < UNHEARD { 0.0 } else { (v - most).exp() }).sum::<f64>().ln()
}

/// The weighted line of `y` on `x`: its slope, and both means.
pub fn line(points: impl Iterator<Item = (f64, f64, f64)> + Clone) -> (f64, f64, f64) {
    let (mut s, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for (x, y, w) in points.clone() {
        s += w;
        sx += w * x;
        sy += w * y;
    }
    let (mx, my) = (sx / s, sy / s);
    let (mut xy, mut xx) = (0.0, 0.0);
    for (x, y, w) in points {
        xy += w * (x - mx) * (y - my);
        xx += w * (x - mx) * (x - mx);
    }
    (xy / xx.max(1e-12), mx, my)
}

fn mirrored(i: isize, n: usize) -> usize {
    let n = n as isize;
    let m = i.rem_euclid(2 * n);
    (if m < n { m } else { 2 * n - 1 - m }) as usize
}

fn kernel(sigma: f64, radius: usize) -> Vec<f64> {
    let k: Vec<f64> = (0..=2 * radius).map(|i| (-0.5 * ((i as f64 - radius as f64) / sigma).powi(2)).exp()).collect();
    let all: f64 = k.iter().sum();
    k.iter().map(|v| v / all).collect()
}

/// `each` run on every row of `w` of `v`, handed its number, shared between the cores; a small one stays on its own.
pub fn across<T: Send>(v: &mut [T], w: usize, each: impl Fn(usize, &mut [T]) + Sync) {
    let rows = v.len() / w;
    let cores = if rows < 16 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()) };
    let run = |from: usize, part: &mut [T]| part.chunks_exact_mut(w).enumerate().for_each(|(i, row)| each(from + i, row));
    let share = rows.div_ceil(cores).max(1);
    std::thread::scope(|s| {
        let mut parts = v.chunks_mut(share * w).enumerate();
        let first = parts.next();
        for (n, part) in parts {
            let run = &run;
            s.spawn(move || run(n * share, part));
        }
        if let Some((_, part)) = first {
            run(0, part);
        }
    });
}

/// `each` of `from`, in their order, shared between the cores.
pub fn made<A: Sync, B: Send + Clone + Default>(from: &[A], each: impl Fn(&A) -> B + Sync) -> Vec<B> {
    const ROW: usize = 512;
    let mut out = vec![B::default(); from.len()];
    let whole = from.len() / ROW * ROW;
    let (rows, rest) = out.split_at_mut(whole);
    if whole > 0 {
        across(rows, ROW, |y, row| row.iter_mut().zip(&from[y * ROW..]).for_each(|(o, a)| *o = each(a)));
    }
    rest.iter_mut().zip(&from[whole..]).for_each(|(o, a)| *o = each(a));
    out
}

/// A Gaussian blur of `N` planes at once, `sigma` pixels wide and cut at `cut` of them, the picture mirrored past its edges.
pub fn blurred<const N: usize>(p: &Plane<[f32; N]>, sigma: f64, cut: f64) -> Plane<[f32; N]> {
    let radius = (cut * sigma + 0.5) as usize;
    let k: Vec<f32> = kernel(sigma, radius).into_iter().map(|v| v as f32).collect();
    let (w, h) = (p.w, p.h);
    let mut down = vec![[0.0f32; N]; w * h];
    across(&mut down, w, |y, row| {
        for (i, weight) in k.iter().enumerate() {
            let from = mirrored(y as isize + i as isize - radius as isize, h) * w;
            for (o, v) in row.iter_mut().zip(&p.v[from..from + w]) {
                for c in 0..N {
                    o[c] += weight * v[c];
                }
            }
        }
    });
    let mut out = vec![[0.0f32; N]; w * h];
    across(&mut out, w, |y, to| {
        let row = &down[y * w..][..w];
        let mut wide = vec![[0.0f32; N]; w + 2 * radius];
        for (i, v) in wide.iter_mut().enumerate() {
            *v = row[mirrored(i as isize - radius as isize, w)];
        }
        for (x, o) in to.iter_mut().enumerate() {
            for (weight, v) in k.iter().zip(&wide[x..]) {
                for c in 0..N {
                    o[c] += weight * v[c];
                }
            }
        }
    });
    Plane { w, h, v: out }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Complex(pub f32, pub f32);

/// The radix-2 transform of one length, its turns kept.
pub struct Fourier {
    pub n: usize,
    turns: Vec<Complex>,
}

impl Fourier {
    pub fn new(n: usize) -> Fourier {
        assert!(n.is_power_of_two());
        let turns = (0..n / 2).map(|i| (-std::f64::consts::TAU * i as f64 / n as f64).sin_cos()).map(|(s, c)| Complex(c as f32, s as f32)).collect();
        Fourier { n, turns }
    }

    /// `rows` runs of `n`, each `stride` apart, transformed together where they lie: the inner loop runs along them.
    fn along(&self, a: &mut [Complex], rows: usize, inverse: bool) {
        let n = self.n;
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                for r in 0..rows {
                    a.swap(i * rows + r, j * rows + r);
                }
            }
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let Complex(c, s) = self.turns[k * step];
                    let s = if inverse { -s } else { s };
                    let (low, high) = a.split_at_mut((start + k + len / 2) * rows);
                    for (x, y) in low[(start + k) * rows..][..rows].iter_mut().zip(&mut high[..rows]) {
                        let t = Complex(y.0 * c - y.1 * s, y.0 * s + y.1 * c);
                        *y = Complex(x.0 - t.0, x.1 - t.1);
                        *x = Complex(x.0 + t.0, x.1 + t.1);
                    }
                }
            }
            len <<= 1;
        }
    }

    /// The square `a` transformed on both axes; the inverse carries its 1 / n².
    pub fn square(&self, a: &mut [Complex], inverse: bool) {
        let n = self.n;
        for _ in 0..2 {
            self.along(a, n, inverse);
            for y in 0..n {
                for x in y + 1..n {
                    a.swap(y * n + x, x * n + y);
                }
            }
        }
        if inverse {
            let one = 1.0 / (n * n) as f32;
            a.iter_mut().for_each(|v| *v = Complex(v.0 * one, v.1 * one));
        }
    }
}

/// The values at `to` of the cubic spline through `y` at the evenly spaced nodes 0, 1, 2…, its third derivative
/// continuous past both end nodes.
pub fn spline(y: &[f64], to: &[f64]) -> Vec<f64> {
    let n = y.len();
    // The second derivatives, their two ends drawn straight from the two inside them.
    let m = n - 2;
    let mut diagonal = vec![4.0f64; m];
    let (mut below, mut above) = (vec![1.0f64; m], vec![1.0f64; m]);
    diagonal[0] = 6.0;
    above[0] = 0.0;
    diagonal[m - 1] = 6.0;
    below[m - 1] = 0.0;
    let mut r: Vec<f64> = (1..=m).map(|i| 6.0 * (y[i + 1] - 2.0 * y[i] + y[i - 1])).collect();
    for i in 1..m {
        let f = below[i] / diagonal[i - 1];
        diagonal[i] -= f * above[i - 1];
        r[i] -= f * r[i - 1];
    }
    let mut d = vec![0.0; n];
    d[m] = r[m - 1] / diagonal[m - 1];
    for i in (0..m - 1).rev() {
        d[i + 1] = (r[i] - above[i] * d[i + 2]) / diagonal[i];
    }
    d[0] = 2.0 * d[1] - d[2];
    d[n - 1] = 2.0 * d[n - 2] - d[n - 3];
    to.iter()
        .map(|t| {
            let i = (t.floor().max(0.0) as usize).min(n - 2);
            let (b, a) = (t - i as f64, 1.0 - (t - i as f64));
            a * y[i] + b * y[i + 1] + ((a * a * a - a) * d[i] + (b * b * b - b) * d[i + 1]) / 6.0
        })
        .collect()
}

/// `n` places among `of`, spread by a fixed stride prime to it: the same ones at every reading.
pub fn spread(n: usize, of: usize) -> impl Iterator<Item = usize> + Clone {
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let mut stride = ((of as f64 * 0.618_033_988_75) as usize).max(1);
    while gcd(stride, of.max(1)) != 1 {
        stride += 1;
    }
    (0..n.min(of)).map(move |i| i * stride % of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transform_comes_back_and_the_spline_holds_a_cubic() {
        let f = Fourier::new(16);
        let from: Vec<Complex> = (0..256).map(|i| Complex((i * 7 % 31) as f32, (i * 3 % 5) as f32)).collect();
        let mut a = from.clone();
        f.square(&mut a, false);
        let sum: f32 = from.iter().map(|c| c.0).sum();
        assert!((a[0].0 - sum).abs() < 0.01, "the first term is the sum");
        // One wave across the columns lands on its own term.
        let mut wave: Vec<Complex> = (0..256).map(|i| Complex((std::f32::consts::TAU * 3.0 * (i % 16) as f32 / 16.0).cos(), 0.0)).collect();
        f.square(&mut wave, false);
        assert!((wave[3].0 - 128.0).abs() < 0.01 && wave[3 * 16].0.abs() < 0.01);
        f.square(&mut a, true);
        assert!(a.iter().zip(&from).all(|(x, y)| (x.0 - y.0).abs() < 1e-3 && (x.1 - y.1).abs() < 1e-3));
        let cubic = |x: f64| 0.3 * x * x * x - 2.0 * x * x + x - 4.0;
        let y: Vec<f64> = (0..9).map(|i| cubic(f64::from(i))).collect();
        for (t, v) in [0.25, 3.5, 7.9].iter().zip(spline(&y, &[0.25, 3.5, 7.9])) {
            assert!((v - cubic(*t)).abs() < 1e-9, "{t}: {v}");
        }
    }

    #[test]
    fn a_share_is_the_sorted_lists_own() {
        let v: Vec<f64> = (0..101).map(|i| f64::from(i * 37 % 101)).collect();
        let s = sorted(v.iter().copied());
        for p in [0.0, 0.013, 0.5, 0.997, 1.0] {
            assert!((share(&mut v.clone(), p) - ranked(&s, p)).abs() < 1e-12, "{p}");
        }
        let mut seen: Vec<usize> = spread(12, 12).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..12).collect::<Vec<_>>());
    }
}
