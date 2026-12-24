//! The forward pass of the two small networks that find a picture: convolutions over planes of f32.

/// `c` planes of `h` rows of `w` numbers.
pub(super) struct Map {
    pub c: usize,
    pub h: usize,
    pub w: usize,
    pub d: Vec<f32>,
}

impl Map {
    pub fn new(c: usize, h: usize, w: usize) -> Map {
        Map { c, h, w, d: vec![0.0; c * h * w] }
    }

    fn plane(&self, c: usize) -> &[f32] {
        &self.d[c * self.h * self.w..][..self.h * self.w]
    }

    /// Twice the size by repetition, then the planes of `o`, whose size it takes.
    fn up_with(&self, o: &Map) -> Map {
        let mut r = Map::new(self.c + o.c, o.h, o.w);
        for (i, v) in r.d[..self.c * o.h * o.w].iter_mut().enumerate() {
            let (c, p) = (i / (o.h * o.w), i % (o.h * o.w));
            *v = self.d[(c * self.h + p / o.w / 2) * self.w + p % o.w / 2];
        }
        r.d[self.c * o.h * o.w..].copy_from_slice(&o.d);
        r
    }

    /// Rows and columns exchanged.
    fn turned(&self) -> Map {
        let mut r = Map::new(self.c, self.w, self.h);
        for (i, v) in r.d.iter_mut().enumerate() {
            let (line, y) = (i / self.h, i % self.h);
            *v = self.d[(line / self.w * self.h + y) * self.w + line % self.w];
        }
        r
    }
}

/// e to a power of 0 or less, to 1e-4 of itself: no call in it, so the compiler reads several numbers at once.
fn exp(x: f32) -> f32 {
    let v = (x * std::f32::consts::LOG2_E).max(-120.0);
    let n = v as i32;
    let f = v - n as f32;
    let p = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
    p * f32::from_bits(((n + 127) << 23) as u32)
}

/// One row of a filter `K` wide over one row, added to `out`.
fn slid<const K: usize>(out: &mut [f32], row: &[f32], f: &[f32]) {
    let f: [f32; K] = std::array::from_fn(|i| f[i]);
    for (v, s) in out.iter_mut().zip(row.windows(K)) {
        *v += (0..K).fold(0.0, |t, i| t + f[i] * s[i]);
    }
}

/// A network's layers, read off its bytes in the order the forward pass meets them.
struct Net<'a> {
    bytes: &'a [u8],
}

impl Net<'_> {
    fn floats(&mut self, n: usize) -> Vec<f32> {
        let (taken, rest) = self.bytes.split_at(4 * n);
        self.bytes = rest;
        taken.chunks_exact(4).map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]])).collect()
    }

    /// The bias and the weights of `o` filters of `n` numbers.
    fn layer(&mut self, o: usize, n: usize) -> (Vec<f32>, Vec<f32>) {
        let (bias, scale) = (self.floats(o), self.floats(o));
        let (taken, rest) = self.bytes.split_at(o * n);
        self.bytes = rest;
        (bias, taken.iter().enumerate().map(|(i, v)| f32::from(v.cast_signed()) * scale[i / n]).collect())
    }

    /// `o` filters `kh` by `kw` over `x`, zeros round it, a cell each `sy` rows and `sx` columns; `deep` gives each plane its own filter.
    fn conv(&mut self, x: &Map, o: usize, (kh, kw): (usize, usize), (sy, sx): (usize, usize), deep: bool) -> Map {
        let ins = if deep { 1 } else { x.c };
        let (bias, k) = self.layer(o, ins * kh * kw);
        let mut r = Map::new(o, x.h.div_ceil(sy), x.w.div_ceil(sx));
        let (h, w) = (r.h, r.w);
        let mut row = vec![0.0; x.w + kw];
        for (c, out) in r.d.chunks_exact_mut(h * w).enumerate() {
            out.fill(bias[c]);
            let k = &k[c * ins * kh * kw..][..ins * kh * kw];
            for (i, k) in k.chunks_exact(kh * kw).enumerate() {
                let plane = x.plane(if deep { c } else { i });
                for (y, out) in out.chunks_exact_mut(w).enumerate() {
                    for (j, f) in k.chunks_exact(kw).enumerate() {
                        let Some(from) = (y * sy + j).checked_sub(kh / 2).filter(|&v| v < x.h) else { continue };
                        row[kw / 2..][..x.w].copy_from_slice(&plane[from * x.w..][..x.w]);
                        match (kw, sx) {
                            (3, 1) => slid::<3>(out, &row, f),
                            (5, 1) => slid::<5>(out, &row, f),
                            _ => out.iter_mut().zip(row.windows(kw).step_by(sx)).for_each(|(v, s)| *v += f.iter().zip(s).map(|(a, b)| a * b).sum::<f32>()),
                        }
                    }
                }
            }
        }
        r
    }

    /// The planes of `x` mixed into `o`, a pixel at a time.
    fn mixed(&mut self, x: &Map, o: usize) -> Map {
        // Short runs of eight planes at once, so that each stays in the nearest cache.
        const RUN: usize = 1024;
        let (bias, k) = self.layer(o, x.c);
        let mut r = Map::new(o, x.h, x.w);
        for (c, out) in r.d.chunks_exact_mut(x.h * x.w).enumerate() {
            out.fill(bias[c]);
            let k = &k[c * x.c..][..x.c];
            for (n, run) in out.chunks_mut(RUN).enumerate() {
                for i in (0..x.c).step_by(8) {
                    let f: [f32; 8] = std::array::from_fn(|j| k.get(i + j).copied().unwrap_or(0.0));
                    let [p0, p1, p2, p3, p4, p5, p6, p7]: [&[f32]; 8] = std::array::from_fn(|j| &x.plane((i + j).min(x.c - 1))[n * RUN..][..run.len()]);
                    for (y, v) in run.iter_mut().enumerate() {
                        *v += f[0] * p0[y] + f[1] * p1[y] + f[2] * p2[y] + f[3] * p3[y] + f[4] * p4[y] + f[5] * p5[y] + f[6] * p6[y] + f[7] * p7[y];
                    }
                }
            }
        }
        r
    }

    fn point(&mut self, x: &Map, o: usize) -> Map {
        lit(self.mixed(x, o))
    }

    /// A filter `k` wide a plane, then the planes mixed into `o`; `x` added where the shape is kept.
    fn part(&mut self, x: &Map, o: usize, k: usize, step: usize) -> Map {
        let deep = lit(self.conv(x, x.c, (k, k), (step, step), true));
        let mut r = self.point(&deep, o);
        if o == x.c && step == 1 {
            r.d.iter_mut().zip(&x.d).for_each(|(v, i)| *v += i);
        }
        r
    }

    /// `x` gathered down its columns (mean, highest, and as the network attends), then read along the line.
    fn lines(&mut self, x: &Map, mid: usize, out: usize) -> Map {
        let heed = self.mixed(x, x.c);
        let mut z = Map::new(3 * x.c, 1, x.w);
        for c in 0..x.c {
            let rows = || x.plane(c).chunks_exact(x.w).zip(heed.plane(c).chunks_exact(x.w));
            let mut top = vec![f32::MIN; x.w];
            rows().for_each(|(_, q)| top.iter_mut().zip(q).for_each(|(t, q)| *t = t.max(*q)));
            let mut sums = vec![[0.0, f32::MIN, 0.0, 0.0]; x.w];
            for (p, q) in rows() {
                for (((s, t), &v), q) in sums.iter_mut().zip(&top).zip(p).zip(q) {
                    let e = exp(q - t);
                    *s = [s[0] + v, s[1].max(v), s[2] + v * e, s[3] + e];
                }
            }
            for (i, [sum, high, heeded, weight]) in sums.into_iter().enumerate() {
                for (j, v) in [sum / x.h as f32, high, heeded / weight].into_iter().enumerate() {
                    z.d[(j * x.c + c) * x.w + i] = v;
                }
            }
        }
        let m = lit(self.conv(&z, mid, (1, 5), (1, 1), false));
        self.conv(&m, out, (1, 5), (1, 1), false)
    }
}

fn lit(mut m: Map) -> Map {
    m.d.iter_mut().for_each(|v| *v = v.max(0.0));
    m
}

/// Where each side of the picture lies on `x`, left, top, right and bottom: a score for each of its columns, or of its rows.
pub(super) fn whole(x: &Map, bytes: &[u8]) -> [Vec<f32>; 4] {
    let mut n = Net { bytes };
    let x0 = lit(n.conv(x, 12, (3, 3), (2, 2), false));
    let t = n.part(&x0, 40, 3, 2);
    let x1 = n.part(&t, 40, 3, 1);
    let t = n.part(&x1, 72, 3, 2);
    let x2 = n.part(&t, 72, 5, 1);
    let t = n.part(&x2, 112, 3, 2);
    let t = n.part(&t, 112, 5, 1);
    let x3 = n.part(&t, 112, 5, 1);
    let t = n.part(&x3, 144, 3, 2);
    let t = n.part(&t, 144, 5, 1);
    let mut x4 = n.part(&t, 144, 5, 1);
    // What the whole scan says, added everywhere.
    let size = x4.h * x4.w;
    let mean = Map { c: x4.c, h: 1, w: 1, d: (0..x4.c).map(|c| x4.plane(c).iter().sum::<f32>() / size as f32).collect() };
    let said = n.point(&mean, x4.c);
    x4.d.iter_mut().enumerate().for_each(|(i, v)| *v += said.d[i / size]);
    let t = n.point(&x4.up_with(&x3), 112);
    let t = n.part(&t, 112, 5, 1);
    let t = n.point(&t.up_with(&x2), 72);
    let t = n.part(&t, 72, 5, 1);
    let t = n.point(&t.up_with(&x1), 48);
    let f = n.part(&t, 48, 5, 1);
    let (across, down) = (n.lines(&f, 64, 8), n.lines(&f.turned(), 64, 8));
    // Four places a cell, the first planes for the near side and the last for the far one.
    let side = |m: &Map, first: usize| (0..4 * m.w).map(|i| m.d[(first + i % 4) * m.w + i / 4]).collect();
    [side(&across, 0), side(&down, 0), side(&across, 4), side(&down, 4)]
}

/// Where the edge runs across the band `x`: two scores a column.
pub(super) fn band(x: &Map, bytes: &[u8]) -> Vec<f32> {
    let mut n = Net { bytes };
    let t = lit(n.conv(x, 16, (3, 3), (2, 1), false));
    let t = n.part(&t, 32, 3, 1);
    let t = n.part(&t, 32, 5, 1);
    let t = n.part(&t, 32, 5, 1);
    let t = n.part(&t, 32, 5, 1);
    let l = n.lines(&t, 48, 2);
    (0..2 * l.w).map(|i| l.d[(i % 2) * l.w + i / 2]).collect()
}
