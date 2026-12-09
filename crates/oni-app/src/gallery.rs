//! `GalleryLayout`: where every cell is drawn, computed and never measured. The count asked is a most,
//! the tile follows the width down to its least; a scroll asks only for the range of cells in view.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub margin: f32,
    pub gutter: f32,
    pub padding: f32,
    /// Zero where a surface draws no header.
    pub header: f32,
    pub caption: f32,
    pub caption_gap: f32,
    /// A tile's least width: a column count asked is a most, so a tile never shrinks under the
    /// medal podium it carries, three `MedalStyle.tile-key` wide.
    pub least: f32,
}

impl Metrics {
    /// No caption reserved, as the sidebar names every photo and text
    /// layout costs at hundreds of cells.
    pub const GALLERY: Metrics = Metrics { margin: 24.0, gutter: 8.0, padding: 24.0, header: 37.0, caption: 0.0, caption_gap: 0.0, least: 60.0 };
}

/// `DS.Control.columnSteps`, dense first, and a rung of four past the film's six: zooming in steps
/// right, to fewer and larger tiles; the gallery opens on the largest, where a 1100 pt window fills its card.
pub const COLUMN_STEPS: [usize; 3] = [12, 6, 4];

/// One rung away, clamped, a count off a rung first snapping to the nearest.
pub fn column_step(count: usize, by: i32) -> usize {
    let here = (0..COLUMN_STEPS.len()).min_by_key(|&i| COLUMN_STEPS[i].abs_diff(count)).unwrap_or(0);
    COLUMN_STEPS[(here as i32 + by).clamp(0, COLUMN_STEPS.len() as i32 - 1) as usize]
}

/// The columns a launch opens on: the count kept, on its nearest rung, else the largest tiles.
pub fn kept_columns(preferences: &crate::preferences::Preferences) -> usize {
    preferences.int(crate::preferences::GALLERY_COLUMNS).map_or(COLUMN_STEPS[2], |n| column_step(n.max(1) as usize, 0))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub title: String,
    pub caption: String,
    pub start: usize,
    pub count: usize,
    pub top: f32,
    pub grid_top: f32,
    pub row_count: usize,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub metrics: Metrics,
    pub columns: usize,
    pub width: f32,
    /// The picture; the cell adds the caption under it.
    pub tile: (f32, f32),
    pub cell: (f32, f32),
    pub bands: Vec<Band>,
    pub count: usize,
    pub height: f32,
}

/// Rows of slack laid on both sides of the viewport, so a scroll never shows a cell being made.
pub const OVERSCAN: usize = 1;

impl Layout {
    /// `groups` are each band's title, caption and count, in document order.
    pub fn new(groups: &[(String, String, usize)], columns: usize, width: f32, metrics: Metrics) -> Layout {
        let fit = ((width - 2.0 * metrics.margin + metrics.gutter) / (metrics.least + metrics.gutter)).floor().max(1.0) as usize;
        let n = columns.max(1).min(fit);
        let usable = (width - 2.0 * metrics.margin - (n - 1) as f32 * metrics.gutter).max(0.0);
        let tile_width = usable / n as f32;
        let tile_height = tile_width * 2.0 / 3.0;
        let cell_height = tile_height + metrics.caption_gap + metrics.caption;
        let mut bands = Vec::new();
        let mut y = metrics.padding;
        let mut start = 0;
        for (title, caption, count) in groups.iter().filter(|g| g.2 > 0) {
            let top = y;
            if metrics.header > 0.0 {
                y += metrics.header + metrics.gutter;
            }
            let rows = count.div_ceil(n);
            let grid_top = y;
            y += rows as f32 * cell_height + (rows - 1) as f32 * metrics.gutter;
            bands.push(Band {
                title: title.clone(),
                caption: caption.clone(),
                start,
                count: *count,
                top,
                grid_top,
                row_count: rows,
                bottom: y,
            });
            start += count;
            y += metrics.gutter;
        }
        if !bands.is_empty() {
            y -= metrics.gutter;
        }
        let height = if bands.is_empty() { 0.0 } else { y + metrics.padding };
        Layout { metrics, columns: n, width, tile: (tile_width, tile_height), cell: (tile_width, cell_height), bands, count: start, height }
    }

    pub fn row_pitch(&self) -> f32 {
        self.cell.1 + self.metrics.gutter
    }

    fn column_pitch(&self) -> f32 {
        self.cell.0 + self.metrics.gutter
    }

    pub fn band(&self, index: usize) -> Option<&Band> {
        if index >= self.count {
            return None;
        }
        let at = self.bands.partition_point(|b| b.start <= index);
        self.bands.get(at.checked_sub(1)?)
    }

    pub fn frame(&self, index: usize) -> Option<Rect> {
        let band = self.band(index)?;
        let local = index - band.start;
        Some(Rect {
            x: self.metrics.margin + (local % self.columns) as f32 * (self.tile.0 + self.metrics.gutter),
            y: band.grid_top + (local / self.columns) as f32 * self.row_pitch(),
            width: self.cell.0,
            height: self.cell.1,
        })
    }

    fn row(&self, y: f32, band: &Band) -> usize {
        let raw = (y - band.grid_top) / self.row_pitch();
        if raw <= 0.0 { 0 } else { (band.row_count - 1).min(raw as usize) }
    }

    /// The cell whose frame holds the point; none on the ground: a gutter, a margin, the room past a band's
    /// last cell or under its rows. A click and a menu reach this one.
    pub fn cell_at(&self, x: f32, y: f32) -> Option<usize> {
        let near = self.index_at(x, y)?;
        let f = self.frame(near)?;
        (x >= f.x && x < f.x + f.width && y >= f.y && y < f.y + f.height).then_some(near)
    }

    /// The cell nearest a point, clamped to the nearest band, column or row rather than refused: where a
    /// drop lands.
    pub fn index_at(&self, x: f32, y: f32) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        let at = self.bands.iter().position(|b| y < b.bottom).unwrap_or(self.bands.len() - 1);
        let band = &self.bands[at];
        let column = (((x - self.metrics.margin) / self.column_pitch()).max(0.0) as usize).min(self.columns - 1);
        let local = self.row(y, band) * self.columns + column;
        Some((band.start + band.count - 1).min(band.start + local))
    }

    /// The cell a drop lands beside and whether past it, by the half under the point: the far side
    /// of a band's last cell is that band's end, never the next band's start.
    pub fn boundary(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        let near = self.index_at(x, y)?;
        let frame = self.frame(near)?;
        Some((near, x >= frame.x + frame.width / 2.0))
    }

    /// The drop line a boundary draws: in the gutter before its cell, or past it.
    pub fn boundary_line(&self, (cell, past): (usize, bool), thickness: f32) -> Option<Rect> {
        let r = self.frame(cell)?;
        let half = self.metrics.gutter / 2.0;
        if self.columns == 1 {
            let y = if past { r.y + r.height + half } else { r.y - half };
            return Some(Rect { x: r.x, y: y - thickness / 2.0, width: r.width, height: thickness });
        }
        let x = if past { r.x + r.width + half } else { r.x - half };
        Some(Rect { x: x - thickness / 2.0, y: r.y, width: thickness, height: r.height })
    }

    /// The cells between `top` and `top + viewport`, one row of slack either side: one range, since
    /// index order follows the document's.
    pub fn cells(&self, top: f32, viewport: f32) -> Range<usize> {
        if self.count == 0 || viewport <= 0.0 {
            return 0..0;
        }
        let slack = OVERSCAN as f32 * self.row_pitch();
        let (low, high) = (top - slack, top + viewport + slack);
        let Some(head) = self.bands.iter().position(|b| b.bottom > low) else { return 0..0 };
        let Some(tail) = self.bands.iter().rposition(|b| b.top < high) else { return 0..0 };
        if tail < head {
            return 0..0;
        }
        let (head, tail) = (&self.bands[head], &self.bands[tail]);
        let first = head.start + self.row(low, head) * self.columns;
        let last = (tail.start + tail.count - 1).min(tail.start + self.row(high, tail) * self.columns + self.columns - 1);
        if first > last { 0..0 } else { first..last + 1 }
    }

    /// The most cells `cells` gives for a viewport, wherever it scrolls: the tiles keep one slot each
    /// while the grid moves, so a scroll remakes no tile.
    pub fn slots(&self, viewport: f32) -> usize {
        if self.count == 0 || viewport <= 0.0 {
            return 0;
        }
        let span = viewport + 2.0 * OVERSCAN as f32 * self.row_pitch();
        // A row cut at each end of the span, one more where a band ends inside it.
        let rows = (span / self.row_pitch()).ceil() as usize + 2;
        (rows * self.columns).min(self.count)
    }

    /// The bands whose header is in view, by index.
    pub fn headers(&self, top: f32, viewport: f32) -> Range<usize> {
        if self.bands.is_empty() || viewport <= 0.0 {
            return 0..0;
        }
        let slack = OVERSCAN as f32 * self.row_pitch();
        let (low, high) = (top - slack, top + viewport + slack);
        let first = self.bands.iter().position(|b| b.bottom > low);
        let last = self.bands.iter().rposition(|b| b.top < high);
        match (first, last) {
            (Some(f), Some(l)) if l >= f => f..l + 1,
            _ => 0..0,
        }
    }

    /// `reveal(_:from:in:)`: the shortest move that shows a cell, clearing the pinned header too;
    /// `None` when it is already in view.
    pub fn reveal(&self, index: usize, top: f32, viewport: f32) -> Option<f32> {
        let frame = self.frame(index)?;
        let (gutter, header) = (self.metrics.gutter, self.metrics.header);
        let wanted = if frame.y - gutter - header < top {
            let band_top = self.band(index).map_or(0.0, |b| b.top);
            (frame.y - gutter - header).max(band_top)
        } else if frame.y + frame.height + gutter > top + viewport {
            frame.y + frame.height + gutter - viewport
        } else {
            return None;
        };
        let clamped = wanted.max(0.0).min((self.height - viewport).max(0.0));
        ((clamped - top).abs() >= 0.5).then_some(clamped)
    }

    /// `offset(landing:in:)`: the cell's middle at the viewport's, clamped to the content; the top
    /// when no cell is named.
    pub fn landing(&self, index: Option<usize>, viewport: f32) -> f32 {
        let Some(frame) = index.and_then(|i| self.frame(i)) else { return 0.0 };
        (frame.y + frame.height / 2.0 - viewport / 2.0).max(0.0).min((self.height - viewport).max(0.0))
    }

    /// `header(at:)` with `pin(of:at:)`: the band under the top edge and where its header is held
    /// until the band's end pushes it off; `None` while the band's own header shows in place.
    pub fn pinned(&self, top: f32) -> Option<(usize, f32)> {
        if self.metrics.header <= 0.0 {
            return None;
        }
        let index = self.bands.iter().rposition(|b| b.top <= top).unwrap_or(0);
        let band = self.bands.get(index)?;
        let y = band.top.max(top).min(band.bottom - self.metrics.header);
        (y > band.top).then_some((index, y))
    }

    /// The scroll offset kept inside the content.
    pub fn clamped(&self, scroll: f32, viewport: f32) -> f32 {
        scroll.clamp(0.0, (self.height - viewport).max(0.0))
    }
}

#[cfg(test)]
mod tests;
