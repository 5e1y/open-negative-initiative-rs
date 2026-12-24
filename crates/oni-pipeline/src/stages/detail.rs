//! Detail in two stages, rows then columns, each reading its margin around the pixel.

use super::*;
use oni_graph::Image;

shader!(
    DETAIL_ROWS,
    [wgsl::DETAIL_ROWS],
    r#"
fn detail_source(x: i32, y: i32) -> vec3<f32> { return load(vec2<i32>(x, y)).rgb; }
fn pixel(p: vec2<i32>) -> vec4<f32> { return detail_rows_px(p.x, p.y); }
"#
);
/// `detailRows`: the source widened by `disk` each side, read clamped to its edges.
struct DetailRows(Detail);

impl Stage for DetailRows {
    fn name(&self) -> &'static str {
        "detail-rows"
    }

    fn shader(&self) -> &'static str {
        DETAIL_ROWS.as_str()
    }

    fn params(&self) -> Vec<u8> {
        uniform(HEAD, &self.0.rows())
    }

    fn extent(&self, input: Rect) -> Rect {
        input.outset(self.0.disk as i32, 0)
    }

    fn input_region(&self, output: Rect) -> Rect {
        output.outset(self.0.reach[0].max(self.0.reach[1]) as i32, 0)
    }
}

/// Detail on `image`, then `after` on each pixel in the columns' own pass: the kernels past it cost no read of their own.
pub fn detailed(image: Image, k: Detail, after: Vec<PerPixel>) -> Image {
    let rows = image.clone().then(DetailRows(k));
    let at = after.iter().position(|k| !k.reads_alone()).unwrap_or(after.len());
    let mut after = after;
    let apart = after.split_off(at);
    laid(image.then_reading(DetailColumns(fused::columns(uniform(HEAD, &k.rows()), &after), k), &[rows]), apart)
}

/// `detailColumns` and the kernels laid past it: the rows pass its auxiliary image, read `disk` across and `margin` down.
struct DetailColumns(fused::Fused, Detail);

impl Stage for DetailColumns {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn shader(&self) -> &'static str {
        self.0.shader()
    }

    fn params(&self) -> Vec<u8> {
        self.0.params()
    }

    fn aux_region(&self, _: usize, output: Rect) -> Rect {
        output.outset(self.1.disk as i32, self.1.margin() as i32)
    }
}
