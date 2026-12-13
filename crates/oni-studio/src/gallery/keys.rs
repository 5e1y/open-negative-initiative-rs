//! The grid's picks: a press with the command key (⌘ on a Mac, Ctrl elsewhere) or ⇧; the arrows walking its cells and rows band by band, ⇧ selecting the run from
//! the anchor to the tile reached, each step scrolled into view; Return opens the tile the keys stand on; ⌘A completes
//! the bands the selection touches, or every photo a filter shows.

use crate::studio::Studio;
use gpui::Context;
use std::collections::BTreeSet;

/// ← and → walk the order shown, ↑ and ↓ its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Cells(i32),
    Rows(i32),
}

/// The cell a step from `index` reaches over bands of `blocks` cells on `columns`: a row's step stays in its column,
/// crosses into the band beside at its edge and lands on a short row's last cell; none past the first or the last.
pub fn destination(index: usize, step: Step, blocks: &[usize], columns: usize) -> usize {
    let blocks: Vec<usize> = blocks.iter().copied().filter(|b| *b > 0).collect();
    let total: usize = blocks.iter().sum();
    if total == 0 {
        return 0;
    }
    let here = index.min(total - 1) as i64;
    let width = columns.max(1) as i64;
    let delta = match step {
        Step::Cells(d) => return (here + i64::from(d)).clamp(0, total as i64 - 1) as usize,
        Step::Rows(0) => return here as usize,
        Step::Rows(d) => i64::from(d),
    };
    let (mut block, mut start) = (0, 0i64);
    while block < blocks.len() - 1 && here >= start + blocks[block] as i64 {
        start += blocks[block] as i64;
        block += 1;
    }
    let column = (here - start) % width;
    let rows = |b: usize| (blocks[b] as i64 + width - 1) / width;
    let mut row = (here - start) / width + delta;
    if row < 0 {
        if block == 0 {
            return here as usize;
        }
        block -= 1;
        start -= blocks[block] as i64;
        row = rows(block) - 1;
    } else if row >= rows(block) {
        if block + 1 >= blocks.len() {
            return here as usize;
        }
        start += blocks[block] as i64;
        block += 1;
        row = 0;
    }
    let first = start + row * width;
    let last = (first + width).min(start + blocks[block] as i64) - 1;
    (first + column).min(last) as usize
}

/// The photos of `order` from `a` to `b`, either first.
pub fn run(order: &[usize], a: usize, b: usize) -> BTreeSet<usize> {
    let (from, to) = (order.iter().position(|&j| j == a), order.iter().position(|&j| j == b));
    from.zip(to).map(|(f, t)| order[f.min(t)..=f.max(t)].iter().copied().collect()).unwrap_or_default()
}

/// A press with ⌘ or ⇧ on photo `i` of `order`, the photos as shown, `anchor` the last plain or ⌘ press: ⌘ takes it in
/// or out and anchors it, down to no selection; ⇧ adds the run from the anchor, kept. None for a plain press, or a ⇧
/// press with no anchor shown, which picks the photo alone. The selection and the anchor.
pub fn picked(selected: &BTreeSet<usize>, anchor: Option<usize>, order: &[usize], i: usize, command: bool, shift: bool) -> Option<(BTreeSet<usize>, usize)> {
    if command {
        let mut next = selected.clone();
        if !next.remove(&i) {
            next.insert(i);
        }
        return Some((next, i));
    }
    let anchor = anchor.filter(|a| order.contains(a) && order.contains(&i))?;
    shift.then(|| (selected.iter().copied().chain(run(order, anchor, i)).collect(), anchor))
}

/// ⌘A's bands: those holding the selection, else the open photo's, else the last; by their cells' ranges.
pub fn completed(bands: &[std::ops::Range<usize>], selected: &BTreeSet<usize>, open: Option<usize>) -> Vec<usize> {
    let touched: Vec<usize> = (0..bands.len()).filter(|&b| bands[b].clone().any(|k| selected.contains(&k))).collect();
    if !touched.is_empty() {
        return touched;
    }
    let held = open.and_then(|o| bands.iter().position(|r| r.contains(&o)));
    held.or(bands.len().checked_sub(1)).into_iter().collect()
}

/// What a pick moves besides the selection and its anchor: the keys' ring onto the photo it stands on, the grid
/// scrolled to reveal that photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves {
    pub ring: bool,
    pub reveal: bool,
}

impl Moves {
    pub const NONE: Moves = Moves { ring: false, reveal: false };
    pub const RING: Moves = Moves { ring: true, reveal: false };
    pub const REVEAL: Moves = Moves { ring: false, reveal: true };
    pub const BOTH: Moves = Moves { ring: true, reveal: true };
}

/// The photo the gallery opens once `set` is picked by a gesture standing on `at`: that photo while picked, or with none
/// picked; else the one the keys stand on, `cursor`, while picked; else the first picked in `order`, the order shown.
pub fn to_open(set: &BTreeSet<usize>, at: usize, cursor: Option<usize>, order: &[usize]) -> usize {
    if set.is_empty() || set.contains(&at) {
        return at;
    }
    let first = || order.iter().copied().find(|i| set.contains(i)).or_else(|| set.first().copied());
    cursor.filter(|c| set.contains(c)).or_else(first).unwrap_or(at)
}

impl Studio {
    /// Photo `i` picked alone, ⇧ running from it.
    pub fn select_alone(&mut self, i: usize, moves: Moves) {
        self.select(BTreeSet::from([i]), Some(i), i, moves);
    }

    /// `set` picked, ⇧ running from `anchor`, none letting it go, by a gesture standing on `at`. In the gallery the photo
    /// to open follows it (`to_open`); the photo the editor or Prepare's window holds moves only as a photo opens.
    pub fn select(&mut self, set: BTreeSet<usize>, anchor: Option<usize>, at: usize, moves: Moves) {
        if moves.ring {
            self.gallery.cursor = Some(at);
        }
        if moves.reveal {
            self.gallery.aim = Some(at);
        }
        if !self.editing && self.prepare.placing.is_none() {
            let order = self.gallery.laid.as_ref().map_or(&[][..], |l| l.order.as_slice());
            self.index = to_open(&set, at, self.gallery.cursor, order);
        }
        // The Kit a press on the ground asked stands until a photo is picked.
        self.gallery.kit_asked &= set.is_empty();
        (self.selected, self.gallery.anchor) = (set, anchor);
    }

    /// Where ⇧ runs from, none once the ground let it go (`Gallery::anchor`).
    pub fn anchor(&self) -> Option<usize> {
        self.gallery.anchor
    }

    /// The tile the keys stand on, ringed: the cursor while the selection holds it, as a gesture picking elsewhere
    /// leaves it behind.
    pub fn cursor(&self) -> Option<usize> {
        self.gallery.cursor.filter(|c| self.selected.contains(c))
    }

    /// An arrow in the grid: the tile beside or a row away, alone selected, or with ⇧ the run from the anchor to it in
    /// place of the selection; scrolled into view. At the grid's edge it reaches none and changes nothing.
    pub fn select_by(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let blocks: Vec<usize> = laid.layout.bands.iter().map(|b| b.count).collect();
        let from = self.cursor().unwrap_or(self.index);
        let step = match key {
            "left" => Step::Cells(-1),
            "right" => Step::Cells(1),
            "up" => Step::Rows(-1),
            _ => Step::Rows(1),
        };
        let here = laid.cell_of(from);
        let to = here.map_or(0, |h| destination(h, step, &blocks, laid.layout.columns));
        let Some(&reached) = laid.order.get(to).filter(|_| here != Some(to)) else { return };
        match self.anchor().filter(|a| shift && here.is_some() && laid.cell_of(*a).is_some()) {
            Some(anchor) => self.select(run(&laid.order, anchor, reached), Some(anchor), reached, Moves::BOTH),
            None => self.select_alone(reached, Moves::BOTH),
        }
        cx.notify();
    }

    /// Return in the grid: the photo to open opened, the tile the keys stand on while picked (`to_open`).
    pub fn open_cursor(&mut self, cx: &mut Context<Self>) {
        self.gallery.cursor = None;
        self.edit(cx);
    }

    /// ⌘A in the grid: the selection completed with every photo of the bands it touches, or under a filter with every
    /// photo shown; an anchor left out moves onto the first photo picked, revealed.
    pub fn select_bands(&mut self, cx: &mut Context<Self>) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let ranges: Vec<_> = match self.gallery.filter.cuts() && !self.gallery.trash_open {
            true => std::iter::once(0..laid.order.len()).collect(),
            false => laid.layout.bands.iter().map(|b| b.start..b.start + b.count).collect(),
        };
        let cells: BTreeSet<usize> = laid.order.iter().enumerate().filter(|(_, i)| self.selected.contains(i)).map(|(k, _)| k).collect();
        let bands = completed(&ranges, &cells, laid.cell_of(self.index));
        let whole = bands.into_iter().flat_map(|b| ranges[b].clone()).filter_map(|k| laid.order.get(k).copied());
        let set: BTreeSet<usize> = self.selected.iter().copied().chain(whole).collect();
        let first = laid.order.iter().copied().find(|i| set.contains(i)).unwrap_or(self.index);
        let anchor = self.anchor().filter(|a| set.contains(a)).unwrap_or(first);
        match set.contains(&self.index) {
            true => self.select(set, Some(anchor), self.index, Moves::NONE),
            false => self.select(set, Some(anchor), first, Moves::REVEAL),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_step_keeps_its_column_inside_its_band_and_crosses_at_its_edge() {
        // Two bands of 5 and 3 on 4 columns: rows 0..4, 4; then 5..8.
        let blocks = [5, 3];
        assert_eq!(destination(1, Step::Rows(1), &blocks, 4), 4, "a short row lands on its last cell");
        assert_eq!(destination(4, Step::Rows(1), &blocks, 4), 5, "the next band's first row, its column 0");
        assert_eq!(destination(6, Step::Rows(-1), &blocks, 4), 4, "back up into the last row of the band above");
        assert_eq!(destination(7, Step::Rows(1), &blocks, 4), 7, "no row past the last");
        assert_eq!(destination(0, Step::Cells(-1), &blocks, 4), 0);
        // Twin: a flat jump of the columns would cross the band unseen.
        assert_ne!(destination(1, Step::Rows(1), &blocks, 4), 1 + 4);
    }

    #[test]
    fn a_command_press_toggles_and_anchors_down_to_none_and_a_shift_press_adds_the_run_shown() {
        let order = [0, 1, 2, 3, 4, 5, 6, 7];
        let (none, at) = picked(&BTreeSet::from([3]), Some(3), &order, 3, true, false).expect("⌘ picks");
        assert!(none.is_empty() && at == 3, "⌘ on the one selected leaves none, anchored there");
        let (two, at) = picked(&BTreeSet::from([0]), Some(0), &order, 5, true, false).expect("⌘ picks");
        assert_eq!((two.clone(), at), (BTreeSet::from([0, 5]), 5));
        let (grown, at) = picked(&two, Some(5), &order, 7, false, true).expect("⇧ picks");
        assert_eq!((grown.clone(), at), (BTreeSet::from([0, 5, 6, 7]), 5), "⇧ keeps the earlier picks and the anchor");
        // Twin: a run replacing the selection would drop the photo picked first.
        assert_ne!(grown, run(&order, 5, 7));
        assert_eq!(picked(&two, Some(5), &order, 7, false, false), None, "a plain press picks the photo alone");
        assert_eq!(picked(&two, Some(9), &order, 7, false, true), None, "a ⇧ press whose anchor is not shown too");
        assert_eq!(picked(&BTreeSet::new(), None, &order, 7, false, true), None, "and one whose anchor the ground let go");
        // Twin: the same press from an anchor still held adds its run.
        assert!(picked(&BTreeSet::new(), Some(2), &order, 7, false, true).is_some());
        // The run follows the order shown, not the photos' places in the folder.
        assert_eq!(run(&[4, 0, 2, 1], 0, 1), BTreeSet::from([0, 1, 2]));
    }

    #[test]
    fn the_photo_to_open_is_the_one_stood_on_while_picked_else_the_ringed_one_else_the_first_shown() {
        let (order, set) = ([4, 2, 0, 1], BTreeSet::from([0, 2]));
        assert_eq!(to_open(&set, 0, None, &order), 0, "the photo pressed, still picked");
        assert_eq!(to_open(&set, 1, Some(0), &order), 0, "pressed out with ⌘: the one the keys stand on");
        assert_eq!(to_open(&set, 1, Some(1), &order), 2, "else the first picked in the order shown");
        assert_eq!(to_open(&BTreeSet::new(), 3, Some(2), &order), 3, "none picked: the photo stood on");
        // Twins: the photo pressed out kept as the one to open, or the least index taken for the first shown.
        assert_ne!(to_open(&set, 1, Some(1), &order), 1);
        assert_ne!(to_open(&set, 1, None, &order), *set.first().unwrap());
    }

    #[test]
    fn a_shift_arrow_back_shrinks_the_run_to_the_anchor() {
        let order = [0, 1, 2, 3];
        assert_eq!(run(&order, 0, 2), BTreeSet::from([0, 1, 2]));
        assert_eq!(run(&order, 0, 1), BTreeSet::from([0, 1]), "⇧← after ⇧→→ leaves the cell walked past");
        // Twin: the run grown from what was selected keeps the cell left behind.
        let grown: BTreeSet<usize> = run(&order, 0, 2).union(&run(&order, 0, 1)).copied().collect();
        assert_ne!(grown, run(&order, 0, 1));
    }

    #[test]
    fn select_all_completes_the_bands_the_selection_touches_else_the_open_photo_s() {
        let bands = [0..3, 3..5, 5..9];
        assert_eq!(completed(&bands, &BTreeSet::from([4]), Some(0)), vec![1]);
        assert_eq!(completed(&bands, &BTreeSet::new(), Some(6)), vec![2]);
        assert_eq!(completed(&bands, &BTreeSet::new(), None), vec![2]);
        // Twin: the open photo's band does not stand in for a selection's.
        assert_ne!(completed(&bands, &BTreeSet::from([4]), Some(0)), vec![0]);
    }
}
