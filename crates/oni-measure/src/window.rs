//! Where a measurement reads, in Core Image's frame: x right, y up, an extent's lower-left corner
//! its origin: a frame's measurement windows and a sheet's cells; the window's rule is `oni_settings::geometry`'s.

use oni_settings::cg::{Point, Rect};
use oni_settings::frame::ContactSheetGrid;
use oni_settings::PipelineSettings;

pub fn max_x(r: &Rect) -> f64 {
    r.x + r.width
}

pub fn max_y(r: &Rect) -> f64 {
    r.y + r.height
}

/// `CGRect.intersection`; disjoint rectangles give an empty one.
pub fn intersection(a: &Rect, b: &Rect) -> Rect {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (max_x(a).min(max_x(b)), max_y(a).min(max_y(b)));
    if x1 < x0 || y1 < y0 {
        return Rect::new(0.0, 0.0, 0.0, 0.0);
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

pub fn union(a: &Rect, b: &Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x0, y0, max_x(a).max(max_x(b)) - x0, max_y(a).max(max_y(b)) - y0)
}

/// The smallest rectangle of whole pixels holding `r`.
pub fn integral(r: &Rect) -> Rect {
    let (x0, y0) = (r.x.floor(), r.y.floor());
    Rect::new(x0, y0, max_x(r).ceil() - x0, max_y(r).ceil() - y0)
}

/// Rounded inward, so no partly covered pixel on a border is counted.
pub fn whole(r: &Rect) -> Rect {
    let (x, y) = (r.x.ceil(), r.y.ceil());
    Rect::new(x, y, max_x(r).floor() - x, max_y(r).floor() - y)
}

pub fn inset(r: &Rect, dx: f64, dy: f64) -> Rect {
    Rect::new(r.x + dx, r.y + dy, r.width - 2.0 * dx, r.height - 2.0 * dy)
}

/// `CGRect.contains(CGRect)`, edges included.
pub fn contains(outer: &Rect, inner: &Rect) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && max_x(inner) <= max_x(outer) && max_y(inner) <= max_y(outer)
}

/// The low edges in, the high edges out.
pub(crate) fn contains_point(r: &Rect, p: Point) -> bool {
    p.x >= r.x && p.x < max_x(r) && p.y >= r.y && p.y < max_y(r)
}

/// What the frame's measuring window reads, clear of its margin (`Geometry::read_in_crop`); empty is the whole.
pub fn measurement_windows(extent: &Rect, s: &PipelineSettings) -> Vec<Rect> {
    let Some(seen) = s.geometry.read_in_crop() else { return Vec::new() };
    let drawn = whole(&Rect::new(
        extent.x + seen.x * extent.width,
        extent.y + seen.y * extent.height,
        seen.width * extent.width,
        seen.height * extent.height,
    ));
    if drawn.width > 0.0 && drawn.height > 0.0 { vec![drawn] } else { Vec::new() }
}

/// Each frame's own window where the sheet carries one per frame, else its cell.
pub(crate) fn sheet_reads(grid: &ContactSheetGrid, extent: &Rect) -> Vec<Rect> {
    let Some(windows) = grid.windows.as_ref().filter(|w| w.len() as i64 == grid.frames) else {
        return sheet_cells(grid, extent);
    };
    windows
        .iter()
        .filter_map(|w| {
            let at = Rect::new(extent.x + w.x * extent.width, extent.y + w.y * extent.height, w.width * extent.width, w.height * extent.height);
            let read = whole(&intersection(&at, extent));
            (read.width >= 1.0 && read.height >= 1.0).then_some(read)
        })
        .collect()
}

/// The tiles as laid, the first row at the top. A sidecar's grid without
/// rows or columns lays nothing, and frames past its last cell fall below the extent.
pub(crate) fn sheet_cells(grid: &ContactSheetGrid, extent: &Rect) -> Vec<Rect> {
    if grid.columns <= 0 || grid.rows <= 0 {
        return Vec::new();
    }
    let columns = grid.columns as f64;
    let laid = columns * grid.tile.width + (columns + 1.0) * grid.margin;
    let scale = if laid > 0.0 { extent.width / laid } else { 1.0 };
    let (w, h, m) = (grid.tile.width * scale, grid.tile.height * scale, grid.margin * scale);
    (0..grid.frames.clamp(0, grid.columns.saturating_mul(grid.rows)))
        .filter_map(|index| {
            let row = (grid.rows - 1 - index / grid.columns) as f64;
            let at = Rect::new(extent.x + m + (index % grid.columns) as f64 * (w + m), extent.y + m + row * (h + m), w, h);
            let cell = whole(&intersection(&at, extent));
            (cell.width >= 1.0 && cell.height >= 1.0).then_some(cell)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::cg::Size;
    use oni_settings::geometry::read_as;

    fn extent() -> Rect {
        Rect::new(0.0, 0.0, 1400.0, 933.0)
    }

    #[test]
    fn a_frame_reads_clear_of_its_window_s_margin_untouched_or_drawn() {
        let mut s = PipelineSettings::default();
        let rest = measurement_windows(&extent(), &s);
        // 112 to 1288 across, 74.6 to 858.4 up, rounded inward.
        assert_eq!(rest, vec![Rect::new(112.0, 75.0, 1176.0, 783.0)]);
        s.geometry.measure_window = Some(Rect::new(0.5, 0.0, 0.5, 1.0));
        assert_eq!(measurement_windows(&extent(), &s), vec![Rect::new(756.0, 75.0, 588.0, 783.0)]);
        s.geometry.measure_window = Some(Rect::UNIT);
        assert_eq!(measurement_windows(&extent(), &s), rest, "laid on the picture's edge, it reads as the one it followed");
        // Twin: the window that reads the whole picture lies past it, and leaves nothing out.
        s.geometry.measure_window = Some(read_as(Rect::UNIT));
        assert!(measurement_windows(&extent(), &s).is_empty());
    }

    #[test]
    fn a_sheet_grid_without_columns_or_rows_lays_no_cell() {
        let grid = |columns, rows, frames| ContactSheetGrid { columns, rows, frames, tile: Size { width: 36.0, height: 24.0 }, margin: 2.0, windows: None };
        assert!(sheet_reads(&grid(0, 2, 4), &extent()).is_empty());
        assert!(sheet_cells(&grid(3, 0, 4), &extent()).is_empty());
        assert!(sheet_cells(&grid(-1, 2, 4), &extent()).is_empty());
        // Twin: a whole grid still lays its six, and frames past them add none, however many.
        assert_eq!(sheet_cells(&grid(3, 2, 6), &extent()).len(), 6);
        assert_eq!(sheet_cells(&grid(3, 2, 1000), &extent()), sheet_cells(&grid(3, 2, 6), &extent()));
        assert_eq!(sheet_cells(&grid(3, 2, i64::MAX), &extent()).len(), 6);
    }

    #[test]
    fn whole_rounds_inward_and_integral_outward() {
        let r = Rect::new(1.5, 2.25, 10.0, 4.5);
        assert_eq!(whole(&r), Rect::new(2.0, 3.0, 9.0, 3.0));
        assert_eq!(integral(&r), Rect::new(1.0, 2.0, 11.0, 5.0));
    }
}
