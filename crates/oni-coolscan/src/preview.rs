//! The strip before its scans: the pass the frames were found on, where each one lies on it, and a
//! frame moved along the film by that pass's columns.

use crate::{Choice, Place, Preview};
use nkscan::protocol::data::Rect;

/// The pass as the scanner read it, not inverted, through a 2.2 curve a screen shows; `planes` are
/// red, green and blue, `full` their largest sample.
pub fn picture(planes: [&[u16]; 3], width: usize, height: usize, stride: usize, full: u16) -> Preview {
    let full = f32::from(full.max(1));
    let code = |v: u16| ((f32::from(v) / full).min(1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| planes.map(|p| code(p[y * stride + x])))).collect();
    Preview { width, height, pixels }
}

/// The first column at `address` or past it: `columns` never decreases.
fn column(columns: &[u32], address: u32) -> usize {
    columns.partition_point(|&a| a < address).min(columns.len().saturating_sub(1))
}

/// The first row at `address` or before it: `rows` decrease, the sensor reading its far end first.
fn row(rows: &[u32], address: u32) -> usize {
    rows.partition_point(|&a| a > address).min(rows.len().saturating_sub(1))
}

pub fn place(frame: &Rect, columns: &[u32], rows: &[u32]) -> Place {
    Place {
        first: column(columns, frame.top),
        last: column(columns, frame.bottom),
        across: (row(rows, frame.right), row(rows, frame.left)),
    }
}

/// The columns to show of a pass `stride` long: the `read` ones, and on to the last of `places`, so a frame the pass
/// stopped short of still lies on it, where it is. None when nothing was read.
pub fn width(read: usize, places: &[Place], stride: usize) -> Option<usize> {
    let placed = places.iter().map(|p| p.last + 1).max().unwrap_or(0);
    (read > 0).then(|| read.max(placed).min(stride))
}

/// The frames chosen, each moved by its columns and kept whole within `reach`; one left where it was
/// found keeps its address to the unit, which a column would round.
pub fn chosen(frames: &[Rect], choices: &[Choice], columns: &[u32], reach: (u32, u32)) -> Vec<Rect> {
    let moved = |frame: &Rect, by: i32| {
        if by == 0 || columns.is_empty() {
            return *frame;
        }
        let from = column(columns, frame.top);
        let to = (from as i64 + i64::from(by)).clamp(0, columns.len() as i64 - 1) as usize;
        let length = frame.bottom - frame.top;
        let top = i64::from(frame.top) + i64::from(columns[to]) - i64::from(columns[from]);
        let last = i64::from(reach.1.saturating_sub(length).max(reach.0));
        let top = top.clamp(i64::from(reach.0), last) as u32;
        Rect { top, bottom: top + length, ..*frame }
    };
    choices.iter().filter_map(|c| frames.get(c.frame).map(|f| moved(f, c.moved))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REACH: (u32, u32) = (0, 20000);

    fn frames() -> Vec<Rect> {
        [1003, 7001].map(|top| Rect { top, left: 0, bottom: top + 5959, right: 3946 }).to_vec()
    }

    /// Uneven, as the film fed past the sensor is.
    fn columns() -> Vec<u32> {
        (0..400).map(|c| c * 48 + c / 7).collect()
    }

    #[test]
    fn a_frame_moves_by_the_films_own_addresses_and_one_left_alone_never_does() {
        let (found, columns) = (frames(), columns());
        let kept = chosen(&found, &[Choice { frame: 0, moved: 0 }, Choice { frame: 1, moved: 0 }], &columns, REACH);
        assert_eq!(kept, found);

        let by = 20;
        let moved = chosen(&found, &[Choice { frame: 1, moved: by }], &columns, REACH);
        let from = column(&columns, found[1].top);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].top - found[1].top, columns[from + by as usize] - columns[from]);
        assert_eq!(moved[0].bottom - moved[0].top, 5959);
        // Twin: an even pitch lands elsewhere.
        assert_ne!(moved[0].top - found[1].top, by as u32 * 48);
    }

    #[test]
    fn a_frame_moved_past_the_film_stays_whole_within_reach() {
        let (found, columns) = (frames(), columns());
        for by in [-1000, 1000] {
            let moved = chosen(&found, &[Choice { frame: 0, moved: by }, Choice { frame: 1, moved: by }], &columns, REACH);
            assert!(moved.iter().all(|f| f.bottom <= REACH.1 && f.bottom - f.top == 5959), "{moved:?}");
        }
        // Twin: with no bound to the film, the same move runs past it.
        let unbounded = chosen(&found, &[Choice { frame: 1, moved: 1000 }], &columns, (0, u32::MAX));
        assert!(unbounded[0].bottom > REACH.1, "{unbounded:?}");
    }

    #[test]
    fn two_strips_frames_lie_apart_across_the_film_and_one_strips_over_all_of_it() {
        let (columns, pitch) = (columns(), 48);
        let rows = |n: u32| (0..n).rev().map(|r| r * pitch).collect::<Vec<u32>>();
        let at = |left: u32, width: u32| Rect { top: 1003, left, bottom: 6962, right: left + width };
        // One strip as wide as the opening takes every row of its preview.
        let lone = rows(60);
        assert_eq!(place(&at(0, 2870), &columns, &lone).across, (0, 59));
        // Two side by side share their columns and no row, the one further across coming first.
        let both = rows(200);
        let frames = [at(600, 3600), at(5400, 3600)];
        let [near, far] = frames.map(|f| place(&f, &columns, &both));
        assert_eq!((near.first, near.last), (far.first, far.last));
        assert!(far.across.0 < far.across.1 && far.across.1 < near.across.0 && near.across.0 < near.across.1, "{far:?} {near:?}");
        // Twin: rows counted as if their addresses grew lay the two the other way up.
        let [near, far] = frames.map(|f| both.iter().rev().position(|&a| a >= f.left));
        assert!(near < far);
    }

    #[test]
    fn a_frame_past_where_the_pass_stopped_still_lies_on_the_preview() {
        let columns = columns();
        let places: Vec<Place> = frames().iter().map(|f| place(f, &columns, &[96, 48, 0])).collect();
        let last = places[1].last;
        let shown = width(places[1].first + 5, &places, columns.len()).unwrap();
        assert!(places.iter().all(|p| p.last < shown) && shown <= columns.len(), "{shown}");
        // Twin: the columns read alone stop before that frame's end.
        assert!(places[1].first + 5 <= last);
        // A pass read further is shown to its end, never past its own length, and one that read nothing is none.
        assert_eq!(width(390, &places, 400), Some(390));
        assert_eq!(width(10, &places, last), Some(last));
        assert_eq!(width(0, &places, 400), None);
    }

    #[test]
    fn the_picture_reads_the_rows_by_their_stride() {
        let plane: Vec<u16> = vec![0, 65535, 9, 65535, 0, 9];
        let shown = picture([&plane, &plane, &plane], 2, 2, 3, u16::MAX);
        assert_eq!(shown.pixels, [[0; 3], [255; 3], [255; 3], [0; 3]]);
        // Twin: the padding read as film.
        assert_ne!(picture([&plane, &plane, &plane], 2, 2, 2, u16::MAX).pixels, shown.pixels);
    }
}
