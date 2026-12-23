//! The slopes read on one surface's shades.

use super::*;

impl Work {
    /// Near pixels by twelve parts of the picture: a light falling off on one surface moves the layers along the slopes,
    /// an edge goes anywhere; a part that contradicts the others loses its say and no more.
    pub(super) fn shades(&self) -> Option<Weights> {
        const PARTS: usize = 12;
        const PAIRS: usize = 4000;
        const SMOOTH: [f64; 4] = [0.15, 0.35, 0.6, 0.85];
        let (w, h) = (self.small.w, self.small.h);
        let mut near: Vec<(usize, usize)> = Vec::new();
        for l in [2, 5, 12] {
            for (dy, dx) in [(l, 0), (0, l)] {
                for y in 0..h.saturating_sub(dy) {
                    for x in 0..w.saturating_sub(dx) {
                        let (a, b) = ((y + dy) * w + x + dx, y * w + x);
                        if self.on[a] && self.on[b] {
                            let (p, q) = (self.small.v[a], self.small.v[b]);
                            let d = ((p[0] - q[0]) + (p[1] - q[1]) + (p[2] - q[2])).abs() / 3.0;
                            if d > 0.03 && d < 0.35 {
                                near.push((a, b));
                            }
                        }
                    }
                }
            }
        }
        if near.len() < 200 {
            return None;
        }
        let mut parts: [Vec<(usize, usize)>; PARTS] = Default::default();
        for (a, b) in spread(PAIRS, near.len()).map(|i| near[i]) {
            parts[(a / w * 3 / h) * 4 + a % w * 4 / w].push((a, b));
        }
        let mut out = vec![[0.0f64; BLUES]; REDS];
        for part in parts.iter().filter(|p| p.len() > 40) {
            let step = |c: usize, slope: f64| -> Vec<(f64, f64)> {
                let k = (-slope).exp();
                part.iter()
                    .map(|(a, b)| {
                        let ((a, qa), (b, qb)) = (unbent(f64::from(self.small.v[*a][c]) * k), unbent(f64::from(self.small.v[*b][c]) * k));
                        (a - b, -(qa + qb) / 2.0)
                    })
                    .collect()
            };
            let g = step(1, 0.0);
            let blues: Vec<_> = (0..BLUES).map(|j| step(2, blue(j))).collect();
            let mut own = vec![[0.0f64; BLUES]; REDS];
            for (i, o) in own.iter_mut().enumerate() {
                let r = step(0, red(i));
                for (j, o) in o.iter_mut().enumerate() {
                    let mut logs = [0.0f64; 4];
                    // Products of a few terms at a time, so a pair of pixels costs three exponentials and few logarithms.
                    let mut runs = [1.0f64; 4];
                    let mut toe = 0.0;
                    for (k, ((r, g), b)) in r.iter().zip(&g).zip(&blues[j]).enumerate() {
                        let (rg, bg) = (r.0 - g.0, b.0 - g.0);
                        let e = (r.0 + g.0 + b.0) / 3.0;
                        let q = (rg * rg + bg * bg - rg * bg) / 1.5;
                        let v = 0.008f64.powi(2) + (0.04 * e).powi(2);
                        let smooth = (-q / v).exp() / v;
                        let edge = 0.5 * (-q / 0.0064).exp() / 0.0064 + 0.5 * (-q / 0.0625).exp() / 0.0625;
                        toe += r.1 + b.1;
                        for (run, share) in runs.iter_mut().zip(SMOOTH) {
                            *run *= share * smooth + (1.0 - share) * edge;
                        }
                        if k % 8 == 7 {
                            for (l, run) in logs.iter_mut().zip(&mut runs) {
                                *l += run.max(f64::MIN_POSITIVE).ln();
                                *run = 1.0;
                            }
                        }
                    }
                    let n = part.len() as f64;
                    let slope = toe - n * (red(i) + blue(j));
                    let all = logs.iter().zip(&runs).map(|(l, run)| SHADES * (l + run.max(f64::MIN_POSITIVE).ln() + slope) / n);
                    *o = log_sum(all);
                }
            }
            let all = log_sum(own.iter().flatten().copied());
            out.iter_mut().zip(&own).for_each(|(o, l)| o.iter_mut().zip(l).for_each(|(o, l)| *o += (0.6 * (l - all).exp() + 0.4 / (REDS * BLUES) as f64).ln()));
        }
        Some(out)
    }
}
