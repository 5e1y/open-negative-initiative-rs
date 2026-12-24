//! The picture on a scan, found by two small networks: the first sees the whole scan and says where each side may lie, the
//! second looks at a band round each side at the scan's own size and says where the edge runs in it.

use super::network::{Map, band, whole};

/// Their weights, i8 with a scale a filter, in the order the layers read them. The first network votes twice, as it stood
/// halfway through its lessons and at their end: each errs on other scans than the other.
static WHOLE: [&[u8]; 2] = [include_bytes!("whole.bin"), include_bytes!("whole-again.bin")];
static BAND: &[u8] = include_bytes!("band.bin");
/// The first network's canvas across, and the second's band, across the edge and along it: the sizes they were taught at.
const CANVAS: usize = 192;
const ACROSS: usize = 64;
const ALONG: usize = 96;
/// The share of the picture the band reaches on both sides of the edge, and the one it runs past the corners.
const REACH: f32 = 0.12;
const PAST: f32 = 0.04;
/// How far a picture may stand from its format, in its logarithm, the spread of the makers' gates, and how many times
/// that before one of its sides is cut and the format says nothing.
const GATE: f32 = 0.02;
const LOST: f32 = 4.0;
/// The share of the scan under which a picture is looked at again, from this share of its own size around it: the gap
/// between two frames of a strip is a pixel or two from afar.
const SMALL: f32 = 0.6;
const AROUND: f32 = 0.25;
/// The places one side is tried at, and the shortest picture, a share of the scan.
const PLACES: usize = 6;
const LEAST: f32 = 0.08;

/// Pixels as a screen shows them, 0 to 1 a channel, in rows, top first.
#[derive(Clone)]
pub(super) struct Scan {
    pub pixels: Vec<[f32; 3]>,
    pub w: usize,
    pub h: usize,
}

/// A rectangle's left, top, right and bottom, in pixels.
type Sides = [f32; 4];

impl Scan {
    /// Rows and columns exchanged.
    fn turned(&self) -> Scan {
        let (w, h) = (self.w, self.h);
        Scan { pixels: (0..w * h).map(|i| self.pixels[i % h * w + i / h]).collect(), w: h, h: w }
    }

    fn cut(&self, [left, top, right, bottom]: [usize; 4]) -> Scan {
        let pixels = (top..bottom).flat_map(|y| self.pixels[y * self.w + left..y * self.w + right].iter().copied()).collect();
        Scan { pixels, w: right - left, h: bottom - top }
    }

    /// `w` by `h`, each pixel the mean of the area it covers.
    pub fn reduced(&self, w: usize, h: usize) -> Scan {
        let (xs, ys) = (shares(self.w, w), shares(self.h, h));
        let mut out = Vec::with_capacity(w * h);
        let mut row = vec![[0.0f32; 3]; self.w];
        for y in &ys {
            row.fill([0.0; 3]);
            for &(j, a) in y {
                for (r, p) in row.iter_mut().zip(&self.pixels[j * self.w..][..self.w]) {
                    (0..3).for_each(|c| r[c] += a * p[c]);
                }
            }
            out.extend(xs.iter().map(|x| x.iter().fold([0.0; 3], |s: [f32; 3], &(j, a)| [0, 1, 2].map(|c| s[c] + a * row[j][c]))));
        }
        Scan { pixels: out, w, h }
    }

    /// The pixel at `x`, `y`, points of the scan, read between its four neighbours; none past its edges.
    fn at(&self, x: f32, y: f32) -> Option<[f32; 3]> {
        if x <= 0.0 || y <= 0.0 || x >= self.w as f32 || y >= self.h as f32 {
            return None;
        }
        let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy, x1, y1) = (x - x0 as f32, y - y0 as f32, (x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let [a, b, c, d] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| self.pixels[y * self.w + x]);
        Some([0, 1, 2].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy))
    }
}

/// The pixels of `from` each of `to` covers, with the share it takes of each.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    let cover = |i: usize| {
        let middle = (i as f32 + 0.5) * step;
        let (a, b) = if step >= 1.0 { (i as f32 * step, (i + 1) as f32 * step) } else { (middle - 0.5, middle + 0.5) };
        let whole = b.min(from as f32) - a.max(0.0);
        (a.floor().max(0.0) as usize..(b.ceil() as usize).min(from)).map(|j| (j, ((b.min(j as f32 + 1.0) - a.max(j as f32)) / whole).max(0.0))).collect()
    };
    (0..to).map(cover).collect()
}

/// `read` on `scan` lying down, as both networks see it, its answer turned back with it.
fn lying(scan: &Scan, read: impl Fn(&Scan) -> Sides) -> Sides {
    if scan.w >= scan.h {
        return read(scan);
    }
    let [a, b, c, d] = read(&scan.turned());
    [b, a, d, c]
}

/// The picture's left, top, right and bottom as shares of `scan`; `format` its long side over its short one where known.
/// The whole scan where it is cropped to its picture.
pub(super) fn found(scan: &Scan, format: Option<f32>) -> [f64; 4] {
    let r = lying(scan, |scan| {
        let near = nearer(scan, looked(scan, format), format);
        edged(scan, near)
    });
    let sizes = [scan.w, scan.h].map(|v| v as f64);
    [0, 1, 2, 3].map(|s| f64::from(r[s]) / sizes[s % 2])
}

fn held(scan: &Scan, r: Sides) -> Sides {
    [0, 1, 2, 3].map(|s| r[s].clamp(0.0, [scan.w, scan.h][s % 2] as f32))
}

/// `r` looked at again from nearer where it is a small part of `scan`.
fn nearer(scan: &Scan, r: Sides, format: Option<f32>) -> Sides {
    let long = (r[2] - r[0]).max(r[3] - r[1]);
    if long >= SMALL * scan.w as f32 {
        return r;
    }
    let by = AROUND * long;
    let part = held(scan, [r[0] - by, r[1] - by, r[2] + by, r[3] + by]).map(|v| v.round() as usize);
    let seen = lying(&scan.cut(part), |near| looked(near, format));
    [0, 1, 2, 3].map(|s| seen[s] + part[s % 2] as f32)
}

/// `r` with each side laid on the edge its band shows; the whole of `scan` where nothing is left to look along.
fn edged(scan: &Scan, r: Sides) -> Sides {
    let size = [r[2] - r[0], r[3] - r[1]];
    if size[0] < 8.0 || size[1] < 8.0 {
        return [0.0, 0.0, scan.w as f32, scan.h as f32];
    }
    let edge = |s: usize| places(&chances(&band(&strip(scan, r, s), BAND)), 1)[0].0 / ACROSS as f32 - 1.0;
    held(scan, [0, 1, 2, 3].map(|s| r[s] + inward(s) * size[s % 2] * REACH * edge(s)))
}

/// The way in from side `s`, left, top, right or bottom.
fn inward(s: usize) -> f32 {
    if s < 2 { 1.0 } else { -1.0 }
}

/// What both networks read of pixel `p` in a map's first planes: its channels, and its luminance with the shadows stretched.
fn lay(m: &mut Map, at: usize, p: [f32; 3]) {
    let light = (0.25 * p[0] + 0.6 * p[1] + 0.15 * p[2] + 1.0 / 64.0).log2() / 6.0 + 0.5;
    let n = m.h * m.w;
    [p[0] - 0.5, p[1] - 0.5, p[2] - 0.5, light].into_iter().enumerate().for_each(|(c, v)| m.d[c * n + at] = v);
}

/// The likeliest rectangle of `scan`, lying down, as the first network sees it.
fn looked(scan: &Scan, format: Option<f32>) -> Sides {
    let k = CANVAS as f32 / scan.w as f32;
    let (w, h) = (((scan.w as f32 * k).round() as usize).max(8), ((scan.h as f32 * k).round() as usize).max(8));
    let small = scan.reduced(w, h);
    // Whole blocks of the network's 32 rows, where the scan lies said beside each pixel and its place on it.
    let mut m = Map::new(7, h.div_ceil(32).max(2) * 32, CANVAS);
    let n = m.h * CANVAS;
    for (i, p) in small.pixels.iter().enumerate() {
        let (x, y) = (i % w, i / w);
        let at = y * CANVAS + x;
        lay(&mut m, at, *p);
        m.d[4 * n + at] = 1.0;
        m.d[5 * n + at] = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
        m.d[6 * n + at] = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
    }
    let votes = WHOLE.map(|weights| whole(&m, weights).map(|side| chances(&side)));
    let [lefts, tops, rights, bottoms] = [0, 1, 2, 3].map(|s| places(&votes[0][s].iter().zip(&votes[1][s]).map(|(a, b)| (a + b) / 2.0).collect::<Vec<_>>(), PLACES));
    let (mut best, mut r) = (f32::MIN, [0.0, 0.0, w as f32, h as f32]);
    for &(left, a) in &lefts {
        for &(right, b) in rights.iter().filter(|(right, _)| right - left >= LEAST * w as f32) {
            for &(top, c) in &tops {
                for &(bottom, d) in bottoms.iter().filter(|(bottom, _)| bottom - top >= LEAST * h as f32) {
                    let off = format.map_or(0.0, |f| (((right - left) / (bottom - top)).ln().abs() - f.ln()).abs() / GATE);
                    let likely = a + b + c + d - 0.5 * off.min(LOST).powi(2);
                    if likely > best {
                        (best, r) = (likely, [left, top, right, bottom]);
                    }
                }
            }
        }
    }
    r.map(|v| v / k)
}

/// The band round side `s` of `r`, from outside in, each cell the mean of four points.
fn strip(scan: &Scan, r: Sides, s: usize) -> Map {
    let size = [r[2] - r[0], r[3] - r[1]];
    let (deep, long) = (size[s % 2], size[1 - s % 2]);
    let mut m = Map::new(6, ALONG, ACROSS);
    let n = ALONG * ACROSS;
    for at in 0..n {
        let (i, j) = (at % ACROSS, at / ACROSS);
        let points = [0, 1, 2, 3].map(|v| {
            let across = r[s] + inward(s) * deep * REACH * (((2 * i + v % 2) as f32 + 0.5) / ACROSS as f32 - 1.0);
            let along = r[1 - s % 2] + long * (((2 * j + v / 2) as f32 + 0.5) / (2 * ALONG) as f32 * (1.0 + 2.0 * PAST) - PAST);
            if s.is_multiple_of(2) { scan.at(across, along) } else { scan.at(along, across) }
        });
        let seen = points.iter().flatten().count() as f32;
        if seen > 0.0 {
            lay(&mut m, at, [0, 1, 2].map(|c| points.iter().flatten().map(|p| p[c]).sum::<f32>() / seen));
            m.d[4 * n + at] = seen / 4.0;
        }
        m.d[5 * n + at] = (i as f32 + 0.5) / ACROSS as f32 * 2.0 - 1.0;
    }
    m
}

/// The chance of each place of a side, one in all, from its scores.
fn chances(logits: &[f32]) -> Vec<f32> {
    let top = logits.iter().copied().fold(f32::MIN, f32::max);
    let all: f32 = logits.iter().map(|v| (v - top).exp()).sum();
    logits.iter().map(|v| (v - top).exp() / all).collect()
}

/// The `most` likeliest places of a side, the best first, each with the logarithm of the chance gathered round it.
fn places(chance: &[f32], most: usize) -> Vec<(f32, f32)> {
    const ROUND: usize = 3;
    let mut chance = chance.to_vec();
    let mut out = Vec::new();
    for _ in 0..most {
        let peak = (0..chance.len()).max_by(|&a, &b| chance[a].total_cmp(&chance[b])).unwrap_or(0);
        let near = peak.saturating_sub(ROUND)..(peak + ROUND + 1).min(chance.len());
        let sum: f32 = chance[near.clone()].iter().sum();
        if sum < 1e-4 {
            break;
        }
        out.push((near.clone().map(|j| chance[j] * (j as f32 + 0.5)).sum::<f32>() / sum, sum.ln()));
        chance[near].fill(0.0);
    }
    out
}
