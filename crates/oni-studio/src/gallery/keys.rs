//! The grid's keys: the arrows walk its cells and rows band by band, ⇧ selecting from the anchor to the tile reached,
//! each step scrolled into view; Return opens the tile the keys stand on; ⌘A completes the bands the selection touches.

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

/// ⌘A's bands: those holding the selection, else the open photo's, else the last; by their cells' ranges.
pub fn completed(bands: &[std::ops::Range<usize>], selected: &BTreeSet<usize>, open: Option<usize>) -> Vec<usize> {
    let touched: Vec<usize> = (0..bands.len()).filter(|&b| bands[b].clone().any(|k| selected.contains(&k))).collect();
    if !touched.is_empty() {
        return touched;
    }
    let held = open.and_then(|o| bands.iter().position(|r| r.contains(&o)));
    held.or(bands.len().checked_sub(1)).into_iter().collect()
}

impl Studio {
    /// An arrow in the grid: the tile beside or a row away, alone selected, or with ⇧ joined to the selection from the
    /// anchor; scrolled into view.
    pub fn select_by(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let blocks: Vec<usize> = laid.layout.bands.iter().map(|b| b.count).collect();
        let from = self.gallery.cursor.unwrap_or(self.index);
        let step = match key {
            "left" => Step::Cells(-1),
            "right" => Step::Cells(1),
            "up" => Step::Rows(-1),
            _ => Step::Rows(1),
        };
        let here = laid.cell_of(from);
        let to = here.map_or(0, |h| destination(h, step, &blocks, laid.layout.columns));
        let Some(&reached) = laid.order.get(to) else { return };
        if shift && let (Some(a), true) = (laid.cell_of(self.index), here.is_some()) {
            self.selected.extend(laid.order[a.min(to)..=a.max(to)].iter().copied());
        } else {
            self.index = reached;
            self.selected = BTreeSet::from([reached]);
        }
        self.gallery.kit_asked = false;
        (self.gallery.cursor, self.gallery.aim) = (Some(reached), Some(reached));
        cx.notify();
    }

    /// Return in the grid: the tile the keys stand on opened, else the photo selected.
    pub fn open_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(c) = self.gallery.cursor.take() {
            self.index = c;
        }
        self.edit(cx);
    }

    /// ⌘A in the grid: the selection completed with every photo of the bands it touches.
    pub fn select_bands(&mut self, cx: &mut Context<Self>) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let ranges: Vec<_> = laid.layout.bands.iter().map(|b| b.start..b.start + b.count).collect();
        let cells: BTreeSet<usize> = laid.order.iter().enumerate().filter(|(_, i)| self.selected.contains(i)).map(|(k, _)| k).collect();
        let bands = completed(&ranges, &cells, laid.cell_of(self.index));
        let whole: Vec<usize> = bands.into_iter().flat_map(|b| ranges[b].clone()).filter_map(|k| laid.order.get(k).copied()).collect();
        self.selected.extend(whole);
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
    fn select_all_completes_the_bands_the_selection_touches_else_the_open_photo_s() {
        let bands = [0..3, 3..5, 5..9];
        assert_eq!(completed(&bands, &BTreeSet::from([4]), Some(0)), vec![1]);
        assert_eq!(completed(&bands, &BTreeSet::new(), Some(6)), vec![2]);
        assert_eq!(completed(&bands, &BTreeSet::new(), None), vec![2]);
        // Twin: the open photo's band does not stand in for a selection's.
        assert_ne!(completed(&bands, &BTreeSet::from([4]), Some(0)), vec![0]);
    }
}
