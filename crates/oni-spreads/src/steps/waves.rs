//! Readings of the whole picture at once, by its transform.

use super::*;

/// The cloud of colours slid over itself: it fits again along the light.
pub fn slid(s: &Scene) -> Option<Ratios> {
    const BINS: usize = 192;
    const N: usize = 512;
    let middle = [0, 1, 2].map(|c| median(&mut s.few.iter().map(|p| p[c]).collect::<Vec<_>>()));
    let f = Fourier::new(N);
    let side = |c: usize| {
        let mut bins = vec![[0.0f32; 1]; BINS * BINS];
        for p in &s.few {
            let (i, j) = ((p[c] - middle[c] + 6.0) * 16.0, (p[1] - middle[1] + 6.0) * 16.0);
            if (0.0..=192.0).contains(&i) && (0.0..=192.0).contains(&j) {
                bins[(i as usize).min(BINS - 1) * BINS + (j as usize).min(BINS - 1)][0] += 1.0;
            }
        }
        let mut a = vec![Complex::default(); N * N];
        for (i, v) in blurred(&Plane { w: BINS, h: BINS, v: bins }, 0.7, 4.0).v.iter().enumerate() {
            a[i / BINS * N + i % BINS] = Complex(v[0].sqrt(), 0.0);
        }
        f.square(&mut a, false);
        a.iter_mut().for_each(|v| *v = Complex(v.0 * v.0 + v.1 * v.1, 0.0));
        f.square(&mut a, true);
        let at = |y: f64, x: f64| {
            let (i, j) = (y as usize, x as usize);
            let (dy, dx) = (y - i as f64, x - j as f64);
            let v = |i: usize, j: usize| f64::from(a[i * N + j].0);
            (v(i, j) * (1.0 - dx) + v(i, j + 1) * dx) * (1.0 - dy) + (v(i + 1, j) * (1.0 - dx) + v(i + 1, j + 1) * dx) * dy
        };
        let slope = |i: usize| -0.7 + 0.025 * i as f64;
        let e: Vec<f64> = (0..57)
            .map(|i| {
                let k = slope(i).exp();
                let n = k.hypot(1.0);
                (8..44).map(|r| f64::from(r) * at(f64::from(r) * k / n, f64::from(r) / n)).sum()
            })
            .collect();
        let i = (0..e.len()).fold(0, |t, i| if e[i] > e[t] { i } else { t });
        (i > 0 && i + 1 < e.len()).then(|| slope(i) + 0.025 * 0.5 * (e[i + 1] - e[i - 1]) / (2.0 * e[i] - e[i + 1] - e[i - 1]).max(1e-9))
    };
    s.back(Some([side(0)?, side(2)?]))
}

/// The waves the three layers beat together, and each one's strength on them.
pub fn in_unison(s: &Scene) -> Option<Ratios> {
    const N: usize = 64;
    let f = Fourier::new(N);
    let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (N - 1) as f32).cos()).collect();
    let mut own = vec![[0.0f64; 3]; N * N];
    let mut with = vec![[[0.0f64; 2]; 2]; N * N];
    let mut tiles = 0;
    for y in (0..(s.h + 1).saturating_sub(N)).step_by(N / 2) {
        for x in (0..(s.w + 1).saturating_sub(N)).step_by(N / 2) {
            let place = |i: usize| (y + i / N) * s.w + x + i % N;
            let on = (0..N * N).filter(|i| s.on[place(*i)]).count();
            if (on as f64) < 0.9 * (N * N) as f64 {
                continue;
            }
            tiles += 1;
            let waves = [0, 1, 2].map(|c| {
                // Pixels in the toe take the tile's mean, which leaves nothing of them once it is taken off.
                let mean = (0..N * N).map(place).filter(|i| s.on[*i]).map(|i| s.even.v[i][c]).sum::<f32>() / on as f32;
                let mut t: Vec<Complex> =
                    (0..N * N).map(|i| Complex(if s.on[place(i)] { (s.even.v[place(i)][c] - mean) * window[i / N] * window[i % N] } else { 0.0 }, 0.0)).collect();
                f.square(&mut t, false);
                t
            });
            for i in (0..N * N).filter(|i| i % N <= N / 2) {
                let p = |a: usize, b: usize| {
                    let (a, b) = (waves[a][i], waves[b][i]);
                    [f64::from(a.0 * b.0 + a.1 * b.1), f64::from(a.1 * b.0 - a.0 * b.1)]
                };
                (0..3).for_each(|c| own[i][c] += p(c, c)[0]);
                for (o, c) in with[i].iter_mut().zip(SIDES) {
                    let v = p(c, 1);
                    *o = [o[0] + v[0], o[1] + v[1]];
                }
            }
        }
    }
    if tiles < 6 {
        return None;
    }
    let half = |i: usize| if i >= N / 2 { i as f64 - N as f64 } else { i as f64 };
    let slow: Vec<usize> = (0..N * N)
        .filter(|i| i % N <= N / 2)
        .filter(|i| {
            let r = half(i / N).hypot((i % N) as f64) / N as f64;
            r > 0.02 && r < 0.25
        })
        .collect();
    let as_one = |i: usize| {
        [0, 1].into_iter().fold(f64::INFINITY, |least, k| {
            let [re, im] = with[i][k];
            let m = re.hypot(im);
            let co = if re > 0.9 * m { m * m / (own[i][SIDES[k]] * own[i][1] + 1e-12) } else { 0.0 };
            least.min(co)
        })
    };
    let co: Vec<f64> = slow.iter().map(|i| as_one(*i)).collect();
    let from = crate::math::share(&mut co.clone(), 0.75).max(0.5);
    let kept: Vec<usize> = slow.iter().zip(&co).filter(|(_, c)| **c >= from).map(|(i, _)| *i).collect();
    if kept.len() < 8 {
        return None;
    }
    s.back(Some(SIDES.map(|c| 0.5 * median(&mut kept.iter().map(|i| own[*i][c] / own[*i][1]).collect::<Vec<_>>()).ln())))
}
