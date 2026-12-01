//! Kernels that read whole tables beside their input: the curves and a film's tables.

use super::*;

kernel!(
    CURVES,
    [wgsl::CURVES],
    r#"
fn curves_rgb_lut(k: u32) -> vec4<f32> { return load1(vec2<i32>(i32(k), 0)); }
fn curves_luma_lut(k: u32) -> vec4<f32> { return load2(vec2<i32>(i32(k), 0)); }
fn pixel(p: vec2<i32>) -> vec4<f32> { return curves_px(load(p)); }
"#
);

kernel!(
    NEGATIVE,
    [wgsl::VIRTUAL_NEGATIVE],
    r#"
fn negative_table(i: u32, j: u32) -> vec4<f32> { return load1(vec2<i32>(i32(i), i32(j))); }
fn pixel(p: vec2<i32>) -> vec4<f32> { return virtual_negative_px(load(p)); }
"#
);
kernel!(
    FILM_EXPOSURE,
    [wgsl::VIRTUAL_NEGATIVE],
    r#"
fn negative_table(i: u32, j: u32) -> vec4<f32> { return load1(vec2<i32>(i32(i), i32(j))); }
fn pixel(p: vec2<i32>) -> vec4<f32> { return virtual_exposure_px(load(p)); }
"#
);
kernel!(
    FILM_DEVELOPMENT,
    [wgsl::VIRTUAL_NEGATIVE],
    r#"
fn negative_table(i: u32, j: u32) -> vec4<f32> { return load1(vec2<i32>(i32(i), i32(j))); }
fn pixel(p: vec2<i32>) -> vec4<f32> { return virtual_development_px(load(p)); }
"#
);

/// A kernel reading whole tables beside its input: the curves' two rows, or a cube laid `n²` by `n`.
pub struct Tabled {
    inner: PerPixel,
    tables: Rect,
}

impl Stage for Tabled {
    fn name(&self) -> &'static str {
        self.inner.name
    }

    fn shader(&self) -> &'static str {
        self.inner.shader()
    }

    fn params(&self) -> Vec<u8> {
        self.inner.params()
    }

    fn aux_region(&self, _: usize, _: Rect) -> Rect {
        self.tables
    }
}

/// The curves, their RGB table the first auxiliary image and the luma table the second.
pub fn curves(k: &Curves) -> Tabled {
    let head = [0, 0, 0, LUT_SIZE as u32];
    let bent = [k.bent[0], k.bent[1], k.bent[2], 0.0];
    Tabled {
        inner: PerPixel { name: "curves", kernel: &CURVES, params: uniform(head, &[bent]) },
        tables: Rect::new(0, 0, LUT_SIZE as u32, 1),
    }
}

/// The virtual negative, its film's table the auxiliary image.
pub fn virtual_negative(k: &VirtualNegative) -> Tabled {
    on_film("virtual-negative", &NEGATIVE, k)
}

/// The virtual negative's exposure alone, each layer's on its channel, its film's table the auxiliary image.
pub fn virtual_exposure(k: &VirtualNegative) -> Tabled {
    on_film("virtual-exposure", &FILM_EXPOSURE, k)
}

/// The virtual negative's development of its layers' exposures, its film's table the auxiliary image.
pub fn virtual_development(k: &VirtualNegative) -> Tabled {
    on_film("virtual-development", &FILM_DEVELOPMENT, k)
}

fn on_film(name: &'static str, kernel: &'static Kernel, k: &VirtualNegative) -> Tabled {
    let (w, h) = k.table_size();
    Tabled { inner: PerPixel { name, kernel, params: uniform(k.head(), &k.rows()) }, tables: Rect::new(0, 0, w as u32, h as u32) }
}
