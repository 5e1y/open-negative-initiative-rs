//! The Roll tab: what evens the capture and reads each channel's window.

use super::*;
use oni_core::knob::Channel;
use oni_settings::blocks::Gains;
use oni_settings::frame::{FlatField, FlatFieldMask};
use oni_settings::lens::LensCorrection;
use oni_settings::SourceEncoding;

const FLAT: (Tab, &str) = (Tab::Roll, "Flat-Field");
const LENS: (Tab, &str) = (Tab::Roll, "Lens Corrections");
const HIGHLIGHTS: (Tab, &str) = (Tab::Roll, "Highlight Detail");
const MATRIX: (Tab, &str) = (Tab::Roll, oni_i18n::marked("Camera Matrix"));
const PROFILE: (Tab, &str) = (Tab::Roll, oni_i18n::marked("Scan Profile"));
pub const LEVELS: &str = oni_i18n::marked("Per-Channel Levels");
pub const FILTRATION: &str = oni_i18n::marked("Filtration");
pub const STRETCH: &str = oni_i18n::marked("Stretch");

pub(super) fn all() -> Vec<Param> {
    let flat = Formula::Textures { kernel: "flat_field", textures: "the light's falloff divided out through its mask, by its amount, warmed and tinted" };
    let map = Formula::Kernel { kernel: "warp", equation: "the lens's radial map, each channel's by its share" };
    let falloff = Formula::Kernel { kernel: "vignette", equation: "the lens's falloff lifted by its share" };
    let encoding = Formula::Decode { reads: "a file naming no colour profile read as sRGB, as linear light or as Display P3" };
    let matrix = Formula::Kernel { kernel: "color_matrix", equation: "the camera's own channels carried into the working space through LibRaw's matrix" };
    let gains = Formula::Kernel { kernel: "stage47", equation: "each channel's light × 2^EV before its window is read" };
    let levels = Formula::Kernel { kernel: "negative", equation: "each channel's own window, its black and white, then its shadows, mids and highlights on its tone share" };
    let ceiling = Formula::Kernel { kernel: "inversion", equation: "the densest a channel is read to, the top of every window" };
    // A channel's gain is its light in stops; a slide's two axes balance channels, their mean held, and read bare.
    let gain = |id, label, knob, fill| {
        let readout = if Quantity::of(knob) == Quantity::Light { Readout::Stops } else { Readout::SignedDecimal };
        slider(id, label, (Tab::Roll, FILTRATION), Stage::Window, gains, Slider { fill, ..Slider::on(knob, Gains::RANGE, readout) }).rest(Rest::Gains)
    };
    let fringe = |id, label, knob, c| {
        slider(id, label, LENS, Stage::Frame, map, Slider { fill: bipolar(c), ..Slider::on(knob, LensCorrection::RANGE, Readout::SignedWhole) }).shown(digital)
    };
    // A channel's window narrowed (+) or widened (−) from its anchored black: each channel's contrast on the roll's.
    let stretch = |id, label, c| {
        slider(id, label, (Tab::Roll, STRETCH), Stage::Window, levels, Slider { fill: bipolar(c), ..Slider::on(Knob::Stretch(c), oni_core::knob::STRETCH_RANGE, Readout::SignedPercent) })
            .shown(stretched)
    };
    let range = oni_settings::axis::density_axis::mosaic_range();
    vec![
        slider("flat.amount", oni_i18n::marked("Amount"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldAmount, FlatField::AMOUNT_RANGE, Readout::Percent))
            .clears(|s| s.flat_field = FlatField::default())
            .shown(scanned)
            .idle_because(unmasked, no_flat),
        slider("flat.temperature", oni_i18n::marked("Temperature"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldTemperature, FlatField::COLOUR_RANGE, Readout::SignedPercent))
            .axis(Axis::Warmth)
            .shown(scanned_colour)
            .idle_because(unmasked, no_flat),
        slider("flat.tint", oni_i18n::marked("Tint"), FLAT, Stage::Capture, flat, Slider::on(Knob::FlatFieldTint, FlatField::COLOUR_RANGE, Readout::SignedPercent))
            .axis(Axis::Tint)
            .shown(scanned_colour)
            .idle_because(unmasked, no_flat),
        // A file naming no colour profile is read as sRGB until the hand names the encoding its scanner wrote.
        choice("scan.encoding", oni_i18n::marked("Read as"), PROFILE, Stage::Decode, encoding, encodings()).shown(undeclared).clears(|s| s.source_encoding = None),
        // On, LibRaw's matrix carries the camera's colours into ONI's; a film's RAW rests off it, a digital photo's on it.
        switch("camera.matrix", oni_i18n::marked("Camera colour matrix"), MATRIX, Stage::Decode, matrix, matrix_switch()).shown(mosaic),
        slider("lens.distortion", oni_i18n::marked("Distortion"), LENS, Stage::Frame, map, Slider::on(Knob::LensDistortion, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        fringe("lens.red", oni_i18n::marked("Red fringe"), Knob::LensRed, Channel::Red),
        fringe("lens.blue", oni_i18n::marked("Blue fringe"), Knob::LensBlue, Channel::Blue),
        slider("lens.vignetting", oni_i18n::marked("Vignetting"), LENS, Stage::Capture, falloff, Slider::on(Knob::LensVignetting, LensCorrection::RANGE, Readout::SignedWhole)).shown(digital),
        // A slide moves its cast on two axes, never turned; a negative's three layers each, its ends swapped.
        gain("filtration.temperature", oni_i18n::marked("Blue ↔ Amber"), Knob::GainTemperature, Fill::Bipolar(Hue::Blue, Hue::Yellow)).shown(slide),
        gain("filtration.tint", oni_i18n::marked("Magenta ↔ Green"), Knob::GainTint, bipolar(Channel::Green)).shown(slide),
        gain("filtration.red", oni_i18n::marked("Cyan ↔ Red"), Knob::Gain(Channel::Red), bipolar(Channel::Red)).shown(not_slide).turned(oni_i18n::marked("Red ↔ Cyan")),
        gain("filtration.green", oni_i18n::marked("Magenta ↔ Green"), Knob::Gain(Channel::Green), bipolar(Channel::Green))
            .shown(not_slide)
            .turned(oni_i18n::marked("Green ↔ Magenta")),
        gain("filtration.blue", oni_i18n::marked("Yellow ↔ Blue"), Knob::Gain(Channel::Blue), bipolar(Channel::Blue)).shown(not_slide).turned(oni_i18n::marked("Blue ↔ Yellow")),
        stretch("stretch.red", oni_i18n::marked("Red"), Channel::Red),
        stretch("stretch.green", oni_i18n::marked("Green"), Channel::Green),
        stretch("stretch.blue", oni_i18n::marked("Blue"), Channel::Blue),
        drawn("levels.window", (Tab::Roll, LEVELS), Stage::Window, levels, Drawn { drawing: Drawing::Window, counts: Some(Stage::Window), moved: |s| crate::levels::marked(s).contains(&true) }, |s| {
            *s = crate::levels::rest(s)
        }),
        slider("highlights.ceiling", oni_i18n::marked("Ceiling"), HIGHLIGHTS, Stage::Window, ceiling, Slider::on(Knob::DensityCeiling, (*range.start(), *range.end()), Readout::Ceiling)),
    ]
}

/// A colour negative standing on a roll's reference, whose spans the stretch moves.
fn stretched(s: &PipelineSettings, _: Prefs) -> bool {
    s.roll_reference.is_some() && !s.mode.is_slide() && !s.is_monochrome()
}

fn matrix_switch() -> Switch {
    Switch {
        on: |s| !s.camera_channels,
        set: |s, on| PipelineSettings { camera_channels: !on, ..s.clone() },
        rest: |s| !PipelineSettings::rests_in_channels(s.mode, s.decoded_from_mosaic),
    }
}

/// The encodings a file naming no colour profile is read in, sRGB keyed none as it lays nothing; a grey file has no
/// primaries to read as Display P3.
fn encodings() -> Choice {
    const KEYED: [(SourceEncoding, &str, &str); 3] = [
        (SourceEncoding::Srgb, "srgb", oni_i18n::marked("sRGB")),
        (SourceEncoding::Linear, "linear", oni_i18n::marked("Linear")),
        (SourceEncoding::DisplayP3, "displayP3", oni_i18n::marked("Display P3")),
    ];
    Choice {
        options: |_, prefs| {
            let shown = if prefs.undeclared == Some(true) { 2 } else { 3 };
            KEYED[..shown].iter().map(|(e, key, name)| Entry { key: (*e != SourceEncoding::Srgb).then_some(*key), name, group: "" }).collect()
        },
        chosen: |s| s.source_encoding.and_then(|e| KEYED.iter().find(|k| k.0 == e)).filter(|k| k.0 != SourceEncoding::Srgb).map(|k| k.1),
        choose: |s, key| PipelineSettings { source_encoding: key.and_then(|key| KEYED.iter().find(|k| k.1 == key)).map(|k| k.0), ..s.clone() },
    }
}

/// A file naming no colour profile, which its decode found.
fn undeclared(_: &PipelineSettings, prefs: Prefs) -> bool {
    prefs.undeclared.is_some()
}

/// A photo scanned off film, whose copy stand's light a flat-field evens: a digital photo was shot on none.
fn scanned(s: &PipelineSettings, _: Prefs) -> bool {
    !s.mode.is_digital()
}

fn scanned_colour(s: &PipelineSettings, prefs: Prefs) -> bool {
    scanned(s, prefs) && coloured(s, prefs)
}

/// No mask laid, the switch off or one yet to choose: the flat-field's sliders would move nothing.
/// Why the flat-field's sliders wait: a flat-field taken brings them in.
fn no_flat(_: &PipelineSettings) -> Option<Why> {
    Some(Why { said: oni_i18n::marked("Available with a flat-field"), unlocks: Some(Unlock::FlatField) })
}

fn unmasked(s: &PipelineSettings) -> bool {
    let flat = &s.flat_field;
    flat.mask == FlatFieldMask::None || (flat.mask == FlatFieldMask::Custom && flat.custom.is_none())
}

/// A photo decoded from a mosaic, the only one a camera's matrix reads.
fn mosaic(s: &PipelineSettings, _: Prefs) -> bool {
    s.decoded_from_mosaic
}
