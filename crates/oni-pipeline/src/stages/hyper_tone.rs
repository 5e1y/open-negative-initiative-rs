//! Hyper-Tone's passes: the map of a photo's surroundings, and the law laid between the windows and the colour laws.

use super::*;
use oni_graph::Image;
use oni_render::HyperTone;

kernel!(HYPER_MOMENTS, wgsl::HYPER_MOMENTS, call "hyper_moments_px(v)");
shader!(HYPER_COEFFICIENTS, [wgsl::HYPER_COEFFICIENTS], "fn pixel(p: vec2<i32>) -> vec4<f32> { return hyper_coefficients_px(load(p), load1(vec2<i32>(0, 0))); }");

/// `converted` with Hyper-Tone `h` between the windows and the colour laws, in the same pass, its surroundings read off
/// `drawn`, the photo's map.
pub fn hyper_toned(image: Image, k: &Stage47, h: &HyperTone, drawn: &Image) -> Image {
    let (e, m) = (image.extent(), drawn.extent());
    let to = [f64::from(m.w) / f64::from(e.w.max(1)), f64::from(m.h) / f64::from(e.h.max(1))];
    let from = |to: f64, map: i32, frame: i32| (f64::from(map) - to * f64::from(frame)) as f32;
    let place = [[to[0] as f32, 0.0, from(to[0], m.x, e.x)], [0.0, to[1] as f32, from(to[1], m.y, e.y)]];
    image.then_reading(HyperToned::new(&shares(k, e), h, place, m, &shown(k)), std::slice::from_ref(drawn))
}

/// The map Hyper-Tone reads a photo's surroundings off, drawn on its whole frame reduced, `image`, read by `k`: its
/// lightness blurred, less what each edge holds, with its middle.
pub fn hyper_map(image: Image, k: &Stage47) -> Image {
    let e = image.extent();
    let long = f64::from(e.w.max(e.h));
    let moments = laid(image, shares(k, e).into_iter().chain([hyper_moments()]).collect());
    // Each side rounds to one pixel: the mean of the whole.
    let mean = moments.clone().averaged(1.0 / long);
    let coefficients = blurred(moments, HyperTone::REACH * long, false).then_reading(HyperCoefficients, &[mean]);
    blurred(coefficients, HyperTone::REACH * long / 2.0, false)
}

/// The lightness of the window's shares and its square, in the pass past stage 4-7's window.
pub fn hyper_moments() -> PerPixel {
    PerPixel { name: "hyper-moments", kernel: &HYPER_MOMENTS, params: uniform(HEAD, &HyperTone::moments_rows()) }
}

/// Hyper-Tone's map off its blurred moments, their mean over the photo its one auxiliary pixel.
struct HyperCoefficients;

impl Stage for HyperCoefficients {
    fn name(&self) -> &'static str {
        "hyper-coefficients"
    }

    fn shader(&self) -> &'static str {
        HYPER_COEFFICIENTS.as_str()
    }

    fn params(&self) -> Vec<u8> {
        uniform([0; 4], &HyperTone::coefficients_rows())
    }

    fn aux_region(&self, _index: usize, _output: Rect) -> Rect {
        Rect::new(0, 0, 1, 1)
    }
}

/// Hyper-Tone and the kernels around it in one pass, its map of extent `drawn` read where `place` takes a pixel's centre.
struct HyperToned {
    pass: fused::Fused,
    place: [[f32; 3]; 2],
    drawn: Rect,
}

impl HyperToned {
    fn new(before: &[PerPixel], k: &HyperTone, place: [[f32; 3]; 2], drawn: Rect, after: &[PerPixel]) -> Self {
        HyperToned { pass: fused::hyper_toned(before, uniform([0; 4], &k.rows(place)), after), place, drawn }
    }
}

impl Stage for HyperToned {
    fn name(&self) -> &'static str {
        self.pass.name()
    }

    fn shader(&self) -> &'static str {
        self.pass.shader()
    }

    fn params(&self) -> Vec<u8> {
        self.pass.params()
    }

    fn aux_region(&self, _index: usize, output: Rect) -> Rect {
        mapped(&self.place, output, 2).nearest_in(&self.drawn)
    }
}
