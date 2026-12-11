//! The gallery's layout: its bands and cells computed, never measured. The count asked is a most, the
//! tile follows the width down to its least.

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
}

#[cfg(test)]
mod tests;
