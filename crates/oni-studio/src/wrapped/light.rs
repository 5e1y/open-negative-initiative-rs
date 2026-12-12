//! A scene's light, read off its first photo: the photo brought down to a few dozen pixels and blurred, which its frame
//! and the window around the strip glow in, and an ink in the photo's own hue that its figure and tags are set in.

use oni_library::wrapped::palette::{self, Lab, NEUTRAL};

/// The backdrop's long side, in pixels: drawn a thousand wide it holds no detail, only light.
const SIDE: usize = 40;
/// The blur's reach and its passes: three passes of a box are near a Gaussian.
const REACH: usize = 3;
const PASSES: usize = 3;
/// An ink's lightness on black, and the chroma it is asked: a pastel reads as a tint, this as a colour.
const VIVID_LIGHT: f32 = 0.82;
const VIVID_CHROMA: f32 = 0.2;

/// `rgba`, `width` by `height`, as its backdrop: the means of its blocks, blurred, with its size.
pub fn backdrop(rgba: &[u8], width: usize, height: usize) -> Option<(Vec<u8>, usize, usize)> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let scale = (width.max(height) as f32 / SIDE as f32).max(1.0);
    let (w, h) = (((width as f32 / scale).round() as usize).max(1), ((height as f32 / scale).round() as usize).max(1));
    let mut small = vec![[0.0f32; 3]; w * h];
    for (y, row) in small.chunks_mut(w).enumerate() {
        let (top, bottom) = (y * height / h, ((y + 1) * height / h).max(y * height / h + 1));
        for (x, pixel) in row.iter_mut().enumerate() {
            let (left, right) = (x * width / w, ((x + 1) * width / w).max(x * width / w + 1));
            let mut sum = [0.0f32; 3];
            for sy in top..bottom {
                for at in (sy * width + left..sy * width + right).map(|i| i * 4) {
                    sum.iter_mut().zip(&rgba[at..at + 3]).for_each(|(s, v)| *s += f32::from(*v));
                }
            }
            let count = ((bottom - top) * (right - left)) as f32;
            *pixel = sum.map(|s| s / count);
        }
    }
    for _ in 0..PASSES {
        small = boxed(&small, w, h, true);
        small = boxed(&small, w, h, false);
    }
    Some((small.iter().flat_map(|p| [p[0].round() as u8, p[1].round() as u8, p[2].round() as u8, 255]).collect(), w, h))
}

/// One pass of a box blur along the rows or the columns, the edge pixels standing for what lies past them.
fn boxed(pixels: &[[f32; 3]], w: usize, h: usize, along_rows: bool) -> Vec<[f32; 3]> {
    let (span, lines) = if along_rows { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| if along_rows { line * w + i } else { i * w + line };
    let mut out = pixels.to_vec();
    for line in 0..lines {
        for i in 0..span {
            let mut sum = [0.0f32; 3];
            for k in 0..=2 * REACH {
                let j = (i + k).saturating_sub(REACH).min(span - 1);
                sum.iter_mut().zip(pixels[at(line, j)]).for_each(|(s, v)| *s += v);
            }
            out[at(line, i)] = sum.map(|s| s / (2 * REACH + 1) as f32);
        }
    }
    out
}

/// The photo's own hue as an ink that stands out on black; none for a photo with no colour of its own.
pub fn ink(rgba: &[u8], width: usize, height: usize) -> Option<[u8; 3]> {
    palette::dominant(rgba, width, height).and_then(vivid)
}

/// A tone lit and saturated as far as sRGB holds, its hue kept; none for a tone too grey to have one.
fn vivid(tone: Lab) -> Option<[u8; 3]> {
    let c = tone[1].hypot(tone[2]);
    if c < NEUTRAL * 2.0 {
        return None;
    }
    let inside = |lab: Lab| {
        let l = (lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2]).powi(3);
        let m = (lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2]).powi(3);
        let s = (lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2]).powi(3);
        let linear = [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s];
        linear.iter().all(|v| (-0.001..=1.001).contains(v))
    };
    // The most chroma this hue takes at this lightness, stepping down from a chroma no screen holds.
    let at = |k: f32| [VIVID_LIGHT, tone[1] / c * k, tone[2] / c * k];
    let most = (0..40).map(|i| VIVID_CHROMA * (1.0 - i as f32 / 40.0)).find(|k| inside(at(*k)))?;
    Some(palette::rgb(at(most)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backdrop_keeps_a_photos_light_and_none_of_its_detail() {
        // Half red, half blue, a white line a pixel tall across it.
        let (w, h) = (400, 200);
        let rgba: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| if y == 100 { [255; 4] } else if x < w / 2 { [200, 20, 20, 255] } else { [20, 20, 200, 255] })).collect();
        let (small, sw, sh) = backdrop(&rgba, w, h).unwrap();
        assert_eq!((sw, sh), (40, 20));
        let at = |x: usize, y: usize| &small[(y * sw + x) * 4..(y * sw + x) * 4 + 3];
        assert!(at(2, 3)[0] > 150 && at(2, 3)[2] < 60 && at(37, 3)[2] > 150 && at(37, 3)[0] < 60, "{:?} {:?}", at(2, 3), at(37, 3));
        assert!(at(20, 3)[0] > 60 && at(20, 3)[0] < 160, "the edge between them is gone: {:?}", at(20, 3));
        assert!(small.chunks(4).all(|p| p[1] < 120), "the line's white is spread away");
        // Twins: the photo holds the line, a photo with no pixel has no backdrop, a small one keeps its size.
        assert_eq!(&rgba[(100 * w + 5) * 4..(100 * w + 5) * 4 + 3], &[255, 255, 255]);
        assert_eq!(backdrop(&[], 0, 0), None);
        assert_eq!(backdrop(&[9; 4 * 6], 3, 2).map(|b| (b.1, b.2)), Some((3, 2)));
    }

    #[test]
    fn an_ink_keeps_a_photos_hue_lit_on_black_and_a_grey_photo_has_none() {
        let dull: Vec<u8> = (0..64 * 64).flat_map(|_| [110, 60, 40, 255]).collect();
        let [r, g, b] = ink(&dull, 64, 64).expect("a brown photo has a hue");
        assert!(r > g && g > b && r > 180, "lit and warm: {:?}", [r, g, b]);
        // Twin: a grey photo gives no ink.
        let grey: Vec<u8> = (0..64 * 64).flat_map(|_| [120, 120, 120, 255]).collect();
        assert_eq!(ink(&grey, 64, 64), None);
    }
}
