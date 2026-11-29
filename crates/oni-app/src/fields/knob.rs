//! Each panel field's store knob: the one value of the settings its slider reads and moves, and the value its paper
//! marks on its track.

use super::Field;
use oni_core::knob::{Channel, Knob};

impl Field {
    /// The store's knob this slider moves.
    pub fn knob(self) -> Knob {
        match self {
            Field::Temperature => Knob::Temperature,
            Field::Tint => Knob::Tint,
            Field::ColorDensity => Knob::Density,
            Field::Exposure => Knob::Exposure,
            Field::Highlights => Knob::Highlights,
            Field::Shadows => Knob::Shadows,
            Field::WhitePoint => Knob::WhitePoint,
            Field::BlackPoint => Knob::BlackPoint,
            Field::Contrast => Knob::Contrast,
            Field::Vignette => Knob::Vignette,
            Field::Chrome => Knob::Chrome,
            Field::DensityCeiling => Knob::DensityCeiling,
            Field::Angle => Knob::Angle,
            Field::SharpenAmount => Knob::SharpenAmount,
            Field::SharpenRadius => Knob::SharpenRadius,
            Field::SharpenHalo => Knob::SharpenHalo,
            Field::ChromaAmount => Knob::ChromaForce,
            Field::ChromaRadius => Knob::ChromaRadius,
            Field::Texture => Knob::Texture,
            Field::PaperRed => Knob::Paper(Channel::Red),
            Field::PaperGreen => Knob::Paper(Channel::Green),
            Field::PaperBlue => Knob::Paper(Channel::Blue),
            Field::GainRed => Knob::Gain(Channel::Red),
            Field::GainGreen => Knob::Gain(Channel::Green),
            Field::GainBlue => Knob::Gain(Channel::Blue),
            Field::FlatAmount => Knob::FlatFieldAmount,
            Field::FlatTemperature => Knob::FlatFieldTemperature,
            Field::FlatTint => Knob::FlatFieldTint,
            Field::GainTemperature => Knob::GainTemperature,
            Field::GainTint => Knob::GainTint,
            Field::RedWhitePoint => Knob::ChannelWhite(Channel::Red),
            Field::GreenWhitePoint => Knob::ChannelWhite(Channel::Green),
            Field::BlueWhitePoint => Knob::ChannelWhite(Channel::Blue),
            Field::RedBlackPoint => Knob::ChannelBlack(Channel::Red),
            Field::GreenBlackPoint => Knob::ChannelBlack(Channel::Green),
            Field::BlueBlackPoint => Knob::ChannelBlack(Channel::Blue),
            Field::GrainAmount => Knob::GrainAmount,
            Field::GrainSize => Knob::GrainSize,
            Field::HalationAmount => Knob::HalationAmount,
            Field::HalationSize => Knob::HalationSize,
            Field::Distortion => Knob::LensDistortion,
            Field::FringeRed => Knob::LensRed,
            Field::FringeBlue => Knob::LensBlue,
            Field::LensVignetting => Knob::LensVignetting,
            Field::Bloom => Knob::Bloom,
            Field::FilmExposure => Knob::FilmExposure,
            Field::Brightness => Knob::Brightness,
            Field::Shoulder => Knob::Shoulder,
            Field::ColourCompression => Knob::ColourCompression,
            Field::BlackLift => Knob::BlackLift,
            Field::WhiteLift => Knob::WhiteLift,
            Field::Cyan => Knob::Filtration(Channel::Red),
            Field::Magenta => Knob::Filtration(Channel::Green),
            Field::Yellow => Knob::Filtration(Channel::Blue),
            Field::RedMid => Knob::ChannelMid(Channel::Red),
            Field::GreenMid => Knob::ChannelMid(Channel::Green),
            Field::BlueMid => Knob::ChannelMid(Channel::Blue),
            Field::RedContrast => Knob::ChannelContrast(Channel::Red),
            Field::GreenContrast => Knob::ChannelContrast(Channel::Green),
            Field::BlueContrast => Knob::ChannelContrast(Channel::Blue),
        }
    }

    /// The value its paper marks on this field's track, which a drag holds on as on rest: its own black and white.
    pub fn mark(self, settings: &oni_settings::PipelineSettings) -> Option<f32> {
        let own = settings.paper().and_then(|p| p.rests()).map(|r| r.lifts())?;
        // A paper resting on none, as ONI's tones, marks nothing beside the rail's own rest.
        match self {
            Field::BlackLift => Some(own.0),
            Field::WhiteLift => Some(own.1),
            _ => None,
        }
        .filter(|v| v.abs() > 1e-6)
    }
}
