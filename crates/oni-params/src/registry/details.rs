//! The Crop tab's angle and the Details tab: what sharpens, cleans and textures the print.

use super::*;
use oni_core::knob::CHROMA_FORCE_RANGE;
use oni_settings::blocks::{ChromaDenoise, Sharpen, Texture};

const SHARPENING: (Tab, &str) = (Tab::Details, "Sharpening");
const DENOISE: (Tab, &str) = (Tab::Details, "Chroma Denoise");
const TEXTURE: (Tab, &str) = (Tab::Details, "Texture");

/// A contact sheet, whose render leaves sharpening and chroma denoise out: its frames are seen too small for them.
fn on_sheet(s: &PipelineSettings) -> bool {
    s.sheet.is_some()
}

/// Why sharpening and chroma denoise wait on a contact sheet: nothing on the photo brings them in.
fn sheet_why(_: &PipelineSettings) -> Option<Why> {
    Some(Why { said: oni_i18n::marked("Not on a contact sheet"), unlocks: None })
}

pub(super) fn crop() -> Vec<Param> {
    let turn = Formula::Kernel { kernel: "warp", equation: "the frame turned by its degrees about its centre" };
    vec![slider("crop.angle", oni_i18n::marked("Angle"), (Tab::Crop, oni_i18n::marked("Straighten")), Stage::Frame, turn, Slider::on(Knob::Angle, oni_settings::frame::Geometry::ANGLE_RANGE, Readout::Degrees))]
}

pub(super) fn all() -> Vec<Param> {
    let sharpen = Formula::Kernel { kernel: "detail", equation: "the luma's edges × amount, v + a (v − blur_r(v)), the halo held back" };
    let chroma = Formula::Kernel { kernel: "detail", equation: "the chroma blurred over its radius, by its amount, the luma kept" };
    let texture = Formula::Kernel { kernel: "texture", equation: "the luma's middle frequencies, two blurs apart, gained" };
    vec![
        slider("sharpen.amount", oni_i18n::marked("Amount"), SHARPENING, Stage::Effects, sharpen, Slider::on(Knob::SharpenAmount, Sharpen::AMOUNT_RANGE, Readout::Times))
            .idle_because(on_sheet, sheet_why),
        slider("sharpen.radius", oni_i18n::marked("Radius"), SHARPENING, Stage::Effects, sharpen, Slider::on(Knob::SharpenRadius, Sharpen::radius_range(), Readout::Pixels)).bend(Bend::Centre(Sharpen::RADIUS_ANCHOR))
            .idle_because(on_sheet, sheet_why),
        slider("sharpen.halo", oni_i18n::marked("Halo suppression"), SHARPENING, Stage::Effects, sharpen, Slider::on(Knob::SharpenHalo, Sharpen::HALO_RANGE, Readout::Percent))
            .idle_because(on_sheet, sheet_why),
        slider("denoise.amount", oni_i18n::marked("Amount"), DENOISE, Stage::Effects, chroma, Slider::on(Knob::ChromaForce, CHROMA_FORCE_RANGE, Readout::Percent)).shown(coloured)
            .idle_because(on_sheet, sheet_why),
        slider("denoise.radius", oni_i18n::marked("Radius"), DENOISE, Stage::Effects, chroma, Slider::on(Knob::ChromaRadius, ChromaDenoise::RADIUS_RANGE, Readout::Pixels)).shown(coloured)
            .idle_because(on_sheet, sheet_why),
        slider("texture.amount", "Texture", TEXTURE, Stage::Effects, texture, Slider::on(Knob::Texture, Texture::RANGE, Readout::SignedTimes)),
    ]
}
