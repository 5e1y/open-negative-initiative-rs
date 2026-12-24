//! A picture cut from a scan, read out of its scan's own decode: the part it takes, as decoded and as turned upright.

use crate::{HALF, linear, size};
use oni_settings::cut::{Cut, Frame};

/// The least long side a cut picture opens at from a half-size decode: under it the scan is demosaiced whole.
const ENOUGH: usize = 1600;

/// The size of `cut` in a scan `whole`.
pub(crate) fn size(cut: &Cut, whole: (usize, usize)) -> (usize, usize) {
    let (_, _, w, h) = cut.frame.pixels(whole);
    (w, h)
}

/// The side a scan `whole` is read at for `cut` to be `side` long.
pub(crate) fn side(cut: &Cut, whole: (usize, usize), side: f64) -> f64 {
    let (w, h) = size(cut, whole);
    side * whole.0.max(whole.1) as f64 / w.max(h) as f64
}

/// The side a RAW scan is decoded at for a decode of `cut` asked at `asked`: 0 whole, `HALF` where half its pixels do.
pub(crate) fn sided(cut: &Cut, asked: usize) -> usize {
    if asked == 0 {
        return 0;
    }
    let Some(whole) = size::full_size(&cut.scan) else { return asked };
    if asked == HALF {
        let (w, h) = size(cut, whole);
        return if w.max(h) / 2 >= ENOUGH { HALF } else { 0 };
    }
    side(cut, whole, asked as f64).ceil() as usize
}

/// The part `frame` takes, in the rows of a decode as LibRaw holds them: `(x0, y0, width, height)` of its window `at`, which
/// `flip` turns upright.
pub fn under(frame: &Frame, (x0, y0, w, h): (usize, usize, usize, usize), flip: i32) -> (usize, usize, usize, usize) {
    let (x, y, wide, high) = frame.pixels(linear::upright(flip, (w, h)));
    // `linear::converted`'s own turns, taken back: rows and columns swapped first, then each mirrored.
    let ((mut row, rows), (mut col, cols)) = if flip & 4 != 0 { ((x, wide), (y, high)) } else { ((y, high), (x, wide)) };
    if flip & 2 != 0 {
        row = h - row - rows;
    }
    if flip & 1 != 0 {
        col = w - col - cols;
    }
    (x0 + col, y0 + row, cols, rows)
}

/// The rows of `window` out of `pixels`, `stride` a row.
pub(crate) fn part<T: Copy>(pixels: &[T], stride: usize, (x, y, w, h): (usize, usize, usize, usize)) -> Vec<T> {
    pixels.chunks_exact(stride.max(1)).skip(y).take(h).flat_map(|row| &row[x..x + w]).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORNER: Frame = Frame { left: 0.25, top: 0.0, right: 0.5, bottom: 0.5 };

    #[test]
    fn a_part_of_the_decode_is_the_same_part_of_the_upright_picture() {
        let one = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let raw: Vec<u16> = (0..12 * 10).flat_map(|i| [i * 100, 0, 0]).collect();
        let window = (2, 1, 8, 6);
        for flip in 0..8 {
            let whole = linear::converted(&raw, 12, window, flip, &one, None, None);
            let (w, h) = linear::upright(flip, (window.2, window.3));
            let cut = part(&whole, w, CORNER.pixels((w, h)));
            assert_eq!(linear::converted(&raw, 12, under(&CORNER, window, flip), flip, &one, None, None), cut, "flip {flip}");
            // Twin: the part read as if the picture were not turned is another one.
            assert!(flip == 0 || linear::converted(&raw, 12, under(&CORNER, window, 0), flip, &one, None, None) != cut, "flip {flip}");
        }
    }

    #[test]
    fn a_cut_picture_reads_as_the_part_of_its_scan() {
        let dir = std::env::temp_dir().join(format!("oni-decode-cut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let scan = dir.join("strip.png");
        image::RgbImage::from_fn(60, 20, |x, y| image::Rgb([x as u8 * 4, y as u8 * 9, 7])).save(&scan).unwrap();
        let third = Frame { left: 1.0 / 3.0, top: 0.1, right: 2.0 / 3.0, bottom: 0.9 };
        let cut = oni_settings::cut::lay(&scan, &dir, &[third]).unwrap().remove(0);
        let (whole, read) = (crate::plain::read(&scan, None).unwrap(), crate::plain::read(&cut, None).unwrap());
        assert_eq!((read.width, read.height, read.full), (20, 16, (20, 16)));
        assert_eq!(read.pixels, part(&whole.pixels, 60, (20, 2, 20, 16)));
        assert_ne!(read.pixels, part(&whole.pixels, 60, (21, 2, 20, 16)), "twin: a column off is seen");
        assert_eq!(crate::full_size(&cut), Some((20, 16)), "its size, asked without a pixel");
        assert_eq!(crate::route(&cut), crate::route(&scan));
        let small = crate::plain::read(&cut, Some(10.0)).unwrap();
        assert_eq!((small.width, small.height, small.full), (10, 8, (20, 16)), "the side asked is the picture's, never the strip's");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
