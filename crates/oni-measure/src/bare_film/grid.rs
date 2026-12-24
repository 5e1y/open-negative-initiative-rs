//! A photo's light in densities, reduced, and the medians its tones are read with.

/// The base 10 logarithm of the light of each channel: 0 at the decode's white, a denser film further under.
pub type Tone = [f32; 3];

/// The least light told from none.
const DARK: f32 = 1e-4;

pub fn density(p: [f32; 4]) -> Tone {
    [p[0], p[1], p[2]].map(|v| v.max(DARK).log10())
}

/// A tone's lightness, its channels alike.
pub fn light(t: Tone) -> f32 {
    (t[0] + t[1] + t[2]) / 3.0
}

/// How far two tones lie apart, on the channel they differ most on.
pub fn distance(a: Tone, b: Tone) -> f32 {
    [0, 1, 2].map(|c| (a[c] - b[c]).abs()).into_iter().fold(0.0, f32::max)
}

pub fn minus(a: Tone, b: Tone) -> Tone {
    [0, 1, 2].map(|c| a[c] - b[c])
}

pub fn largest(t: Tone) -> f32 {
    t[0].max(t[1]).max(t[2])
}

pub fn smallest(t: Tone) -> f32 {
    t[0].min(t[1]).min(t[2])
}

/// The value at share `p` of `values`, between its two neighbours where it falls between them.
pub fn quantile(values: &mut [f32], p: f32) -> Option<f32> {
    let last = values.len().checked_sub(1)?;
    let at = p * last as f32;
    let (_, low, over) = values.select_nth_unstable_by(at as usize, f32::total_cmp);
    let low = *low;
    let next = over.iter().copied().min_by(f32::total_cmp).unwrap_or(low);
    Some(low + (next - low) * at.fract())
}

/// Each channel's median over `tones`.
pub fn median_tone(tones: impl Iterator<Item = Tone>) -> Option<Tone> {
    let mut channels: [Vec<f32>; 3] = Default::default();
    for t in tones {
        channels.iter_mut().zip(t).for_each(|(c, v)| c.push(v));
    }
    let [r, g, b] = &mut channels;
    Some([quantile(r, 0.5)?, quantile(g, 0.5)?, quantile(b, 0.5)?])
}

/// Values laid in rows, top first.
#[derive(Clone, Debug)]
pub struct Grid<T> {
    pub width: usize,
    pub height: usize,
    pub values: Vec<T>,
}

impl<T: Copy> Grid<T> {
    pub fn of(width: usize, height: usize, value: impl Fn(usize, usize) -> T) -> Grid<T> {
        let values = (0..width * height).map(|i| value(i % width, i / width)).collect();
        Grid { width, height, values }
    }

    pub fn at(&self, x: usize, y: usize) -> T {
        self.values[y * self.width + x]
    }

    pub fn map<U: Copy>(&self, to: impl Fn(T) -> U) -> Grid<U> {
        Grid { width: self.width, height: self.height, values: self.values.iter().map(|v| to(*v)).collect() }
    }

    /// The same values with `side`, one of `SIDES`, brought to the left.
    pub fn turned(&self, side: usize) -> Grid<T> {
        let (w, h) = if side < 2 { (self.width, self.height) } else { (self.height, self.width) };
        Grid::of(w, h, |x, y| match side {
            0 => self.at(x, y),
            1 => self.at(w - 1 - x, y),
            2 => self.at(y, x),
            _ => self.at(y, w - 1 - x),
        })
    }

    pub fn cut(&self, x: std::ops::Range<usize>, y: std::ops::Range<usize>) -> Grid<T> {
        Grid::of(x.len(), y.len(), |i, j| self.at(x.start + i, y.start + j))
    }
}

/// The left, the right, the top and the bottom, in the order `Grid::turned` takes them.
pub const SIDES: usize = 4;

/// `scan` averaged down by whole blocks to `side` at most on its long side, a remainder dropped, and the block's side.
pub fn reduced(scan: &super::Scan, side: usize) -> (Grid<[f32; 4]>, usize) {
    let k = scan.width.max(scan.height).div_ceil(side).max(1);
    let (w, h) = (scan.width / k, scan.height / k);
    let mut out = vec![[0.0f32; 4]; w * h];
    let share = 1.0 / (k * k) as f32;
    for (y, row) in scan.pixels.chunks_exact(scan.width).take(h * k).enumerate() {
        let line = &mut out[y / k * w..][..w];
        for (sum, block) in line.iter_mut().zip(row.chunks_exact(k)) {
            for p in block {
                sum.iter_mut().zip(p).for_each(|(s, v)| *s += v * share);
            }
        }
    }
    (Grid { width: w, height: h, values: out }, k)
}
