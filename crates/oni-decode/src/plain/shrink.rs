//! A picture reduced on its code values, its rows turned into floats as the reduction reaches them: held whole in floats,
//! a phone's 48 MP photo took 1.6 GB to open.

use crate::Frame;
use crate::frame::shared;

/// Catmull-Rom's reach on either side, in source pixels at no reduction.
const REACH: f32 = 2.0;

fn catmull_rom(x: f32) -> f32 {
    let a = x.abs();
    let k = if a < 1.0 {
        9.0 * a.powi(3) + -15.0 * a.powi(2) + 6.0
    } else if a < 2.0 {
        -3.0 * a.powi(3) + 15.0 * a.powi(2) + -24.0 * a + 12.0
    } else {
        0.0
    };
    k / 6.0
}

/// The source samples each of `to` output ones reads out of `from`: the first, and their weights, of sum one.
fn taps(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let ratio = from as f32 / to as f32;
    let wide = ratio.max(1.0);
    let tap = |out: usize| {
        let centre = (out as f32 + 0.5) * ratio;
        let left = ((centre - REACH * wide).floor() as i64).clamp(0, from as i64 - 1);
        let right = ((centre + REACH * wide).ceil() as i64).clamp(left + 1, from as i64);
        let mut weights: Vec<f32> = (left..right).map(|i| catmull_rom((i as f32 - (centre - 0.5)) / wide)).collect();
        let sum: f32 = weights.iter().sum();
        weights.iter_mut().for_each(|w| *w /= sum);
        (left as usize, weights)
    };
    (0..to).map(tap).collect()
}

/// `frame` in `width` × `height` pixels, down its columns then along its rows, clamped on [0, 1] as codes are.
pub(super) fn shrunk(frame: &Frame, width: usize, height: usize) -> Vec<[f32; 4]> {
    let (down, along) = (taps(frame.height, height), taps(frame.width, width));
    let mut out = vec![[0.0f32; 4]; width * height];
    shared(width, &mut out, |first, rows| {
        // The source rows this run holds, from `top` on: the next output row reads most of them again.
        let (mut top, mut held): (usize, Vec<[f32; 4]>) = (down[first].0, Vec::new());
        let mut column = vec![[0.0f32; 4]; frame.width];
        for (row, (left, weights)) in rows.chunks_mut(width).zip(&down[first..]) {
            held.drain(..((left - top) * frame.width).min(held.len()));
            top = *left;
            let there = held.len();
            held.resize(weights.len() * frame.width, [0.0; 4]);
            frame.read(top + there / frame.width, &mut held[there..]);
            column.fill([0.0; 4]);
            for (source, w) in held.chunks_exact(frame.width).zip(weights) {
                for (sum, p) in column.iter_mut().zip(source) {
                    (0..4).for_each(|c| sum[c] += p[c] * w);
                }
            }
            for (out, (left, weights)) in row.iter_mut().zip(&along) {
                let mut sum = [0.0f32; 4];
                for (p, w) in column[*left..].iter().zip(weights) {
                    (0..4).for_each(|c| sum[c] += p[c] * w);
                }
                *out = sum.map(|v| v.clamp(0.0, 1.0));
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgba32FImage, imageops::FilterType};

    /// The reduction is `image`'s own, bit for bit, on sides that divide and sides that do not, at every thread's edge.
    #[test]
    fn a_picture_reduced_by_rows_is_the_one_reduced_whole() {
        let (w, h) = (1613usize, 457usize);
        let pixels: Vec<f32> = (0..w * h * 4).map(|i| ((i * 7919 + i / 13) % 1009) as f32 / 1008.0).collect();
        let whole = DynamicImage::ImageRgba32F(Rgba32FImage::from_raw(w as u32, h as u32, pixels.clone()).unwrap());
        let rows = move |late: usize| {
            let pixels = pixels.clone();
            Frame::new(w, h, move |from, out| {
                for (y, row) in out.chunks_mut(w).enumerate() {
                    let source = pixels[(from + y + late) % h * w * 4..].chunks_exact(4);
                    row.iter_mut().zip(source).for_each(|(o, p)| o.copy_from_slice(p));
                }
            })
        };
        for (nw, nh) in [(600, 170), (806, 228), (1612, 456), (7, 2)] {
            let theirs: Vec<[f32; 4]> = whole.resize_exact(nw, nh, FilterType::CatmullRom).into_rgba32f().pixels().map(|p| p.0).collect();
            assert!(shrunk(&rows(0), nw as usize, nh as usize) == theirs, "{nw} x {nh}");
            // Twin: its rows read one late are another picture.
            assert!(shrunk(&rows(1), nw as usize, nh as usize) != theirs, "{nw} x {nh}");
        }
    }
}
