//! Fast Fourier Color Constancy (Barron and Tsai, CVPR 2017), inference: a frame's two log-chroma histograms, its
//! pixels' and their 3 × 3 local absolute deviation's, filtered on a torus by a learned pair and bias.
//!
//! The model was fitted on Cube++ (Ershov et al. 2020, CC BY 4.0): 1,664 frames of a Canon 550D or 600D whose light a
//! grey cube in the scene measured; `docs/research/ffcc` holds the fitting and the measures on ONI's positives.

use std::sync::OnceLock;

/// The model built into the binary: `FFC2`, n, channels, bin, u0, v0, dark, Rec. 2020 to the camera's space (3 × 3),
/// the filters and the bias, all little-endian.
const BUILT_IN: &[u8] = include_bytes!("../models/ffcc-cube.bin");

/// The model ONI ships.
pub fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| Model::read(BUILT_IN).expect("the built-in FFCC model reads"))
}

/// `n` × `n` bins of `bin` log units from (`u0`, `v0`), u = ln(g / r) and v = ln(g / b), read in the camera space the
/// model learned in: a saturated Rec. 2020 colour would leave the torus and come back as its opposite.
pub struct Model {
    n: usize,
    bin: f32,
    u0: f32,
    v0: f32,
    dark: f32,
    to_model: [[f32; 3]; 3],
    from_model: [[f32; 3]; 3],
    filters_hat: Vec<Vec<C>>,
    bias: Vec<f32>,
}

#[derive(Clone, Copy, Default)]
struct C(f32, f32);

impl C {
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }

    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
}

/// In-place radix-2 FFT of a power-of-two run; `inverse` leaves the 1 / n to the caller.
fn fft(a: &mut [C], inverse: bool) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = std::f32::consts::TAU / len as f32 * if inverse { 1.0 } else { -1.0 };
        let w = C(angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let mut wk = C(1.0, 0.0);
            for k in 0..len / 2 {
                let (x, y) = (a[start + k], a[start + k + len / 2].mul(wk));
                a[start + k] = x.add(y);
                a[start + k + len / 2] = C(x.0 - y.0, x.1 - y.1);
                wk = wk.mul(w);
            }
        }
        len <<= 1;
    }
}

fn fft2(a: &mut [C], n: usize, inverse: bool) {
    for row in a.chunks_mut(n) {
        fft(row, inverse);
    }
    let mut column = vec![C::default(); n];
    for x in 0..n {
        for y in 0..n {
            column[y] = a[y * n + x];
        }
        fft(&mut column, inverse);
        for y in 0..n {
            a[y * n + x] = column[y];
        }
    }
}

fn mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

fn inverse(m: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let c = |r: usize, k: usize| m[(r + 1) % 3][(k + 1) % 3] * m[(r + 2) % 3][(k + 2) % 3] - m[(r + 1) % 3][(k + 2) % 3] * m[(r + 2) % 3][(k + 1) % 3];
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    std::array::from_fn(|r| std::array::from_fn(|k| c(k, r) / det))
}

/// The value 99 % of `values` lie under, `None` on none.
fn top(values: impl Iterator<Item = f32>) -> Option<f32> {
    let mut v: Vec<f32> = values.collect();
    if v.is_empty() {
        return None;
    }
    let at = ((v.len() - 1) as f32 * 0.99) as usize;
    Some(*v.select_nth_unstable_by(at, f32::total_cmp).1)
}

impl Model {
    /// The model in `bytes`, `None` where they are not one.
    pub fn read(bytes: &[u8]) -> Option<Model> {
        if bytes.get(..4)? != b"FFC2" {
            return None;
        }
        let word = |i: usize| <[u8; 4]>::try_from(bytes.get(4 + 4 * i..8 + 4 * i)?).ok();
        let (n, channels) = (u32::from_le_bytes(word(0)?) as usize, u32::from_le_bytes(word(1)?) as usize);
        let [bin, u0, v0, dark] = [word(2)?, word(3)?, word(4)?, word(5)?].map(f32::from_le_bytes);
        let all: Vec<f32> = bytes[28..].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if !n.is_power_of_two() || all.len() != 9 + (channels + 1) * n * n {
            return None;
        }
        let to_model: [[f32; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| all[r * 3 + c]));
        let floats = &all[9..];
        let filters_hat = (0..channels)
            .map(|c| {
                let mut f: Vec<C> = floats[c * n * n..(c + 1) * n * n].iter().map(|v| C(*v, 0.0)).collect();
                fft2(&mut f, n, false);
                f
            })
            .collect();
        let bias = floats[channels * n * n..].to_vec();
        Some(Model { n, bin, u0, v0, dark, to_model, from_model: inverse(to_model), filters_hat, bias })
    }

    /// Bilinear, wrapped histogram of the chroma of `pixels`, summing to 1.
    fn histogram(&self, pixels: impl Iterator<Item = [f32; 3]>) -> Vec<C> {
        let n = self.n;
        let mut h = vec![0.0f32; n * n];
        for p in pixels {
            let fu = ((p[1] / p[0]).ln() - self.u0) / self.bin;
            let fv = ((p[1] / p[2]).ln() - self.v0) / self.bin;
            let (iu, iv) = (fu.floor(), fv.floor());
            let (du, dv) = (fu - iu, fv - iv);
            for (a, wa) in [(0, 1.0 - du), (1, du)] {
                for (b, wb) in [(0, 1.0 - dv), (1, dv)] {
                    let x = (iu as i64 + a).rem_euclid(n as i64) as usize;
                    let y = (iv as i64 + b).rem_euclid(n as i64) as usize;
                    h[x * n + y] += wa * wb;
                }
            }
        }
        let total: f32 = h.iter().sum();
        h.iter().map(|v| C(if total > 0.0 { v / total } else { 0.0 }, 0.0)).collect()
    }

    /// The light of a raster in rows, linear Rec. 2020 with green 1, read on the opaque pixels `kept` names, one flag a
    /// pixel; `None` where none is left. Its pixels and their edges count each as one, however bright.
    pub fn light(&self, w: usize, h: usize, raster: &[[f32; 4]], kept: &[bool]) -> Option<[f32; 3]> {
        let taken: Vec<Option<[f32; 3]>> = raster
            .iter()
            .zip(kept)
            .map(|(p, k)| (p[3] > 0.5 && *k).then(|| mul(self.to_model, [p[0], p[1], p[2]])))
            .map(|m| m.filter(|m| m[0].min(m[1]).min(m[2]) > 0.0))
            .collect();
        let brightest = top(taken.iter().flatten().map(|p| p[0].max(p[1]).max(p[2])))?;
        // Under a hundredth of the frame's lights a pixel's chroma is the grain's, not the scene's.
        let ok: Vec<Option<[f32; 3]>> = taken.into_iter().map(|p| p.filter(|p| p[0].min(p[1]).min(p[2]) > self.dark * brightest)).collect();
        let pixels = self.histogram(ok.iter().flatten().copied());
        let mut deviations = Vec::new();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let Some(centre) = ok[y * w + x] else { continue };
                let mut d = [0.0f32; 3];
                let around = [(-1i64, -1i64), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];
                let all = around.iter().all(|(dy, dx)| {
                    let Some(q) = ok[((y as i64 + dy) as usize) * w + (x as i64 + dx) as usize] else { return false };
                    (0..3).for_each(|c| d[c] += (centre[c] - q[c]).abs() / 8.0);
                    true
                });
                if all {
                    deviations.push(d);
                }
            }
        }
        let sharpest = top(deviations.iter().map(|d| d[0].max(d[1]).max(d[2]))).unwrap_or(1.0);
        let edges = self.histogram(deviations.into_iter().filter(|d| d[0].min(d[1]).min(d[2]) > self.dark * sharpest));
        Some(self.estimate(&[pixels, edges]))
    }

    /// The softmax of the filtered histograms plus the bias, its circular mean on each axis back in Rec. 2020.
    fn estimate(&self, histograms: &[Vec<C>]) -> [f32; 3] {
        let n = self.n;
        let mut sum = vec![C::default(); n * n];
        for (hist, f) in histograms.iter().zip(&self.filters_hat) {
            let mut x = hist.clone();
            fft2(&mut x, n, false);
            for (s, (a, b)) in sum.iter_mut().zip(x.iter().zip(f)) {
                *s = s.add(a.mul(*b));
            }
        }
        fft2(&mut sum, n, true);
        let z: Vec<f32> = sum.iter().zip(&self.bias).map(|(s, b)| s.0 / (n * n) as f32 + b).collect();
        let peak = z.iter().copied().fold(f32::MIN, f32::max);
        let e: Vec<f32> = z.iter().map(|v| (v - peak).exp()).collect();
        let total: f32 = e.iter().sum();
        let (mut su, mut cu, mut sv, mut cv) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for x in 0..n {
            for y in 0..n {
                let p = e[x * n + y] / total;
                let (tu, tv) = (std::f32::consts::TAU * x as f32 / n as f32, std::f32::consts::TAU * y as f32 / n as f32);
                (su, cu, sv, cv) = (su + p * tu.sin(), cu + p * tu.cos(), sv + p * tv.sin(), cv + p * tv.cos());
            }
        }
        let wrap = |s: f32, c: f32| s.atan2(c).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * n as f32;
        let (u, v) = (self.u0 + wrap(su, cu) * self.bin, self.v0 + wrap(sv, cv) * self.bin);
        let l = mul(self.from_model, [(-u).exp(), 1.0, (-v).exp()]);
        [l[0] / l[1], 1.0, l[2] / l[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene of greys and a few colours of its own, as rows of patches under `light`, its edges sharp.
    fn scene(light: [f32; 3]) -> (usize, usize, Vec<[f32; 4]>) {
        let patches = [[0.5, 0.5, 0.5], [0.2, 0.2, 0.2], [0.8, 0.8, 0.8], [0.45, 0.3, 0.2], [0.2, 0.35, 0.25], [0.25, 0.3, 0.5], [0.6, 0.55, 0.4]];
        let (w, h) = (140, 60);
        let raster = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let p = patches[(x / 20 + y / 20) % patches.len()];
                let shade = 0.6 + 0.4 * ((x * 7 + y * 13) % 17) as f32 / 17.0;
                [p[0] * light[0] * shade * 0.5, p[1] * light[1] * shade * 0.5, p[2] * light[2] * shade * 0.5, 1.0]
            })
            .collect();
        (w, h, raster)
    }

    fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] / a[1]).ln() - (b[0] / b[1]).ln()).hypot((a[2] / a[1]).ln() - (b[2] / b[1]).ln())
    }

    #[test]
    fn the_light_moves_with_the_scenes_cast_and_the_built_in_model_reads() {
        let m = model();
        let (w, h, grey) = scene([1.0, 1.0, 1.0]);
        let any = &vec![true; w * h];
        let (_, _, warm) = scene([1.3, 1.0, 0.7]);
        let (neutral, cast) = (m.light(w, h, &grey, any).unwrap(), m.light(w, h, &warm, any).unwrap());
        // The cast moves the light its way, toward red and away from blue; the model's prior holds it short of the cast.
        let moved = [cast[0] / neutral[0], 1.0, cast[2] / neutral[2]];
        assert!(moved[0] > 1.03 && moved[2] < 0.95, "neutral {neutral:?}, cast {cast:?}");
        assert!(apart(moved, [1.3, 1.0, 0.7]) < apart([1.0; 3], [1.3, 1.0, 0.7]), "{moved:?}");
        // Twin: a model whose histogram skips the camera's space reads the same cast elsewhere.
        let mut raw = BUILT_IN.to_vec();
        for (i, v) in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0].iter().enumerate() {
            raw[28 + 4 * i..32 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        let bare = Model::read(&raw).unwrap();
        assert!(apart(bare.light(w, h, &warm, any).unwrap(), cast) > 0.05, "the space the model learned in matters");
        assert!(Model::read(&raw[..100]).is_none() && Model::read(b"FFCC").is_none());
    }

    #[test]
    fn the_pixels_kept_are_the_only_ones_read() {
        let m = model();
        let (w, h, mut frame) = scene([1.0, 1.0, 1.0]);
        // A wide blue cloth over two thirds of the frame, as a billiard table's felt.
        for (i, p) in frame.iter_mut().enumerate() {
            if i % w > w / 3 {
                *p = [0.02, 0.07, 0.3, 1.0];
            }
        }
        let felt: Vec<bool> = frame.iter().map(|p| p[2] < 4.0 * p[0]).collect();
        let hidden: Vec<[f32; 4]> = frame.iter().zip(&felt).map(|(p, k)| if *k { *p } else { [p[0], p[1], p[2], 0.0] }).collect();
        let (every, none) = (vec![true; w * h], vec![false; w * h]);
        let without = m.light(w, h, &frame, &felt).unwrap();
        assert_eq!(Some(without), m.light(w, h, &hidden, &every), "a pixel left out weighs as a transparent one");
        // Twin: read, the cloth pulls the light toward blue.
        let read = m.light(w, h, &frame, &every).unwrap();
        assert!((read[2] / read[1]).ln() - (without[2] / without[1]).ln() > 0.02, "{read:?} {without:?}");
        assert!(m.light(w, h, &frame, &none).is_none());
    }
}
