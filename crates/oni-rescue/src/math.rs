//! The arithmetic the recipes share: planes, ranks, blurs and reads between pixels.

/// `h` rows of `w`, of which only `seen`, its first column and row then past its last, holds the picture: a holder's edge or
/// a hole round it is drawn with the rest but never read for its tones.
#[derive(Clone)]
pub struct Plane<T> {
    pub w: usize,
    pub h: usize,
    pub seen: [usize; 4],
    pub v: Vec<T>,
}

impl<T: Copy> Plane<T> {
    /// Another plane of the same picture.
    pub fn of<U>(&self, v: Vec<U>) -> Plane<U> {
        Plane { w: self.w, h: self.h, seen: self.seen, v }
    }

    /// One pixel in `step` of the picture, each way.
    pub fn sampled(&self, step: usize) -> impl Iterator<Item = T> + '_ {
        let [x0, y0, x1, y1] = self.seen;
        (y0..y1).step_by(step).flat_map(move |y| (x0..x1).step_by(step).map(move |x| self.v[y * self.w + x]))
    }

    pub fn map<U>(&self, f: impl Fn(T) -> U) -> Plane<U> {
        self.of(self.v.iter().map(|v| f(*v)).collect())
    }

    /// Both planes read pixel by pixel.
    pub fn with<U: Copy, V>(&self, other: &Plane<U>, f: impl Fn(T, U) -> V) -> Plane<V> {
        self.of(self.v.iter().zip(&other.v).map(|(a, b)| f(*a, *b)).collect())
    }

    pub fn long(&self) -> usize {
        self.w.max(self.h)
    }
}

/// The values of `v` at `shares`, straight between ranks.
pub fn ranked(mut v: Vec<f32>, shares: &[f32]) -> Vec<f32> {
    v.sort_unstable_by(f32::total_cmp);
    let at = |p: &f32| {
        let at = p * (v.len() - 1) as f32;
        let i = at as usize;
        v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * (at - i as f32)
    };
    shares.iter().map(at).collect()
}

pub fn median(v: impl Iterator<Item = f32>) -> f32 {
    ranked(v.collect(), &[0.5])[0]
}

/// Each layer's values at `shares`, on one pixel in nine.
pub fn layers(p: &Plane<[f32; 3]>, shares: &[f32]) -> [Vec<f32>; 3] {
    std::array::from_fn(|c| ranked(p.sampled(3).map(|v| v[c]).collect(), shares))
}

fn mirrored(i: isize, n: usize) -> usize {
    let n = n as isize;
    let m = i.rem_euclid(2 * n);
    (if m < n { m } else { 2 * n - 1 - m }) as usize
}

/// A pass along the rows, then turned: two of them make a blur both ways.
fn passed<const N: usize>(p: &Plane<[f32; N]>, reach: usize, row: impl Fn(&[[f32; N]], &mut dyn FnMut([f32; N]))) -> Plane<[f32; N]> {
    let mut out = vec![[0.0; N]; p.v.len()];
    let mut wide = vec![[0.0; N]; p.w + 2 * reach];
    for (y, line) in p.v.chunks_exact(p.w).enumerate() {
        for (i, v) in wide.iter_mut().enumerate() {
            *v = line[mirrored(i as isize - reach as isize, p.w)];
        }
        let mut x = 0;
        row(&wide, &mut |v| {
            out[x * p.h + y] = v;
            x += 1;
        });
    }
    let [x0, y0, x1, y1] = p.seen;
    Plane { w: p.h, h: p.w, seen: [y0, x0, y1, x1], v: out }
}

/// A Gaussian blur `sigma` pixels wide, the picture mirrored past its edges.
pub fn blurred<const N: usize>(p: &Plane<[f32; N]>, sigma: f32) -> Plane<[f32; N]> {
    let reach = (4.0 * sigma + 0.5) as usize;
    let k: Vec<f32> = (0..=2 * reach).map(|i| (-0.5 * ((i as f32 - reach as f32) / sigma).powi(2)).exp()).collect();
    let all: f32 = k.iter().sum();
    let row = |wide: &[[f32; N]], put: &mut dyn FnMut([f32; N])| {
        for seen in wide.windows(k.len()) {
            let mut o = [0.0; N];
            for (weight, v) in k.iter().zip(seen) {
                (0..N).for_each(|c| o[c] += weight * v[c]);
            }
            put(o.map(|v| v / all));
        }
    };
    passed(&passed(p, reach, row), reach, row)
}

/// Each pixel's mean over the `2·reach + 1` square around it.
pub fn boxed<const N: usize>(p: &Plane<[f32; N]>, reach: usize) -> Plane<[f32; N]> {
    let wide_by = 2 * reach + 1;
    let row = |wide: &[[f32; N]], put: &mut dyn FnMut([f32; N])| {
        // In double, as a running sum in single drifts across a row.
        let mut sum = [0.0f64; N];
        for (i, v) in wide.iter().enumerate() {
            (0..N).for_each(|c| sum[c] += f64::from(v[c]));
            if i + 1 >= wide_by {
                put(sum.map(|s| (s / wide_by as f64) as f32));
                (0..N).for_each(|c| sum[c] -= f64::from(wide[i + 1 - wide_by][c]));
            }
        }
    };
    passed(&passed(p, reach, row), reach, row)
}

/// The two pixels either side of `at` on a line of `n`, held at its ends, and the second one's share.
pub fn between(at: f32, n: usize) -> (usize, usize, f32) {
    let at = at.clamp(0.0, (n - 1) as f32);
    let i = at as usize;
    (i, (i + 1).min(n - 1), at - i as f32)
}

/// `p` read between its pixels, held at its edges.
pub fn read<const N: usize>(p: &Plane<[f32; N]>, x: f32, y: f32) -> [f32; N] {
    let ((x0, x1, tx), (y0, y1, ty)) = (between(x, p.w), between(y, p.h));
    let at = |x: usize, y: usize| p.v[y * p.w + x];
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    std::array::from_fn(|i| {
        let (top, bottom) = (a[i] + (b[i] - a[i]) * tx, c[i] + (d[i] - c[i]) * tx);
        top + (bottom - top) * ty
    })
}
