//! Steps from one patch of the picture to another, near or far.

use super::*;

/// The picture as some three hundred patches of one tone and colour each: their colours, and how many pixels each holds.
pub struct Mosaic(Vec<([f64; 3], f64)>);

impl Mosaic {
    pub fn of(s: &Scene, soft: &Soft) -> Mosaic {
        /// One pixel in this many is laid in its patch.
        const LAID: usize = 4;
        let on: Vec<usize> = (0..s.w * s.h).filter(|i| s.on[*i]).collect();
        let place = |i: usize| {
            let v = soft.v.v[i];
            [v[0] * 4.0, v[1] * 4.0, v[2] * 4.0, (i / s.w) as f32 / 40.0, (i % s.w) as f32 / 40.0]
        };
        let mut centres: Vec<[f32; 5]> = spread(280.min(on.len() / 40 + 5), on.len()).map(|i| place(on[i])).collect();
        let sample: Vec<[f32; 5]> = on.iter().step_by((on.len() / 12000).max(1)).map(|i| place(*i)).collect();
        for _ in 0..4 {
            let nearest = Nearest::of(&centres);
            let mut sums = vec![[0.0f64; 6]; centres.len()];
            for p in &sample {
                let o = &mut sums[nearest.to(p)];
                (0..5).for_each(|k| o[k] += f64::from(p[k]));
                o[5] += 1.0;
            }
            centres = sums.iter().filter(|o| o[5] > 3.0).map(|o| std::array::from_fn(|k| (o[k] / o[5]) as f32)).collect();
            if centres.is_empty() {
                return Mosaic(Vec::new());
            }
        }
        let nearest = Nearest::of(&centres);
        let mut patches = vec![([0.0f64; 3], 0.0f64); centres.len()];
        for i in on.iter().step_by(LAID) {
            let o = &mut patches[nearest.to(&place(*i))];
            (0..3).for_each(|c| o.0[c] += f64::from(s.even.v[*i][c]));
            o.1 += 1.0;
        }
        Mosaic(patches.into_iter().map(|(sum, n)| (sum.map(|v| v / n.max(1.0)), n * LAID as f64)).collect())
    }
}

/// The nearest centre to a point, the centres sorted along the picture's height so most are never weighed.
struct Nearest {
    sorted: Vec<([f32; 5], usize)>,
}

impl Nearest {
    fn of(centres: &[[f32; 5]]) -> Nearest {
        let mut sorted: Vec<([f32; 5], usize)> = centres.iter().copied().zip(0..).collect();
        sorted.sort_unstable_by(|a, b| a.0[3].total_cmp(&b.0[3]));
        Nearest { sorted }
    }

    fn to(&self, p: &[f32; 5]) -> usize {
        let from = self.sorted.partition_point(|c| c.0[3] < p[3]);
        let (mut best, mut at) = (f32::INFINITY, 0);
        let mut weigh = |c: &([f32; 5], usize)| {
            let away = (c.0[3] - p[3]).powi(2);
            if away >= best {
                return false;
            }
            let d: f32 = (0..5).map(|k| (c.0[k] - p[k]) * (c.0[k] - p[k])).sum();
            if d < best {
                (best, at) = (d, c.1);
            }
            true
        };
        // Both ways out at once would weigh fewer still; one then the other is enough.
        for c in &self.sorted[from..] {
            if !weigh(c) {
                break;
            }
        }
        for c in self.sorted[..from].iter().rev() {
            if !weigh(c) {
                break;
            }
        }
        at
    }
}

/// Every pair of patches, near or far.
pub fn pairs(s: &Scene, m: &Mosaic) -> Option<Ratios> {
    let mut steps = Vec::with_capacity(m.0.len() * m.0.len() / 2);
    for (i, a) in m.0.iter().enumerate() {
        for b in &m.0[i + 1..] {
            let d = [0, 1, 2].map(|c| a.0[c] - b.0[c]);
            steps.push((d, a.1.min(b.1).sqrt() * say(&d, 0.25)));
        }
    }
    s.back(shared(&steps, WIDTH, NEED))
}

/// The shortest thread through the patches' colours: its long straight runs follow the light.
pub fn thread(s: &Scene, m: &Mosaic) -> Option<Ratios> {
    let on: Vec<[f64; 3]> = m.0.iter().filter(|p| p.1 > 20.0).map(|p| p.0).collect();
    let n = on.len();
    if n < 15 {
        return None;
    }
    let apart = |a: usize, b: usize| length(&[0, 1, 2].map(|c| on[a][c] - on[b][c]));
    let mut knots: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    let mut near: Vec<(f64, usize)> = (0..n).map(|i| (apart(0, i), 0)).collect();
    let mut held = vec![false; n];
    held[0] = true;
    for _ in 1..n {
        let next = (0..n).filter(|i| !held[*i]).min_by(|a, b| near[*a].0.total_cmp(&near[*b].0))?;
        let (l, from) = near[next];
        held[next] = true;
        knots[from].push((next, l));
        knots[next].push((from, l));
        for i in 0..n {
            let d = apart(next, i);
            if d < near[i].0 {
                near[i] = (d, next);
            }
        }
    }
    let mut steps = Vec::new();
    // Every walk of three to eight knots, weighed by how straight the thread runs.
    for a in 0..n {
        let mut walks = vec![(a, usize::MAX, 0, 0.0)];
        while let Some((at, before, k, run)) = walks.pop() {
            if k >= 3 && at > a {
                let d = [0, 1, 2].map(|c| on[at][c] - on[a][c]);
                let q = length(&d);
                steps.push((d, (q / run).powi(4) * q.min(2.0)));
            }
            if k < 8 {
                walks.extend(knots[at].iter().filter(|(b, _)| *b != before).map(|(b, l)| (*b, at, k + 1, run + l)));
            }
        }
    }
    s.back(shared(&steps, 0.07, NEED))
}
