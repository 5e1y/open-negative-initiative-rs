//! Hyper-Tone's passes, which Shadows and Highlights share: the map of a photo's surroundings, and the laws laid between
//! the windows and the colour laws.

use super::*;
use oni_graph::Image;
use oni_graph::stages::Crop;
use oni_render::{HyperTone, Surroundings};

kernel!(HYPER_MOMENTS, wgsl::HYPER_MOMENTS, call "hyper_moments_px(v)");
kernel!(HYPER_COEFFICIENTS, wgsl::HYPER_COEFFICIENTS, call "hyper_coefficients_px(v)");

/// Where a film's picture lies on a frame, in its pixels: what is read of it, clear of its bare film and of its holder, and
/// its edges, past which Hyper-Tone fades.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub read: Rect,
    pub edges: [f32; 4],
}

impl Picture {
    /// The whole of `frame`.
    pub fn whole(frame: Rect) -> Self {
        Picture { read: frame, edges: [frame.x, frame.y, frame.right(), frame.bottom()].map(|v| v as f32) }
    }

    /// The long side of what is read of it.
    fn long(&self) -> f64 {
        f64::from(self.read.w.max(self.read.h))
    }
}

/// `converted` with Hyper-Tone `h` between the windows and the colour laws, in the same pass, its surroundings read off
/// `drawn`, the photo's map and its mean, with the extent of the frame it was drawn on and its picture there.
pub fn hyper_toned(image: Image, k: &Stage47, h: &HyperTone, (drawn, m, picture): (&[Image; 2], Rect, &Picture)) -> Image {
    let e = image.extent();
    let to = [f64::from(m.w) / f64::from(e.w.max(1)), f64::from(m.h) / f64::from(e.h.max(1))];
    let from = |to: f64, map: i32, frame: i32| (f64::from(map) - to * f64::from(frame)) as f32;
    let place = [[to[0] as f32, 0.0, from(to[0], m.x, e.x)], [0.0, to[1] as f32, from(to[1], m.y, e.y)]];
    let on = Surroundings { place, edges: picture.edges, fade: (HyperTone::REACH * picture.long()) as f32 };
    image.then_reading(HyperToned::new(&shares(k, e), h, on, drawn[0].extent(), &shown(k)), drawn)
}

/// The lightnesses of a photo's shares on its `picture`, in its whole frame reduced, `image`, read by `k`.
pub fn hyper_moments(image: Image, picture: &Picture, k: &Stage47) -> Image {
    let frame = image.extent();
    let moments = PerPixel { name: "hyper-moments", kernel: &HYPER_MOMENTS, params: uniform(HEAD, &HyperTone::moments_rows()) };
    laid(image.then(Crop(picture.read)), shares(k, frame).into_iter().chain([moments]).collect())
}

/// The map Hyper-Tone reads a photo's surroundings off, its `moments` blurred, less what each edge holds; then their mean
/// over the photo, one pixel.
pub fn hyper_map(moments: Image, picture: &Picture) -> [Image; 2] {
    let long = picture.long();
    // Each side rounds to one pixel: the mean of the whole.
    let mean = moments.clone().averaged(1.0 / long);
    let coefficients = PerPixel { name: "hyper-coefficients", kernel: &HYPER_COEFFICIENTS, params: uniform(HEAD, &HyperTone::coefficients_rows()) };
    let coefficients = blurred(moments, HyperTone::REACH * long, false).then(coefficients);
    [blurred(coefficients, HyperTone::REACH * long / 2.0, false), mean]
}

/// Hyper-Tone and the kernels around it in one pass, its map of extent `drawn` read where `place` takes a pixel's centre.
struct HyperToned {
    pass: fused::Fused,
    place: [[f32; 3]; 2],
    drawn: Rect,
}

impl HyperToned {
    fn new(before: &[PerPixel], k: &HyperTone, on: Surroundings, drawn: Rect, after: &[PerPixel]) -> Self {
        HyperToned { pass: fused::hyper_toned(before, uniform([0; 4], &k.rows(&on)), after), place: on.place, drawn }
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

    fn aux_region(&self, index: usize, output: Rect) -> Rect {
        if index > 0 { Rect::new(0, 0, 1, 1) } else { mapped(&self.place, output, 2).nearest_in(&self.drawn) }
    }
}
