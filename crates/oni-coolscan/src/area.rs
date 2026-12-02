//! The frames found, widened to all the film around them the scanner reaches, so no crop is laid
//! before ONI's own. Two frames never share film: the scanner places the film by them.

use nkscan::protocol::caps::Capabilities;
use nkscan::protocol::data::Rect;

/// How far the scanner goes. Past `length` the stage is driven behind its home stop, where it
/// grinds until the scanner is switched off.
#[derive(Debug, Clone, Copy)]
pub struct Reach {
    pub x: (u32, u32),
    pub width: u32,
    pub y: (u32, u32),
    pub length: u32,
    /// A pass reads whole blocks of lines: a length between two would run past its frame.
    pub block: u32,
}

impl Reach {
    pub fn of(caps: &Capabilities) -> Reach {
        let (a, x, y) = (&caps.address, &caps.address.x_axis, &caps.address.y_axis);
        Reach {
            // The X origins go as far as the sensor does, whatever the address range says.
            x: (x.address_range.start, x.address_range.start + u32::from(a.ccd_pixels)),
            width: x.boundary,
            y: (y.address_range.start, y.address_range.last),
            length: y.boundary,
            block: (u32::from(a.line_gap) * u32::from(a.lines)).max(1),
        }
    }
}

/// `own` grown as evenly as it can be, to halfway to each of `others` and within `reach`, up to
/// `most` in all and by whole `step`s.
fn grown(own: (u32, u32), others: impl Iterator<Item = (u32, u32)>, reach: (u32, u32), most: u32, step: u32) -> (u32, u32) {
    let (mut first, mut last) = (reach.0.min(own.0), reach.1.max(own.1));
    for (from, to) in others {
        if to <= own.0 {
            first = first.max(to + (own.0 - to).div_ceil(2));
        } else if from >= own.1 {
            last = last.min(own.1 + (from - own.1) / 2);
        }
    }
    let (before, after) = (own.0 - first, last - own.1);
    let room = most.saturating_sub(own.1 - own.0);
    let added = (before + after).min(room) / step * step;
    let taken = before.min(added / 2).max(added.saturating_sub(after));
    (own.0 - taken, own.1 + added - taken)
}

/// Each frame widened, never over one `left_out` of the scan; frames that share film already are left as they were
/// found. Only the scanned ones tell that: one left out may be no frame at all.
pub fn whole(frames: &[Rect], left_out: &[Rect], reach: &Reach) -> Vec<Rect> {
    let across = |r: &Rect| (r.left, r.right);
    let along = |r: &Rect| (r.top, r.bottom);
    let meet = |a: (u32, u32), b: (u32, u32)| a.0 < b.1 && b.0 < a.1;
    let shared = frames.iter().enumerate().any(|(i, a)| frames[i + 1..].iter().any(|b| meet(across(a), across(b)) && meet(along(a), along(b))));
    if shared {
        return frames.to_vec();
    }
    let widened = frames.iter().enumerate().map(|(i, r)| {
        let others = || frames.iter().enumerate().filter(move |&(j, _)| j != i).map(|(_, o)| o).chain(left_out);
        // Every frame beside this one bounds its width, level with it or not: a strip stays its own.
        let (left, right) = grown(across(r), others().map(across), reach.x, reach.width, 1);
        let strip = others().filter(|o| meet(across(o), across(r))).map(along);
        let (top, bottom) = grown(along(r), strip, reach.y, reach.length, reach.block);
        Rect { top, left, bottom, right }
    });
    widened.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REACH: Reach = Reach { x: (0, 10000), width: 8964, y: (0, 30000), length: 13176, block: 36 };

    fn rect(left: u32, top: u32, width: u32, length: u32) -> Rect {
        Rect { top, left, bottom: top + length, right: left + width }
    }

    fn overlapping(frames: &[Rect]) -> bool {
        let meet = |a: &Rect, b: &Rect| a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
        frames.iter().enumerate().any(|(i, a)| frames[i + 1..].iter().any(|b| meet(a, b)))
    }

    /// Two strips side by side, the second one shifted along and a frame longer.
    fn strips() -> Vec<Rect> {
        let mut frames: Vec<Rect> = (0..3).map(|n| rect(600, 2000 + n * 6200, 3600, 5760)).collect();
        frames.extend((0..4).map(|n| rect(5400, 3100 + n * 6200, 3600, 5760)));
        frames
    }

    #[test]
    fn widened_frames_hold_theirs_and_never_share_film() {
        let found = strips();
        let wide = whole(&found, &[], &REACH);
        assert!(!overlapping(&wide));
        for (f, w) in found.iter().zip(&wide) {
            assert!(w.left <= f.left && w.top <= f.top && w.right >= f.right && w.bottom >= f.bottom);
            assert!(w.right - w.left > f.right - f.left && w.bottom - w.top > f.bottom - f.top);
        }
        // Twin: each frame widened as if it were alone runs over its neighbours.
        let alone: Vec<Rect> = found.iter().flat_map(|f| whole(&[*f], &[], &REACH)).collect();
        assert!(overlapping(&alone));
    }

    #[test]
    fn a_widened_frame_stays_within_the_scanners_reach_in_whole_blocks() {
        let mut found = strips();
        found.push(rect(600, 24200, 3600, 5760));
        for frames in [found, vec![rect(0, 0, 3600, 5760)], vec![rect(4000, 24228, 3600, 5760)]] {
            for w in whole(&frames, &[], &REACH) {
                assert!(w.left >= REACH.x.0 && w.right <= REACH.x.1 && w.right - w.left <= REACH.width, "{w:?}");
                assert!(w.top >= REACH.y.0 && w.bottom <= REACH.y.1 && w.bottom - w.top <= REACH.length, "{w:?}");
                assert_eq!((w.bottom - w.top) % REACH.block, 0, "{w:?}");
            }
        }
        // Twin: the same room taken line by line ends between two blocks.
        let loose = whole(&strips(), &[], &Reach { block: 1, ..REACH });
        assert!(loose.iter().any(|w| (w.bottom - w.top) % REACH.block != 0));
    }

    #[test]
    fn a_frame_as_large_as_the_scanner_takes_is_left_as_it_is() {
        let full = vec![rect(518, 2236, REACH.width, REACH.length)];
        assert_eq!(whole(&full, &[], &REACH), full);
        // Twin: a frame a block shorter along and a column narrower takes them.
        let smaller = vec![rect(518, 2236, REACH.width - 1, REACH.length - REACH.block)];
        assert_ne!(whole(&smaller, &[], &REACH), smaller);
    }

    #[test]
    fn a_frame_is_never_widened_over_one_left_out() {
        let found: Vec<Rect> = (0..3).map(|n| rect(600, 2000 + n * 6200, 3600, 5760)).collect();
        let (chosen, left_out) = ([found[0], found[2]], [found[1]]);
        let wide = whole(&chosen, &left_out, &REACH);
        assert!(wide.iter().all(|w| !overlapping(&[*w, found[1]])) && wide[0] != found[0], "{wide:?}");
        // Twin: bounded by the chosen frames alone, one runs over it.
        assert!(whole(&chosen, &[], &REACH).iter().any(|w| overlapping(&[*w, found[1]])));
        // One left out over a chosen frame, no frame at all, keeps no other from its film.
        let phantom = rect(600, 4000, 3600, 5760);
        assert!(whole(&chosen, &[phantom], &REACH).iter().zip(&chosen).all(|(w, f)| w != f));
        // Twin: taken for a frame to scan, it leaves every one as found.
        let scanned = [chosen[0], chosen[1], phantom];
        assert_eq!(whole(&scanned, &[], &REACH), scanned);
    }

    #[test]
    fn frames_found_over_one_another_are_left_as_they_are() {
        let found = vec![rect(600, 2000, 3600, 5760), rect(600, 7000, 3600, 5760)];
        assert_eq!(whole(&found, &[], &REACH), found);
        // Twin: the same two, apart, are widened.
        let apart = vec![found[0], rect(600, 8000, 3600, 5760)];
        assert!(whole(&apart, &[], &REACH).iter().zip(&apart).all(|(w, f)| w != f));
    }
}
