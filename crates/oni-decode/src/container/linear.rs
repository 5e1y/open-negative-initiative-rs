//! A linear scan's samples: normalised by its table, its black and its white, read by rows from the file's bytes.

use super::*;
use crate::Frame;

/// The file's own linear channels, normalised by its table, black and white; `longest_side`
/// subsamples while reading, a comb mean per step so grain does not fold into colour noise.
pub fn linear(path: &Path, longest_side: Option<f64>) -> Option<Linear> {
    held(path, longest_side).map(Frame::whole)
}

/// `linear`, the file's bytes held in place of its floats until their rows are read.
pub fn held(path: &Path, longest_side: Option<f64>) -> Option<Frame> {
    let cut = crate::share::cut_of(path);
    let (bytes, reading) = crate::share::whole(cut.as_ref().map_or(path, |c| &c.scan)).ok()?;
    drop(reading);
    part(bytes, longest_side, cut.map(|c| c.frame))
}

/// `linear` on bytes already read.
pub fn decode(bytes: &[u8], longest_side: Option<f64>) -> Option<Linear> {
    part(bytes.to_vec(), longest_side, None).map(Frame::whole)
}

/// How the samples of the image's part asked for are found and normalised.
struct Samples {
    d: Directory,
    little: bool,
    left: usize,
    top: usize,
    wide: usize,
    high: usize,
    step: usize,
    row_bytes: usize,
    tile_bytes: usize,
    black: [f64; 3],
    white: [f64; 3],
    /// The curve the samples index onto the white level: skipping it darkens everything about 250 times.
    table: Option<Vec<f64>>,
}

/// The image's part `frame` alone, no sample read outside it; none when not one of its pixels is readable.
fn part(bytes: Vec<u8>, longest_side: Option<f64>, frame: Option<oni_settings::cut::Frame>) -> Option<Frame> {
    let (d, little) = {
        let r = reader(Bytes::Slice(&bytes))?;
        if classify(&r)? != Kind::LinearRgb {
            return None;
        }
        (main_directory(&r)?, r.little)
    };
    // Rounded up, so the result never exceeds the side asked for.
    let (left, top, wide, high) = frame.map_or((0, 0, d.width, d.height), |f| f.pixels((d.width, d.height)));
    let step = longest_side.map_or(1, |s| ((wide.max(high) as f64 / s).ceil() as usize).max(1));
    let (out_w, out_h) = ((wide / step).max(1), (high / step).max(1));
    let bps = d.bits_per_sample / 8;
    let row_bytes = d.width.checked_mul(d.samples_per_pixel)?.checked_mul(bps)?;
    let tile_bytes = d.tile_width.checked_mul(d.samples_per_pixel)?.checked_mul(bps)?;
    out_w.checked_mul(out_h)?.checked_mul(16)?;
    let full = ((1u64 << d.bits_per_sample) - 1) as f64;
    let white = std::array::from_fn(|c| {
        let w = if d.white_level.is_empty() { full } else { d.white_level[c.min(d.white_level.len() - 1)] };
        if w > 0.0 { w } else { full }
    });
    let black = std::array::from_fn(|c| if d.black_level.is_empty() { 0.0 } else { d.black_level[c.min(d.black_level.len() - 1)] });
    let table = (!d.linearization.is_empty()).then(|| d.linearization.iter().map(|&v| f64::from(v)).collect());
    let samples = Samples { d, little, left, top, wide, high, step, row_bytes, tile_bytes, black, white, table };
    let readable = (0..out_h).any(|oy| {
        let mut row = vec![[0.0f32; 4]; out_w];
        samples.row(&bytes, &samples.columns(out_w), oy, &mut row)
    });
    readable.then(|| {
        Frame::new(out_w, out_h, move |from, out| {
            let columns = samples.columns(out_w);
            crate::frame::shared(out_w, out, |first, rows| {
                rows.chunks_mut(out_w).enumerate().for_each(|(r, row)| {
                    samples.row(&bytes, &columns, from + first + r, row);
                });
            });
        })
    })
}

impl Samples {
    /// Where row `y` of the image starts in the file.
    fn row_offset(&self, y: usize) -> Option<usize> {
        let d = &self.d;
        if !d.strip_offsets.is_empty() {
            let rps = if d.rows_per_strip > 0 { d.rows_per_strip } else { d.height };
            let strip = y / rps;
            return Some(*d.strip_offsets.get(strip)? as usize + (y - strip * rps) * self.row_bytes);
        }
        // One column of tiles spanning the width only; a real tile grid would need reassembly. A
        // tile's rows run its own width, padding past the image's included.
        if d.tile_width < d.width || d.tile_length == 0 {
            return None;
        }
        let tile = y / d.tile_length;
        Some(*d.tile_offsets.get(tile)? as usize + (y - tile * d.tile_length) * self.tile_bytes)
    }

    fn value(&self, r: &Reader, i: usize, c: usize) -> Option<f64> {
        let (d, float) = (&self.d, self.d.sample_format == 3);
        let mut raw = match d.bits_per_sample {
            8 => f64::from(r.u8(i)?),
            16 => f64::from(r.u16(i)?),
            _ => {
                let v = r.u32(i)?;
                if float { f64::from(f32::from_bits(v)) } else { f64::from(v) }
            }
        };
        // An index clamped both ends, never built from a float sample, which may carry NaN.
        if let Some(t) = &self.table
            && !float
        {
            raw = t[(if raw.is_finite() { raw } else { 0.0 } as usize).min(t.len() - 1)];
        }
        Some(if float && self.table.is_none() { raw } else { (raw - self.black[c]) / (self.white[c] - self.black[c]).max(1.0) })
    }

    /// Each output column's taps, in bytes from its row's start.
    fn columns(&self, out_w: usize) -> Vec<usize> {
        let (offsets, pixel) = (comb_offsets(self.step), self.d.samples_per_pixel * self.d.bits_per_sample / 8);
        (0..out_w).flat_map(|ox| offsets.iter().map(move |&o| (self.left + (ox * self.step + o).min(self.wide - 1)) * pixel).collect::<Vec<_>>()).collect()
    }

    /// Output row `oy` into `out`, a pixel past the file's end left clear; whether one was read.
    fn row(&self, bytes: &[u8], columns: &[usize], oy: usize, out: &mut [[f32; 4]]) -> bool {
        let r = Reader { bytes: Bytes::Slice(bytes), little: self.little };
        let (offsets, bps) = (comb_offsets(self.step), self.d.bits_per_sample / 8);
        let rows: Vec<usize> = offsets.iter().filter_map(|&o| self.row_offset(self.top + (oy * self.step + o).min(self.high - 1))).collect();
        let mut wrote = false;
        for (out, columns) in out.iter_mut().zip(columns.chunks_exact(offsets.len())) {
            let (mut s, mut taken) = ([0.0f64; 3], 0usize);
            for &base in &rows {
                for &col in columns {
                    let i = base + col;
                    let (Some(a), Some(b), Some(c)) = (self.value(&r, i, 0), self.value(&r, i + bps, 1), self.value(&r, i + 2 * bps, 2)) else { continue };
                    s[0] += a;
                    s[1] += b;
                    s[2] += c;
                    taken += 1;
                }
            }
            let n = taken as f64;
            *out = if taken > 0 { [(s[0] / n) as f32, (s[1] / n) as f32, (s[2] / n) as f32, 1.0] } else { [0.0; 4] };
            wrote |= taken > 0;
        }
        wrote
    }
}
