//! The Zone System's cells: the print's light averaged over a grid of near-square cells, each sample
//! clipped to the screen's gamut first, as the histogram counts it.

use super::*;

/// The cells along the picture's long side; a picture shorter than this has a cell a pixel.
pub const ZONE_CELLS: u32 = 32;

/// A picture's extent, its grid of cells and the screen the light is clipped to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneCells {
    pub origin: [i32; 2],
    pub size: [u32; 2],
    /// Columns and rows.
    pub grid: [u32; 2],
    /// Linear Rec. 2020 into the screen's linear primaries.
    pub to: [V3; 3],
    /// The luminance of the screen's light in Rec. 2020: `LUMA` through the screen's way back.
    pub luma: V3,
}

impl ZoneCells {
    /// The cells of a picture at `origin` of `size`, on the screen `to` enters and `back` leaves.
    pub fn new(origin: [i32; 2], size: [u32; 2], to: [V3; 3], back: [V3; 3]) -> ZoneCells {
        let luma = std::array::from_fn(|j| (0..3).map(|c| LUMA[c] * back[c][j]).sum());
        ZoneCells { origin, size, grid: grid(size), to, luma }
    }

    pub fn head(&self) -> [u32; 4] {
        [self.grid[0], self.grid[1], self.size[0], self.size[1]]
    }

    pub fn rows(&self) -> Vec<V4> {
        let mut rows = vec![[self.origin[0] as f32, self.origin[1] as f32, 0.0, 0.0]];
        rows.extend(self.to.iter().map(|r| v3(*r, 0.0)));
        rows.push(v3(self.luma, 0.0));
        rows
    }

    /// The luminance a sample shows: the screen's gamut clips it, then its Rec. 2020 Y.
    pub fn luminance(&self, p: V3) -> f32 {
        let shown: V3 = std::array::from_fn(|c| clamp(dot(self.to[c], p), 0.0, 1.0));
        dot(self.luma, shown)
    }
}

/// Columns and rows: `ZONE_CELLS` on the long side, the short side's cells as near square as whole ones fall.
pub fn grid(size: [u32; 2]) -> [u32; 2] {
    let long = size[0].max(size[1]).max(1);
    let cell = f64::from(long) / f64::from(ZONE_CELLS.min(long));
    size.map(|v| ((f64::from(v) / cell).round() as u32).clamp(1, v.max(1)))
}

/// The pixels from and up to which cell `i` of `n` reads along a side of `len`: every pixel in one cell.
pub fn span(i: u32, n: u32, len: u32) -> (u32, u32) {
    (i * len / n, (i + 1) * len / n)
}

/// Each cell's sum of alpha times luminance, sum of alpha and pixels read, row by row; alpha within [0, 1].
pub fn zone_cells(image: &Image, k: &ZoneCells) -> Vec<V4> {
    let [cols, rows] = k.grid;
    let mut out = Vec::with_capacity((cols * rows) as usize);
    for j in 0..rows {
        let (y0, y1) = span(j, rows, k.size[1]);
        for i in 0..cols {
            let (x0, x1) = span(i, cols, k.size[0]);
            let mut sum = [0.0f32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let s = image.at(x as usize, y as usize);
                    let a = clamp(s[3], 0.0, 1.0);
                    sum = [sum[0] + a * k.luminance(rgb(s)), sum[1] + a, sum[2] + 1.0];
                }
            }
            out.push(v3(sum, 0.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_is_near_square_on_whole_pixels_and_every_pixel_falls_in_one_cell() {
        assert_eq!(grid([1024, 683]), [32, 21]);
        assert_eq!(grid([683, 1024]), [21, 32]);
        assert_eq!(grid([20, 7]), [20, 7], "a tiny picture takes a cell a pixel");
        assert_eq!(grid([1000, 1]), [32, 1]);
        for (n, len) in [(32, 1024), (21, 683), (32, 37), (7, 7)] {
            let covered: u32 = (0..n).map(|i| span(i, n, len)).map(|(a, b)| b - a).sum();
            assert_eq!(covered, len);
            assert!((0..n).all(|i| span(i, n, len).1 > span(i, n, len).0), "no empty cell");
            assert!((1..n).all(|i| span(i, n, len).0 == span(i - 1, n, len).1));
        }
        // Twin: cells laid on a rounded width leave pixels out.
        let rounded: u32 = (0..21u32).map(|_| 683 / 21).sum();
        assert_ne!(rounded, 683);
    }
}
