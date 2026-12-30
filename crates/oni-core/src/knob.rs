//! The scalar controls of the panes, each one value a slider or a key moves: what `Set` and
//! `Step` address, each clamped to its slider's range and reporting the field it writes.

use crate::fields::Field;
use oni_settings::axis::{density_axis, graduation};
use oni_settings::blocks::{Bloom, ChromaDenoise, Gains, Grain, Halation, PaperCorrection, Sharpen, Texture, Vignette};
use oni_settings::frame::{FlatField, Geometry};
use oni_settings::lens::LensCorrection;
use oni_settings::levels::Levels;
use oni_settings::rescue::Rescue;
use oni_settings::tone::{Print, color_density};
use oni_settings::{PipelineSettings, VirtualFilm};

/// Chroma denoise's Amount slider.
pub const CHROMA_FORCE_RANGE: (f32, f32) = (0.0, 1.0);
/// Chrome's track, `SaturationCurve.sauceRange`.
pub const SAUCE_RANGE: (f32, f32) = (0.0, 1.5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Red,
    Green,
    Blue,
}

impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Red, Channel::Green, Channel::Blue];

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    Black,
    Shadows,
    Mid,
    Highlights,
    White,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Knob {
    Gain(Channel),
    /// The gains' red against blue, half their gap, and green against their mean, the gains' own mean
    /// held: a slide's cast in two moves (owner's call).
    GainTemperature,
    GainTint,
    DensityCeiling,
    Level(Channel, Handle),
    Exposure,
    /// Colour sauce: the vivid colours laid flat on their hue's plateau; Hue bands: the neighbouring hues drawn together.
    ColourSauce,
    HueBands,
    /// Hyper-Tone: the dark places lifted and the light ones held by the density around them.
    HyperTone,
    /// Secret Sauce: the window's shares bent by a tone curve before a paper prints them.
    Shoulder,
    /// The print's saturated colours eased toward a ceiling, 0 none; its black risen and its white lowered.
    ColourCompression,
    BlackLift,
    WhiteLift,
    Contrast,
    Shadows,
    Highlights,
    BlackPoint,
    WhitePoint,
    /// A channel's own white and black points, laid on Lighting's.
    ChannelWhite(Channel),
    ChannelBlack(Channel),
    /// A channel's own mids and contrast, after Lighting's curve.
    ChannelMid(Channel),
    ChannelContrast(Channel),
    Temperature,
    Tint,
    /// Temperature and Tint read as an enlarger's C, M and Y in CC, the least at none, a channel's own band.
    Filtration(Channel),
    Density,
    Vignette,
    /// How far the vignette comes in from the corners, 1 at the centre.
    VignetteReach,
    Texture,
    SharpenAmount,
    SharpenRadius,
    SharpenHalo,
    ChromaForce,
    ChromaRadius,
    Chrome,
    Paper(Channel),
    FlatFieldAmount,
    FlatFieldTemperature,
    FlatFieldTint,
    Angle,
    GrainAmount,
    GrainSize,
    HalationAmount,
    HalationSize,
    /// How much of the laboratory's recipe is laid, where the photo has one.
    Rescue,
    /// A film's own blur, its deviation on the film.
    Bloom,
    /// A digital photo's lens corrections, each a share of its slider.
    LensDistortion,
    LensRed,
    LensBlue,
    LensVignetting,
    /// A channel's window stretched from its black: its span's share under the roll reference's, so the black the pick
    /// anchored stays and the white comes in (positive) or goes out (negative).
    Stretch(Channel),
    /// The stops of light a digital photo's virtual film takes over its scene's own.
    FilmExposure,
}

impl Knob {
    /// The field a write of this knob moves.
    pub fn field(self) -> Field {
        match self {
            Knob::Gain(_) | Knob::GainTemperature | Knob::GainTint => Field::Gains,
            Knob::DensityCeiling => Field::DensityCeiling,
            Knob::Level(..) | Knob::Stretch(_) => Field::Levels,
            Knob::Exposure
            | Knob::ColourSauce
            | Knob::HueBands
            | Knob::HyperTone
            | Knob::Shoulder
            | Knob::ColourCompression
            | Knob::BlackLift
            | Knob::WhiteLift
            | Knob::Contrast
            | Knob::Shadows
            | Knob::Highlights
            | Knob::BlackPoint
            | Knob::WhitePoint
            | Knob::ChannelWhite(_)
            | Knob::ChannelBlack(_)
            | Knob::ChannelMid(_)
            | Knob::ChannelContrast(_)
            | Knob::Temperature
            | Knob::Tint
            | Knob::Filtration(_) => Field::Print,
            Knob::Density => Field::Density,
            Knob::Vignette | Knob::VignetteReach => Field::Vignette,
            Knob::Texture => Field::Texture,
            Knob::SharpenAmount | Knob::SharpenRadius | Knob::SharpenHalo => Field::Sharpen,
            Knob::ChromaForce | Knob::ChromaRadius => Field::Chroma,
            Knob::Chrome => Field::SecretSauce,
            Knob::Paper(_) => Field::PaperCorrection,
            Knob::FlatFieldAmount | Knob::FlatFieldTemperature | Knob::FlatFieldTint => Field::FlatField,
            Knob::Angle => Field::Geometry,
            Knob::GrainAmount | Knob::GrainSize => Field::Grain,
            Knob::HalationAmount | Knob::HalationSize => Field::Halation,
            Knob::Rescue => Field::Rescue,
            Knob::Bloom => Field::Bloom,
            Knob::LensDistortion | Knob::LensRed | Knob::LensBlue | Knob::LensVignetting => Field::LensCorrection,
            Knob::FilmExposure => Field::VirtualFilm,
        }
    }

    /// The slider's range on these settings; the levels' handles keep their own order instead.
    pub fn range(self, s: &PipelineSettings) -> Option<(f32, f32)> {
        Some(match self {
            Knob::Gain(_) | Knob::GainTemperature | Knob::GainTint => Gains::RANGE,
            Knob::DensityCeiling => {
                let r = density_axis::range_for(s.decoded_from_mosaic, s.mode);
                (*r.start(), *r.end())
            }
            Knob::Level(_, Handle::Mid) => Levels::MID_RANGE,
            Knob::Level(_, Handle::Shadows) => Levels::SHADOW_RANGE,
            Knob::Level(_, Handle::Highlights) => Levels::HIGHLIGHT_RANGE,
            Knob::Level(..) => return None,
            Knob::Stretch(_) => STRETCH_RANGE,
            Knob::Exposure => Print::EXPOSURE_RANGE,
            Knob::ColourSauce => Print::COLOUR_SAUCE_RANGE,
            Knob::HueBands => Print::HUE_BANDS_RANGE,
            Knob::HyperTone => Print::HYPER_TONE_RANGE,
            Knob::Shoulder => Print::SHOULDER_RANGE,
            Knob::ColourCompression => Print::COMPRESSION_RANGE,
            Knob::BlackLift => Print::BLACK_LIFT_RANGE,
            Knob::WhiteLift => Print::WHITE_LIFT_RANGE,
            Knob::Contrast => Print::CONTRAST_RANGE,
            Knob::Shadows | Knob::Highlights => Print::QUARTER_RANGE,
            Knob::BlackPoint | Knob::WhitePoint => Print::POINT_RANGE,
            Knob::ChannelWhite(_) => Print::CHANNEL_WHITE_RANGE,
            Knob::ChannelBlack(_) => Print::CHANNEL_BLACK_RANGE,
            Knob::ChannelMid(_) => Print::ZONE_RANGE,
            Knob::ChannelContrast(_) => Print::CHANNEL_CONTRAST_RANGE,
            Knob::Temperature => Print::TEMPERATURE_RANGE,
            Knob::Tint => Print::TINT_RANGE,
            Knob::Filtration(_) => Print::FILTER_RANGE,
            Knob::Density => color_density::RANGE,
            Knob::Vignette => Vignette::RANGE,
            Knob::VignetteReach => Vignette::REACH_RANGE,
            Knob::Texture => Texture::RANGE,
            Knob::SharpenAmount => Sharpen::AMOUNT_RANGE,
            Knob::SharpenRadius => Sharpen::radius_range(),
            Knob::SharpenHalo => Sharpen::HALO_RANGE,
            Knob::ChromaForce => CHROMA_FORCE_RANGE,
            Knob::ChromaRadius => ChromaDenoise::RADIUS_RANGE,
            Knob::Chrome => SAUCE_RANGE,
            Knob::Paper(_) => PaperCorrection::RANGE,
            Knob::FlatFieldAmount => FlatField::AMOUNT_RANGE,
            Knob::FlatFieldTemperature | Knob::FlatFieldTint => FlatField::COLOUR_RANGE,
            Knob::Angle => Geometry::ANGLE_RANGE,
            Knob::GrainAmount => Grain::AMOUNT_RANGE,
            Knob::GrainSize => Grain::SIZE_RANGE,
            Knob::HalationAmount => Halation::AMOUNT_RANGE,
            Knob::HalationSize => Halation::SIZE_RANGE,
            Knob::Rescue => Rescue::RANGE,
            Knob::Bloom => Bloom::RANGE,
            Knob::LensDistortion | Knob::LensRed | Knob::LensBlue | Knob::LensVignetting => LensCorrection::RANGE,
            Knob::FilmExposure => VirtualFilm::EXPOSURE_RANGE,
        })
    }

    pub fn get(self, s: &PipelineSettings) -> f32 {
        let p = &s.print;
        match self {
            Knob::Gain(c) => s.gains.stops[c.index()],
            Knob::GainTemperature => gain_temperature(s.gains.stops),
            Knob::GainTint => gain_tint(s.gains.stops),
            Knob::DensityCeiling => s.density_ceiling,
            Knob::Level(c, h) => handle(levels(s, c), h),
            Knob::Stretch(c) => stretch(s, c),
            Knob::Exposure => p.exposure,
            Knob::ColourSauce => s.colour_sauce(),
            Knob::HueBands => s.hue_bands(),
            Knob::HyperTone => s.hyper_tone(),
            Knob::Shoulder => p.shoulder,
            Knob::ColourCompression => s.colour_compression(),
            Knob::BlackLift => s.lifts().0,
            Knob::WhiteLift => s.lifts().1,
            Knob::Contrast => p.contrast,
            Knob::Shadows => p.shadows,
            Knob::Highlights => p.highlights,
            Knob::BlackPoint => p.black_point,
            Knob::WhitePoint => p.white_point,
            Knob::ChannelWhite(c) => p.channel_white[c.index()],
            Knob::ChannelBlack(c) => p.channel_black[c.index()],
            Knob::ChannelMid(c) => p.channel_mid[c.index()],
            Knob::ChannelContrast(c) => p.channel_contrast[c.index()],
            Knob::Temperature => p.red.exposure - p.blue.exposure,
            Knob::Tint => (p.red.exposure + p.blue.exposure) / 2.0 - p.green.exposure,
            Knob::Filtration(c) => p.filters()[c.index()],
            Knob::Density => s.density,
            Knob::Vignette => s.vignette.stops,
            Knob::VignetteReach => s.vignette.reach,
            Knob::Texture => s.texture.amount,
            Knob::SharpenAmount => s.sharpen.amount,
            Knob::SharpenRadius => s.sharpen.radius,
            Knob::SharpenHalo => s.sharpen.halo,
            Knob::ChromaForce => s.chroma.force,
            Knob::ChromaRadius => s.chroma.radius,
            Knob::Chrome => s.secret_sauce,
            Knob::Paper(c) => s.paper_correction.stops[c.index()],
            Knob::FlatFieldAmount => s.flat_field.amount,
            Knob::FlatFieldTemperature => s.flat_field.temperature,
            Knob::FlatFieldTint => s.flat_field.tint,
            Knob::Angle => s.geometry.angle,
            Knob::GrainAmount => s.grain.amount,
            Knob::GrainSize => s.grain.size,
            Knob::HalationAmount => s.halation.amount,
            Knob::HalationSize => s.halation.size,
            // A recipe comes whole, so that is its rest.
            Knob::Rescue => s.rescue.map_or(Rescue::RANGE.1, |r| r.amount),
            Knob::Bloom => s.bloom.size,
            Knob::LensDistortion => s.lens_correction.distortion,
            Knob::LensRed => s.lens_correction.red,
            Knob::LensBlue => s.lens_correction.blue,
            Knob::LensVignetting => s.lens_correction.vignetting,
            Knob::FilmExposure => s.film().map_or(0.0, |f| f.exposure),
        }
    }

    /// The settings with this knob at `value`, clamped to its range, in one write.
    pub fn set(self, s: &PipelineSettings, value: f32) -> PipelineSettings {
        if !value.is_finite() {
            return s.clone();
        }
        let v = self.range(s).map_or(value, |(lo, hi)| value.clamp(lo, hi));
        let mut out = s.clone();
        match self {
            Knob::Gain(c) => out.gains.stops[c.index()] = v,
            Knob::GainTemperature => shift_gains(&mut out.gains, GAIN_TEMPERATURE_AXIS, v - Knob::GainTemperature.get(s)),
            Knob::GainTint => shift_gains(&mut out.gains, GAIN_TINT_AXIS, v - Knob::GainTint.get(s)),
            Knob::DensityCeiling => out.density_ceiling = v,
            Knob::Level(c, h) => set_handle(levels_mut(&mut out, c), h, v),
            Knob::Stretch(c) => {
                if let Some(span) = reference_span(s, c) {
                    let window = levels_mut(&mut out, c);
                    window.set_white(window.black + span / (1.0 + v));
                }
            }
            Knob::Exposure => out.print.exposure = v,
            Knob::ColourSauce => out.print.colour_sauce = Some(v),
            Knob::HueBands => out.print.hue_bands = Some(v),
            Knob::HyperTone => out.print.hyper_tone = Some(v),
            Knob::Shoulder => out.print.shoulder = v,
            Knob::ColourCompression => out.print.colour_compression = Some(v),
            Knob::BlackLift => out.print.black_lift = v,
            Knob::WhiteLift => out.print.white_lift = v,
            Knob::Contrast => out.print.contrast = v,
            Knob::Shadows => out.print.shadows = v,
            Knob::Highlights => out.print.highlights = v,
            Knob::BlackPoint => out.print.black_point = v,
            Knob::WhitePoint => out.print.white_point = v,
            Knob::ChannelWhite(c) => out.print.channel_white[c.index()] = v,
            Knob::ChannelBlack(c) => out.print.channel_black[c.index()] = v,
            Knob::ChannelMid(c) => out.print.channel_mid[c.index()] = v,
            Knob::ChannelContrast(c) => out.print.channel_contrast[c.index()] = v,
            // Each moves the filters along its own axis, so the other reads what it read.
            Knob::Temperature => {
                let by = v - Knob::Temperature.get(s);
                shift_filters(&mut out.print, Print::TEMPERATURE_AXIS, by);
            }
            Knob::Tint => {
                let by = v - Knob::Tint.get(s);
                shift_filters(&mut out.print, Print::TINT_AXIS, by);
            }
            // One band's filter alone, in stops of its light: the three moved together move the photograph's light.
            Knob::Filtration(c) => {
                let mut f = out.print.filters();
                f[c.index()] = v;
                out.print.set_filters(f);
            }
            Knob::Density => out.density = v,
            Knob::Vignette => out.vignette.stops = v,
            Knob::VignetteReach => out.vignette.reach = v,
            Knob::Texture => out.texture.amount = v,
            Knob::SharpenAmount => out.sharpen.amount = v,
            Knob::SharpenRadius => out.sharpen.radius = v,
            Knob::SharpenHalo => out.sharpen.halo = v,
            Knob::ChromaForce => out.chroma.force = v,
            Knob::ChromaRadius => out.chroma.radius = v,
            Knob::Chrome => out.secret_sauce = v,
            Knob::Paper(c) => out.paper_correction.stops[c.index()] = v,
            Knob::FlatFieldAmount => out.flat_field.amount = v,
            Knob::FlatFieldTemperature => out.flat_field.temperature = v,
            Knob::FlatFieldTint => out.flat_field.tint = v,
            Knob::Angle => out.geometry.angle = v,
            Knob::GrainAmount => out.grain.amount = v,
            Knob::GrainSize => out.grain.size = v,
            Knob::HalationAmount => out.halation.amount = v,
            Knob::HalationSize => out.halation.size = v,
            Knob::Rescue => out.rescue = s.rescue.map(|r| Rescue { amount: v, ..r }),
            Knob::Bloom => out.bloom.size = v,
            Knob::LensDistortion => out.lens_correction.distortion = v,
            Knob::LensRed => out.lens_correction.red = v,
            Knob::LensBlue => out.lens_correction.blue = v,
            Knob::LensVignetting => out.lens_correction.vignetting = v,
            Knob::FilmExposure => {
                if let Some(f) = s.film() {
                    out.virtual_film = Some(VirtualFilm { exposure: v, ..f });
                }
            }
        }
        // A hand that moves the filters takes the balance from the Auto choice that laid them.
        if out.print.filters() != s.print.filters() {
            out.balance_mode = None;
        }
        out
    }
}

fn shift_filters(p: &mut Print, axis: [f32; 3], by: f32) {
    let f = p.filters();
    p.set_filters([f[0] + by * axis[0], f[1] + by * axis[1], f[2] + by * axis[2]]);
}

/// What the stretch's slider spans: from the span halved to the span doubled.
pub const STRETCH_RANGE: (f32, f32) = (-0.5, 1.0);

/// The span, in density, the roll's reference lays on `c`; none on a photo standing on no roll.
fn reference_span(s: &PipelineSettings, c: Channel) -> Option<f32> {
    let r = s.roll_reference.as_ref()?;
    Some((r.white[c.index()] - r.black[c.index()]) * graduation::span())
}

/// How much narrower `c`'s window is than its reference's, 0 where they match.
fn stretch(s: &PipelineSettings, c: Channel) -> f32 {
    let (Some(span), now) = (reference_span(s, c), levels(s, c)) else { return 0.0 };
    let now = now.white - now.black;
    if now > Levels::EPSILON { span / now - 1.0 } else { 0.0 }
}

mod gains;
mod window;

pub(crate) use gains::{gain_temperature, gain_tint};
use gains::{GAIN_TEMPERATURE_AXIS, GAIN_TINT_AXIS, shift_gains};
use window::{handle, levels, levels_mut, set_handle};

#[cfg(test)]
mod tests;
