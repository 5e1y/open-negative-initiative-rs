//! The room an exposure leaves the bare film, whose level the inversion starts from: a coarse pass
//! smooths the grain and the noise a scan's own pixels keep, so full scale there clips half of them.

use nkscan::protocol::data::Rect;
use nkscan::protocol::decode::Image;
use std::ops::Range;

/// A scan's pixels along one of a coarse pass's.
pub const COARSE: u16 = 10;

/// How far a scan's pixels read over the coarse level, at most: 1.10 to 1.194 for all but one in ten
/// thousand, on the six frames of a strip at 2900 dpi.
const GRAIN: f64 = 1.2;

/// Where the coarse level may stand, of full scale.
const LEVEL: f64 = 1.0 / GRAIN;

/// The pixels a pinhole or a scratch may hold, which set no exposure.
const SPECKS: f64 = 0.001;

/// Whether two frames lie on one strip, strips lying side by side.
pub fn beside(a: &Rect, b: &Rect) -> bool {
    a.left < b.right && b.left < a.right
}

/// Where `area` holds film for certain, along the feed. Nothing on a negative is brighter than its bare film, but
/// the light past its end is: the outermost `frames` are read on their inner halves alone.
fn certain(area: Rect, frames: &[Rect]) -> (u32, u32) {
    let strip = || frames.iter().filter(|f| beside(f, &area));
    let middle = |f: &Rect| f.top + (f.bottom - f.top) / 2;
    let (first, last) = match (strip().min_by_key(|f| f.top), strip().max_by_key(|f| f.top)) {
        // One frame with none beside it is read as it was found, its widened ends left out.
        (Some(only), Some(same)) if only.top == same.top => (only.top, only.bottom),
        (Some(first), Some(last)) => (middle(first), middle(last)),
        _ => (area.top, area.bottom),
    };
    (first.clamp(area.top, area.bottom), last.clamp(area.top, area.bottom))
}

/// The columns of a pass over `area`, `cols` long, that hold film for certain.
pub fn on_film(area: Rect, frames: &[Rect], cols: usize) -> Range<usize> {
    let (first, last) = certain(area, frames);
    let length = f64::from((area.bottom - area.top).max(1));
    let at = |y: u32| f64::from(y - area.top) / length * cols as f64;
    at(first).ceil() as usize..at(last).floor() as usize
}

/// What of `area` holds film for certain, as whole `block`s within it, the gap at its end kept: a window rounded up
/// would leave the frame registered, and the stage would home.
pub fn film(area: Rect, frames: &[Rect], block: u32) -> Rect {
    let (first, last) = certain(area, frames);
    let length = last.saturating_sub(first) / block * block;
    if length == 0 || (first, last) == (area.top, area.bottom) {
        return area;
    }
    let top = if last == area.bottom { last - length } else { first };
    Rect { top, bottom: top + length, ..area }
}

/// The columns of `wanted` a pass that gave `cols` read; none when it stopped short of them all.
pub fn read(wanted: Range<usize>, cols: usize) -> Option<Range<usize>> {
    let read = wanted.start..wanted.end.min(cols);
    (!read.is_empty()).then_some(read)
}

/// The brightest channel of what `image` holds in `columns`, of full scale, its specks left out.
pub fn level(image: &Image, columns: Range<usize>) -> f64 {
    let full = if (1..16).contains(&image.bits) { (1 << image.bits) - 1 } else { usize::from(u16::MAX) };
    let brightest = |plane: &&[u16]| {
        let mut counts = vec![0usize; full + 1];
        for row in plane.chunks(image.stride.max(1)).take(image.rows) {
            for &v in row.iter().take(image.cols.min(columns.end)).skip(columns.start) {
                counts[usize::from(v).min(full)] += 1;
            }
        }
        let specks = (counts.iter().sum::<usize>() as f64 * SPECKS) as usize;
        let mut above = 0;
        let at = counts.iter().rposition(|&n| {
            above += n;
            above > specks
        });
        at.unwrap_or(0) as f64 / full as f64
    };
    image.colors.iter().map(brightest).fold(0.0, f64::max)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Read again at this share of the exposure: a clipped level does not say how far over it is.
    Again(f64),
    Done(f64),
}

/// What a pass taken at `share` of the exposure, read at `level`, says to do: the exposure is never raised.
pub fn step(share: f64, level: f64) -> Step {
    if level >= 1.0 { Step::Again(share / 2.0) } else { Step::Done((share * LEVEL / level).min(1.0)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image<'a>(planes: &[&'a [u16]], rows: usize, cols: usize, stride: usize) -> Image<'a> {
        Image { colors: planes.to_vec(), ir: &[], rows, cols, stride, bits: 12 }
    }

    #[test]
    fn the_level_reads_the_gap_a_frames_ends_hold_and_no_speck() {
        let (rows, cols, stride) = (280, 432, 440);
        let plane = |lit: &dyn Fn(usize, usize) -> bool| -> Vec<u16> {
            (0..rows * stride).map(|i| if i % stride >= cols || lit(i / stride, i % stride) { 4095 } else { 819 }).collect()
        };
        // Bare film over the first 1.7 mm, ahead of column 19, where the driver's crop starts.
        let gap = plane(&|_, x| x < 17);
        let dark = plane(&|_, _| false);
        assert_eq!(level(&image(&[&dark, &gap, &dark], rows, cols, stride), 0..cols), 1.0);
        // Twins: that crop sees none of it, and the padding past the pass's end is no film.
        let cropped: Vec<u16> = gap.chunks(stride).flat_map(|row| row[19..413].to_vec()).collect();
        assert!((level(&image(&[&cropped], rows, 394, 394), 0..394) - 0.2).abs() < 1e-9);
        assert!((level(&image(&[&dark], rows, cols, stride), 0..cols) - 0.2).abs() < 1e-9);
        // A pinhole sets nothing; twin: a gap half a millimetre wide does.
        assert!(level(&image(&[&plane(&|y, x| y < 10 && x < 10)], rows, cols, stride), 0..cols) < 0.21);
        assert_eq!(level(&image(&[&plane(&|_, x| x < 5)], rows, cols, stride), 0..cols), 1.0);
    }

    #[test]
    fn the_light_past_the_films_end_sets_no_exposure_and_the_gaps_still_do() {
        let frame = |top: u32| Rect { top, left: 0, bottom: top + 4200, right: 2870 };
        let frames = [frame(1000), frame(5500), frame(10000)];
        let widened = |f: Rect| Rect { top: f.top - 60, bottom: f.bottom + 60, ..f };
        // The outermost frames on their inner halves, with the gap each holds; a frame between them whole.
        assert_eq!(on_film(widened(frames[0]), &frames, 432), 216..432);
        assert_eq!(on_film(widened(frames[1]), &frames, 432), 0..432);
        assert_eq!(on_film(widened(frames[2]), &frames, 432), 0..216);
        // A frame alone as it was found, and one on another strip says nothing of this one's ends.
        let other = Rect { left: 3000, right: 5870, ..frame(20000) };
        assert_eq!(on_film(widened(frames[2]), &[frames[2], other], 432), 6..426);

        // The film ends well inside the first frame's edge: twice as bright as its bare film, which the gap holds.
        let (rows, cols) = (280, 432);
        let plane: Vec<u16> = (0..rows * cols).map(|i| if i % cols < 12 { 4095 } else if i % cols >= 420 { 1900 } else { 819 }).collect();
        let picture = image(&[&plane], rows, cols, cols);
        assert!((level(&picture, on_film(widened(frames[0]), &frames, cols)) - 1900.0 / 4095.0).abs() < 1e-9);
        // Twins: the whole pass, or all but the frame's widened end, reads that light for the film.
        assert_eq!(level(&picture, 0..cols), 1.0);
        assert_eq!(level(&picture, 6..cols), 1.0);
    }

    #[test]
    fn the_film_window_stays_within_its_area_in_whole_blocks_and_off_the_light_past_the_ends() {
        let frame = |top: u32| Rect { top, left: 0, bottom: top + 4200, right: 2870 };
        let frames = [frame(1000), frame(5500), frame(10000)];
        let widened = |f: Rect| Rect { top: f.top - 60, bottom: f.bottom + 60, ..f };
        for (f, (first, last)) in [(frames[0], (3100, 5260)), (frames[2], (9940, 12100))] {
            let (area, read) = (widened(f), film(widened(f), &frames, 37));
            assert!(read.top >= first && read.bottom <= last && last - read.bottom + read.top - first < 37, "{read:?}");
            assert!(read.top >= area.top && read.bottom <= area.bottom && (read.bottom - read.top) % 37 == 0, "{read:?}");
            // Twin: that stretch taken line by line ends between two blocks.
            assert_ne!((last - first) % 37, 0);
        }
        // A frame between two others is read whole, and so is one shorter than a block.
        assert_eq!(film(widened(frames[1]), &frames, 37), widened(frames[1]));
        assert_eq!(film(widened(frames[0]), &frames, 10_000), widened(frames[0]));
    }

    #[test]
    fn a_pass_that_stopped_short_of_the_film_reads_nothing_and_one_partway_reads_what_it_gave() {
        assert_eq!(read(216..432, 432), Some(216..432));
        assert_eq!(read(216..432, 300), Some(216..300));
        assert_eq!((read(216..432, 216), read(216..432, 0)), (None, None));
        // Twin: the level of no column, taken for the film's, keeps an exposure that may clip it.
        let plane = vec![4095u16; 432];
        let nothing = level(&image(&[&plane], 1, 100, 432), 216..432);
        assert_eq!((nothing, step(1.0, nothing)), (0.0, Step::Done(1.0)));
        assert_eq!(step(1.0, level(&image(&[&plane], 1, 432, 432), 216..432)), Step::Again(0.5));
    }

    #[test]
    fn the_exposure_comes_down_to_its_room_however_far_it_clipped_and_never_goes_up() {
        for bare in [0.2, 0.5, 0.83, 0.92, 0.999, 1.0, 1.7, 6.0, 40.0] {
            let mut share = 1.0;
            let done = loop {
                match step(share, (bare * share).min(1.0)) {
                    Step::Again(next) => share = next,
                    Step::Done(done) => break done,
                }
            };
            assert!((done - (LEVEL / bare).min(1.0)).abs() < 1e-9, "{bare}: {done}");
        }
        // Twin: a clipped level is never taken as it reads, which would leave film six times over still clipped.
        assert_eq!(step(1.0, 1.0), Step::Again(0.5));
    }

    #[test]
    fn the_room_keeps_the_grain_of_the_bare_film_under_full_scale() {
        // Bare film whose pixels stray 7 % either way, as uniform draws summed, on averages of 10 x 10.
        let mut seed = 1u32;
        let mut draw = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed >> 8) / f64::from(1u32 << 24)
        };
        let pixels: Vec<f64> = (0..200_000).map(|_| 1.0 + 0.07 * ((0..12).map(|_| draw()).sum::<f64>() - 6.0)).collect();
        let mut means: Vec<f64> = pixels.chunks(100).map(|block| block.iter().sum::<f64>() / 100.0).collect();
        means.sort_by(f64::total_cmp);
        let coarse = means[means.len() - 1 - (means.len() as f64 * SPECKS) as usize];
        let clipped = |at: f64| pixels.iter().filter(|&&p| p * at / coarse >= 1.0).count() as f64 / pixels.len() as f64;
        assert!(clipped(LEVEL) < 0.003, "{}", clipped(LEVEL));
        // Twin: the coarse level on full scale, as the driver lays it, clips a third of the pixels.
        assert!(clipped(1.0) > 0.3, "{}", clipped(1.0));
    }
}
