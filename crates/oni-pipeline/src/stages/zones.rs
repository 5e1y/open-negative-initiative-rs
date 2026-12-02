//! The Zone System's cells as a stage: a picture reduced to its grid, a texel a cell, laid at the origin.

use super::*;
pub use oni_render::ZoneCells;

shader!(ZONE_CELLS, [wgsl::ZONE_CELLS], "fn pixel(p: vec2<i32>) -> vec4<f32> { return zone_cells_px(p); }");

/// `zone_cells` on a picture whose extent `ZoneCells` holds: each output texel one cell's sums.
pub struct ZoneSums(pub ZoneCells);

impl Stage for ZoneSums {
    fn name(&self) -> &'static str {
        "zone-cells"
    }

    fn shader(&self) -> &'static str {
        ZONE_CELLS.as_str()
    }

    fn params(&self) -> Vec<u8> {
        uniform(self.0.head(), &self.0.rows())
    }

    fn extent(&self, _: Rect) -> Rect {
        Rect::new(0, 0, self.0.grid[0], self.0.grid[1])
    }

    fn input_region(&self, output: Rect) -> Rect {
        let k = &self.0;
        let along = |from: i32, to: i32, axis: usize| {
            let first = oni_render::cpu::zone_span(from.max(0) as u32, k.grid[axis], k.size[axis]).0;
            let last = oni_render::cpu::zone_span((to - 1).max(0) as u32, k.grid[axis], k.size[axis]).1;
            (k.origin[axis] + first as i32, k.origin[axis] + last as i32)
        };
        let ((x0, x1), (y0, y1)) = (along(output.x, output.right(), 0), along(output.y, output.bottom(), 1));
        Rect::from_corners(x0, y0, x1, y1)
    }
}
