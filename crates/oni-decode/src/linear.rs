//! The camera's 16-bit image to linear Rec. 2020 floats through the frame's matrix, turned upright.

use std::os::raw::c_ushort;

/// LibRaw's `flip` as `flip_index` reads it: 4 swaps rows and columns, then 2 mirrors the rows and
/// 1 the columns, so 3 is a half turn, 5 a quarter turn left and 6 a quarter turn right.
pub fn upright(flip: i32, (w, h): (usize, usize)) -> (usize, usize) {
    if flip & 4 != 0 { (h, w) } else { (w, h) }
}

/// The share of a channel's ceiling where it starts being read as cut, and where it wholly is.
const CUT: (f32, f32) = (0.92, 0.99);

/// A pixel's channels as LibRaw scales them, a neutral equal on the three, `top` where each is cut. The balance leaves the
/// first cut the lowest: it takes the middle of the two others where they pass it, and a pixel cut on all three is neutral.
fn unclipped(cam: [f32; 3], top: [f32; 3]) -> [f32; 3] {
    if (0..3).all(|c| cam[c] < CUT.0 * top[c]) {
        return cam;
    }
    let cut: [f32; 3] = std::array::from_fn(|c| {
        let t = ((cam[c] / top[c] - CUT.0) / (CUT.1 - CUT.0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    });
    let raised: [f32; 3] = std::array::from_fn(|c| cam[c] + cut[c] * (0.5 * (cam[(c + 1) % 3] + cam[(c + 2) % 3]) - cam[c]).max(0.0));
    let whole = cut[0].min(cut[1]).min(cut[2]);
    let light = raised[0].max(raised[1]).max(raised[2]);
    raised.map(|v| v + whole * (light - v))
}

/// How a 16-bit image is read upright: `window` (x0, y0, width, height) of it, `stride` pixels a row of three channels, through
/// `matrix` and turned by `flip`, a light the sensor cut rebuilt where `ceiling` tells each channel's.
pub(crate) struct Turned {
    pub stride: usize,
    pub window: (usize, usize, usize, usize),
    pub flip: i32,
    pub matrix: [[f32; 3]; 3],
    pub ceiling: Option<[f32; 3]>,
}

impl Turned {
    /// The upright picture's sides.
    pub fn sides(&self) -> (usize, usize) {
        upright(self.flip, (self.window.2, self.window.3))
    }

    /// The upright rows from `from` on of `raw` into `out`, on every core: 24 MP in one loop take 0.3 s.
    pub fn read(&self, raw: &[c_ushort], from: usize, out: &mut [[f32; 4]]) {
        let Turned { stride, window: (x0, y0, w, h), flip, matrix: m, ceiling } = *self;
        let (ow, _) = self.sides();
        let linear = |p: &[c_ushort]| {
            let cam = [p[0] as f32 / 65535.0, p[1] as f32 / 65535.0, p[2] as f32 / 65535.0];
            let cam = ceiling.map_or(cam, |top| unclipped(cam, top));
            let t = |r: usize| m[r][0] * cam[0] + m[r][1] * cam[1] + m[r][2] * cam[2];
            [t(0), t(1), t(2), 1.0]
        };
        let source = |row: usize, col: usize| {
            let (mut sr, mut sc) = if flip & 4 != 0 { (col, row) } else { (row, col) };
            if flip & 2 != 0 {
                sr = h - 1 - sr;
            }
            if flip & 1 != 0 {
                sc = w - 1 - sc;
            }
            ((y0 + sr) * stride + x0 + sc) * 3
        };
        crate::frame::shared(ow, out, |first, rows| {
            for (r, row) in rows.chunks_mut(ow.max(1)).enumerate() {
                let y = from + first + r;
                if flip == 0 {
                    let at = source(y, 0);
                    for (out, p) in row.iter_mut().zip(raw[at..at + 3 * ow].chunks_exact(3)) {
                        *out = linear(p);
                    }
                } else {
                    for (x, out) in row.iter_mut().enumerate() {
                        let at = source(y, x);
                        *out = linear(&raw[at..at + 3]);
                    }
                }
            }
        });
    }
}

/// Every row of `Turned::read` at once.
#[cfg(test)]
pub(crate) fn converted(raw: &[c_ushort], stride: usize, window: (usize, usize, usize, usize), flip: i32, m: &[[f32; 3]; 3], ceiling: Option<[f32; 3]>) -> Vec<[f32; 4]> {
    let turned = Turned { stride, window, flip, matrix: *m, ceiling };
    let (w, h) = turned.sides();
    let mut pixels = vec![[0.0f32; 4]; w * h];
    turned.read(raw, 0, &mut pixels);
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn a_light_the_sensor_cut_is_neutral_and_an_open_colour_is_kept() {
        // A camera twice as sensitive in green as in red: green is cut at 1, red at 0.5 of the counts' range before the balance.
        let top = [1.0, 0.5, 0.8];
        let spread = |p: [f32; 3]| p.iter().fold(0.0f32, |a, v| a.max(*v)) - p.iter().fold(9.0f32, |a, v| a.min(*v));
        assert!(spread(unclipped(top, top)) < 1e-6 && unclipped(top, top)[0] == 1.0);
        // Twin: as the sensor gives it, that white is magenta.
        assert!(spread(top) > 0.4);
        // Below the ceiling nothing moves, nor does a vivid colour cut in its own channel.
        for open in [[0.9, 0.4, 0.7], [0.1, 0.45, 0.05], [1.0, 0.1, 0.05], [0.3, 0.5, 0.1]] {
            assert_eq!(unclipped(open, top), open);
        }
        // An orange lamp, cut in red and green, blue open: green goes between the two.
        let lamp = unclipped([1.0, 0.5, 0.4], top);
        assert!((lamp[1] - 0.7).abs() < 1e-6 && lamp[0] == 1.0 && lamp[2] == 0.4, "{lamp:?}");
        // A ramp to white never steps back.
        let ramp: Vec<f32> = (0..=200).map(|i| unclipped(top.map(|t| (i as f32 / 200.0 * 0.95).min(t)), top)[1]).collect();
        assert!(ramp.windows(2).all(|w| w[1] >= w[0] - 1e-6));
    }

    /// A 3 × 2 window inside a 4 × 3 sensor whose red channel numbers each pixel by its place.
    fn turned(flip: i32) -> (usize, Vec<u16>) {
        let mut raw = vec![0u16; 4 * 3 * 3];
        for (i, p) in raw.chunks_exact_mut(3).enumerate() {
            p[0] = i as u16;
        }
        let out = converted(&raw, 4, (1, 1, 3, 2), flip, &IDENTITY, None);
        let (w, _) = upright(flip, (3, 2));
        (w, out.iter().map(|p| (p[0] * 65535.0).round() as u16).collect())
    }

    #[test]
    fn each_flip_turns_the_window_as_libraw_s_flip_index() {
        // The window reads sensor places 5 6 7 / 9 10 11.
        assert_eq!(turned(0), (3, vec![5, 6, 7, 9, 10, 11]));
        assert_eq!(turned(3), (3, vec![11, 10, 9, 7, 6, 5]), "a half turn");
        assert_eq!(turned(6), (2, vec![9, 5, 10, 6, 11, 7]), "a quarter turn right: the bottom row becomes the left column");
        assert_eq!(turned(5), (2, vec![7, 11, 6, 10, 5, 9]), "a quarter turn left");
        // Read a row at a time, the rows are the whole's; twin, each a row late.
        for flip in [0, 3, 5, 6] {
            let raw: Vec<u16> = (0..4 * 3 * 3).map(|i| i as u16 * 900).collect();
            let turned = Turned { stride: 4, window: (1, 1, 3, 2), flip, matrix: IDENTITY, ceiling: None };
            let ((w, h), whole) = (turned.sides(), converted(&raw, 4, (1, 1, 3, 2), flip, &IDENTITY, None));
            let by_rows = |late: usize| {
                let mut out = vec![[0.0f32; 4]; w * h];
                out.chunks_mut(w).enumerate().for_each(|(y, row)| turned.read(&raw, (y + late) % h, row));
                out
            };
            assert!(by_rows(0) == whole && by_rows(1) != whole, "flip {flip}");
        }
        // Twin: the two quarter turns are not the same picture.
        assert_ne!(turned(5), turned(6));
    }
}
