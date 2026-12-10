//! The Roll tab: what evens the capture and reads each channel's window.

use super::*;
use oni_core::knob::Channel;
use oni_settings::blocks::Gains;
use oni_settings::frame::FlatField;
use oni_settings::lens::LensCorrection;

const FLAT: (Tab, &str) = (Tab::Roll, "Flat-Field");
const LENS: (Tab, &str) = (Tab::Roll, "Lens Corrections");
const FILTRATION: (Tab, &str) = (Tab::Roll, oni_i18n::marked("Filtration"));
const HIGHLIGHTS: (Tab, &str) = (Tab::Roll, "Highlight Detail");

pub(super) fn all() -> Vec<Param> {
    let flat = Formula::Textures { kernel: "flat_field", textures: "the light's falloff divided out through its mask, by its amount, warmed and tinted" };
    let map = Formula::Kernel { kernel: "warp", equation: "the lens's radial map, each channel's by its share" };
    let falloff = Formula::Kernel { kernel: "vignette", equation: "the lens's falloff lifted by its share" };
    let gains = Formula::Kernel { kernel: "stage47", equation: "each channel's light × 2^EV before its window is read" };
    let ceiling = Formula::Kernel { kernel: "inversion", equation: "the densest a channel is read to, the top of every window" };
    let gain = |id, label, knob| slider(id, label, FILTRATION, Stage::Window, gains, Slider::on(knob, Gains::RANGE, Readout::Stops)).rest(Rest::Gains);
    let range = oni_settings::axis::density_axis::mosaic_range();
    vec![
        slider("flat.amount", oni_i18n::marked("Amount"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldAmount, FlatField::AMOUNT_RANGE, Readout::Percent))
            .clears(|s| s.flat_field = FlatField::default()),
        slider("flat.temperature", oni_i18n::marked("Temperature"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldTemperature, FlatField::COLOUR_RANGE, Readout::SignedPercent))
            .axis(Axis::Warmth)
            .shown(coloured),
        slider("flat.tint", oni_i18n::marked("Tint"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldTint, FlatField::COLOUR_RANGE, Readout::SignedPercent)).axis(Axis::Tint).shown(coloured),
        slider("lens.distortion", oni_i18n::marked("Distortion"), LENS, Stage::Frame, map, Slider::on(Knob::LensDistortion, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        slider("lens.red", oni_i18n::marked("Red fringe"), LENS, Stage::Frame, map, Slider::on(Knob::LensRed, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        slider("lens.blue", oni_i18n::marked("Blue fringe"), LENS, Stage::Frame, map, Slider::on(Knob::LensBlue, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        slider("lens.vignetting", oni_i18n::marked("Vignetting"), LENS, Stage::Capture, falloff, Slider::on(Knob::LensVignetting, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        // A slide moves its cast on two axes, never turned; a negative's three layers each, its ends swapped.
        gain("filtration.temperature", oni_i18n::marked("Blue ↔ Amber"), Knob::GainTemperature).shown(slide),
        gain("filtration.tint", oni_i18n::marked("Magenta ↔ Green"), Knob::GainTint).shown(slide),
        gain("filtration.red", oni_i18n::marked("Cyan ↔ Red"), Knob::Gain(Channel::Red)).shown(not_slide).turned(oni_i18n::marked("Red ↔ Cyan")),
        gain("filtration.green", oni_i18n::marked("Magenta ↔ Green"), Knob::Gain(Channel::Green)).shown(not_slide).turned(oni_i18n::marked("Green ↔ Magenta")),
        gain("filtration.blue", oni_i18n::marked("Yellow ↔ Blue"), Knob::Gain(Channel::Blue)).shown(not_slide).turned(oni_i18n::marked("Blue ↔ Yellow")),
        slider("highlights.ceiling", oni_i18n::marked("Ceiling"), HIGHLIGHTS, Stage::Window, ceiling, Slider::on(Knob::DensityCeiling, (*range.start(), *range.end()), Readout::Ceiling)),
    ]
}
