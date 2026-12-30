//! Kernels that read their input, and any auxiliary image, at the pixel they write.

use super::*;
use oni_graph::Image;
use oni_render::{ColourSauce, Ends, Finish, Negative, NeutralNegative, Paper, Shoulder, Shown};

/// A kernel's composed shader; for one reading only its input, its source and its call on `v`, the
/// input at `p`, so `laid` may run several in one pass.
pub struct Kernel {
    pub(super) shader: LazyLock<String>,
    pub(super) alone: Option<(&'static str, &'static str)>,
}

/// A kernel reading its input, and any auxiliary image, at the pixel it writes.
pub struct PerPixel {
    pub(super) name: &'static str,
    pub(super) kernel: &'static Kernel,
    pub(super) params: Vec<u8>,
}

impl PerPixel {
    /// Whether it reads its input alone, so a pass that writes that input may hold it.
    pub(super) fn reads_alone(&self) -> bool {
        self.kernel.alone.is_some()
    }
}

impl Stage for PerPixel {
    fn name(&self) -> &'static str {
        self.name
    }

    fn shader(&self) -> &'static str {
        self.kernel.shader.as_str()
    }

    fn params(&self) -> Vec<u8> {
        self.params.clone()
    }
}

kernel!(STAGE47, wgsl::STAGE47, call "stage47_px(v)");
kernel!(NEGATIVE, wgsl::NEGATIVE, call "negative_px(v, vec2<f32>(p) + 0.5)");
kernel!(NEGATIVE_COLOURED, wgsl::NEGATIVE_COLOURED, call "negative_px(v, vec2<f32>(p) + 0.5)");
kernel!(PAPER, wgsl::PAPER, call "paper_px(v)");
kernel!(INVERSION, wgsl::INVERSION, call "inversion_px(v)");
kernel!(COLOUR_SAUCE, wgsl::COLOUR_SAUCE, call "colour_sauce_px(v)");
kernel!(SHOULDER, wgsl::SHOULDER, call "shoulder_px(v)");
kernel!(FINISH, wgsl::FINISH, call "finish_px(v)");
kernel!(EXPOSURE, wgsl::EXPOSURE_ADJUST, call "exposure_adjust_px(v)");
kernel!(RECIPROCAL, wgsl::RECIPROCAL, call "reciprocal_px(v)");
kernel!(NEUTRAL_NEGATIVE, wgsl::NEUTRAL_NEGATIVE, call "neutral_negative_px(v)");
kernel!(OUTPUT_CLIP, wgsl::OUTPUT_CLIP, call "output_clip_px(v)");
kernel!(FLAT_FIELD, [wgsl::FLAT_FIELD], "fn pixel(p: vec2<i32>) -> vec4<f32> { return flat_field_px(load(p), load1(p)); }");
kernel!(SATURATION, wgsl::SATURATION_CURVE, call "saturation_curve_px(v)");
kernel!(MATRIX, wgsl::COLOR_MATRIX, call "color_matrix_px(v)");
kernel!(TEXTURE, [wgsl::TEXTURE], "fn pixel(p: vec2<i32>) -> vec4<f32> { return texture_px(load(p), load1(p), load2(p)); }");
kernel!(VIGNETTE, wgsl::VIGNETTE, call "vignette_px(v, vec2<f32>(p) + 0.5)");
kernel!(LAMP, wgsl::LAMP, call "lamp_px(v)");
kernel!(HALATION_TAIL, [wgsl::HALATION_TAIL], "fn pixel(p: vec2<i32>) -> vec4<f32> { return halation_tail_px(load(p), load1(p), load2(p)); }");
kernel!(HALATION, [wgsl::HALATION], "fn pixel(p: vec2<i32>) -> vec4<f32> { return halation_px(load(p), load1(p)); }");

/// The fused stages 4 to 7 past Lighting on the negative, which `converted` lays before them.
pub fn stage47(k: &Stage47) -> PerPixel {
    PerPixel { name: "stage47", kernel: &STAGE47, params: bytemuck::bytes_of(&k.after_negative().packed(0)).to_vec() }
}

/// Lighting and the colour tools on the negative, in the pass stage 4-7 reads.
pub fn negative(k: &Negative) -> PerPixel {
    // Lighting alone takes the pass without the colour tools, its bits as they were.
    let (name, kernel) = if k.colours() { ("negative-coloured", &NEGATIVE_COLOURED) } else { ("negative", &NEGATIVE) };
    PerPixel { name, kernel, params: uniform(k.head(), &k.rows()) }
}

/// The window's shares printed on the paper, in the pass past stage 4-7's window.
pub fn paper(k: &Paper) -> PerPixel {
    PerPixel { name: "paper", kernel: &PAPER, params: uniform(HEAD, &k.rows()) }
}

/// The window's shares shown with no paper, the pure inversion, in the pass past stage 4-7's window.
pub fn inversion() -> PerPixel {
    PerPixel { name: "inversion", kernel: &INVERSION, params: uniform(HEAD, &[]) }
}

/// Hue bands then Colour sauce on the window's shares, in the pass past stage 4-7's window.
pub fn colour_sauce(k: &ColourSauce) -> PerPixel {
    PerPixel { name: "colour-sauce", kernel: &COLOUR_SAUCE, params: uniform(HEAD, &k.rows()) }
}

/// Secret Sauce on the window's shares, in the pass past stage 4-7's window.
pub fn shoulder(k: &Shoulder) -> PerPixel {
    PerPixel { name: "shoulder", kernel: &SHOULDER, params: uniform(HEAD, &k.rows()) }
}

/// The print's finish: its saturated colours compressed.
pub fn finish(k: &Finish) -> PerPixel {
    PerPixel { name: "finish", kernel: &FINISH, params: uniform(HEAD, &k.rows()) }
}

/// Stages 4 to 7 on `image` as `cpu::stage47` runs them, in one pass: Lighting on the negative, the windows, both
/// sauces, then the pure inversion or the paper; a measure's shares in the windows' own kernel.
pub fn converted(image: Image, k: &Stage47) -> Image {
    let e = image.extent();
    laid(image, shares(k, e).into_iter().chain(shown(k)).collect())
}

/// Lighting on the negative of extent `e`, then its windows' shares.
pub(super) fn shares(k: &Stage47, e: Rect) -> Vec<PerPixel> {
    let lit = k.negative.map(|n| negative(&n.on_extent([e.x as f32, e.y as f32], [e.w as f32, e.h as f32])));
    lit.into_iter().chain([stage47(k)]).collect()
}

/// What shows the windows' shares, both sauces laid on them: none for a measure.
pub(super) fn shown(k: &Stage47) -> Vec<PerPixel> {
    let shown = match &k.shown {
        Shown::Inversion => Some(inversion()),
        Shown::Paper(p) => Some(paper(p)),
        Shown::Shares => None,
    };
    // At none a sauce takes no pass, so every bit stays.
    let sauced = (k.colour_sauce != ColourSauce::NONE && shown.is_some()).then(|| colour_sauce(&k.colour_sauce));
    let shouldered = (k.shoulder != Shoulder::NONE && shown.is_some()).then(|| shoulder(&k.shoulder));
    let finished = (k.finish != Finish::NONE).then(|| finish(&k.finish));
    sauced.into_iter().chain(shouldered).chain(shown).chain(finished).collect()
}

/// `CIExposureAdjust` by `ev` stops.
pub fn exposure(ev: f32) -> PerPixel {
    PerPixel { name: "exposure-adjust", kernel: &EXPOSURE, params: uniform(HEAD, &[[ev, 0.0, 0.0, 0.0]]) }
}

/// A positive read as its own negative, its light inverted about `k`, held at `floor` below.
pub fn reciprocal(k: f32, floor: f32) -> PerPixel {
    PerPixel { name: "reciprocal", kernel: &RECIPROCAL, params: uniform(HEAD, &[[k, floor, 0.0, 0.0]]) }
}

/// The neutral negative: a scene exposed and developed on a colour negative's mean tone curve, its three layers alike.
pub fn neutral_negative(k: &NeutralNegative) -> PerPixel {
    PerPixel { name: "neutral-negative", kernel: &NEUTRAL_NEGATIVE, params: uniform(HEAD, &k.rows()) }
}

pub fn output_clip() -> PerPixel {
    output_ended(&Ends::PURE)
}

/// The output clip, then the print's ends laid on the clipped light.
pub fn output_ended(e: &Ends) -> PerPixel {
    PerPixel { name: "output-clip", kernel: &OUTPUT_CLIP, params: uniform(HEAD, &e.rows()) }
}

/// The division by the mask its first auxiliary image holds, laid on the frame's extent.
pub fn flat_field(k: &FlatField) -> PerPixel {
    PerPixel { name: "flat-field", kernel: &FLAT_FIELD, params: uniform(HEAD, &k.rows()) }
}

pub fn saturation(k: &SaturationCurve) -> PerPixel {
    PerPixel { name: "saturation-curve", kernel: &SATURATION, params: uniform(HEAD, &k.rows()) }
}

pub fn color_matrix(k: &ColorMatrix) -> PerPixel {
    PerPixel { name: "color-matrix", kernel: &MATRIX, params: uniform(HEAD, &k.rows()) }
}

/// Every channel the Rec. 2020 luminance, alpha kept.
pub fn luma_only() -> PerPixel {
    let w = oni_settings::axis::pipeline::LUMA_WEIGHTS;
    let row = [w[0], w[1], w[2], 0.0];
    color_matrix(&ColorMatrix { r_vector: row, g_vector: row, b_vector: row, ..ColorMatrix::default() })
}

/// The band: the narrow luma first, the blurred coefficients second, as auxiliary images.
pub fn texture(gain: f32) -> PerPixel {
    PerPixel { name: "texture", kernel: &TEXTURE, params: uniform(HEAD, &[[gain, 0.0, 0.0, 0.0]]) }
}

/// A lens's optical vignetting on the scan of `extent`; coordinates are the graph's, which only the radius reads.
pub fn optical_vignette(extent: Rect, stops: f32) -> PerPixel {
    let k = Vignette::on_extent([extent.x as f32, extent.y as f32], extent.w as usize, extent.h as usize, stops);
    PerPixel { name: "optical-vignette", kernel: &VIGNETTE, params: uniform(HEAD, &k.rows()) }
}

/// The scene's cut lights given back what the sensor's saturation took, for the glow drawn from them.
pub fn lamp(k: &oni_render::Lamp) -> PerPixel {
    PerPixel { name: "lamp", kernel: &LAMP, params: uniform(HEAD, &k.rows()) }
}

/// The halation's glow: its light spread by its three Gaussians, the narrowest the input, the others the auxiliary images.
pub fn halation_tail() -> PerPixel {
    PerPixel { name: "halation-tail", kernel: &HALATION_TAIL, params: uniform(HEAD, &[]) }
}

/// The halation on a film's layers' exposures, their glow the auxiliary image.
pub fn halation(k: &Halation) -> PerPixel {
    PerPixel { name: "halation", kernel: &HALATION, params: uniform(HEAD, &k.rows()) }
}
