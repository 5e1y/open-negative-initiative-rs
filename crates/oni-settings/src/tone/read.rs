//! Lighting's readers: tolerant of absent keys and of values past their tracks.

use super::{Print, Tone, V3};
use crate::tolerant;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

impl<'de> Deserialize<'de> for Tone {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = tolerant::object(Value::deserialize(d)?, "Tone")?;
        let f = |key: &str| -> Result<f32, D::Error> { Ok(tolerant::opt::<f32, D::Error>(&map, key)?.unwrap_or(0.0)) };
        Ok(Tone {
            exposure: f("exposure")?,
            contrast: f("contrast")?,
            blacks: f("blacks")?,
            shadows: f("shadows")?,
            highlights: f("highlights")?,
            whites: f("whites")?,
            mids: f("mids")?,
        })
    }
}

/// Tolerant of absent keys; a contrast or black past the widest track lands on its stop, a channel
/// keeps its exposure alone.
impl<'de> Deserialize<'de> for Print {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = tolerant::object(Value::deserialize(d)?, "Print")?;
        let f = |key: &str, default: f32| -> Result<f32, D::Error> {
            Ok(tolerant::opt::<f32, D::Error>(&map, key)?.unwrap_or(default))
        };
        let t = |key: &str| -> Result<Option<Tone>, D::Error> { tolerant::opt::<Tone, D::Error>(&map, key) };
        let channels = |key: &str, (low, high): (f32, f32)| -> Result<V3, D::Error> {
            Ok(tolerant::opt::<V3, D::Error>(&map, key)?.unwrap_or_default().map(|p| p.clamp(low, high)))
        };
        let filter = |tone: Tone| Tone::exposure(tone.exposure.clamp(Print::FILTER_RANGE.0, Print::FILTER_RANGE.1));
        Ok(Print {
            exposure: f("exposure", 0.0)?,
            contrast: f("contrast", 0.0)?
                .clamp(Print::MONOCHROME_CONTRAST_RANGE.0, Print::MONOCHROME_CONTRAST_RANGE.1),
            shadows: f("shadows", 0.0)?,
            highlights: f("highlights", 0.0)?,
            red: filter(t("red")?.unwrap_or_default()),
            green: filter(t("green")?.unwrap_or_default()),
            blue: filter(t("blue")?.unwrap_or_default()),
            black_point: f("blackPoint", Print::RESTING_BLACK_POINT)?
                .clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1),
            white_point: f("whitePoint", 0.0)?,
            channel_white: channels("channelWhite", Print::CHANNEL_WHITE_RANGE)?,
            channel_black: channels("channelBlack", Print::CHANNEL_BLACK_RANGE)?,
            channel_mid: channels("channelMid", Print::ZONE_RANGE)?,
            channel_contrast: channels("channelContrast", Print::CONTRAST_RANGE)?,
            colour_compensation: tolerant::opt::<bool, D::Error>(&map, "colourCompensation")?.unwrap_or(true),
            brightness: f("brightness", 0.0)?.clamp(Print::BRIGHTNESS_RANGE.0, Print::BRIGHTNESS_RANGE.1),
            shoulder: on_rail(&map, "shoulder", Print::SHOULDER_RANGE)?.unwrap_or(0.0),
            colour_compression: on_rail(&map, "colourCompression", Print::COMPRESSION_RANGE)?,
            black_lift: on_rail(&map, "blackLift", Print::BLACK_LIFT_RANGE)?.unwrap_or(0.0),
            white_lift: on_rail(&map, "whiteLift", Print::WHITE_LIFT_RANGE)?.unwrap_or(0.0),
            projected_blacks: tolerant::opt::<bool, D::Error>(&map, "projectedBlacks")?.unwrap_or(false),
            bypassed: false,
        })
    }
}

/// A value stored on a rail, kept within it; none where none is stored or it is not a number.
fn on_rail<E: serde::de::Error>(map: &serde_json::Map<String, Value>, key: &str, (low, high): (f32, f32)) -> Result<Option<f32>, E> {
    Ok(tolerant::opt::<f32, E>(map, key)?.filter(|v| v.is_finite()).map(|v| v.clamp(low, high)))
}
