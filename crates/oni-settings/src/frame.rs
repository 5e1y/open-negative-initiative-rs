//! What belongs to the frame itself: its framing, the rig's flat-field, its dust corrections, a
//! contact sheet's grid, the three passes of a narrowband capture, the roll's measured window.

use crate::cg::{Point, Rect, Size};
use crate::id::Id;
use crate::tolerant;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AspectRatio {
    #[serde(rename = "3:2")]
    ThreeTwo,
    #[serde(rename = "4:3")]
    FourThree,
    #[serde(rename = "1:1")]
    Square,
    #[serde(rename = "6:7")]
    SixSeven,
    #[serde(rename = "5:4")]
    FiveFour,
}

impl AspectRatio {
    pub fn value(self) -> f64 {
        match self {
            Self::ThreeTwo => 3.0 / 2.0,
            Self::FourThree => 4.0 / 3.0,
            Self::Square => 1.0,
            Self::SixSeven => 6.0 / 7.0,
            Self::FiveFour => 5.0 / 4.0,
        }
    }
}

/// Stage 0: straightening and cropping, in fractions of the upright oriented box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Geometry {
    #[serde(rename = "quarterTurns")]
    pub quarter_turns: i64,
    pub angle: f32,
    pub crop: Rect,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub ratio: Option<AspectRatio>,
    pub portrait: bool,
    pub mirrored: bool,
    #[serde(rename = "mirroredVertically")]
    pub mirrored_vertically: bool,
    /// Where the balance and the input histogram read; `None` follows the crop.
    #[serde(rename = "measureWindow", skip_serializing_if = "Option::is_none", default)]
    pub measure_window: Option<Rect>,
    /// A display flag for the length of a crop gesture, never serialised.
    #[serde(skip)]
    pub crop_bypassed: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            quarter_turns: 0,
            angle: 0.0,
            crop: Rect::UNIT,
            ratio: None,
            portrait: false,
            mirrored: false,
            mirrored_vertically: false,
            measure_window: None,
            crop_bypassed: false,
        }
    }
}

impl Geometry {
    pub const ANGLE_RANGE: (f32, f32) = (-45.0, 45.0);

    pub fn is_neutral(&self) -> bool {
        self.angle == 0.0
            && self.quarter_turns == 0
            && !self.mirrored
            && !self.mirrored_vertically
            && self.crop == Rect::UNIT
    }

    /// The reset keeps the measurement window, which no crop gesture moves.
    pub fn reset_keeping(current: &Geometry) -> Geometry {
        Geometry { measure_window: current.measure_window, ..Geometry::default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FlatFieldMask {
    #[default]
    #[serde(rename = "None")]
    None,
    #[serde(rename = "Valoi Easy35 V1")]
    ValoiEasy35V1,
    #[serde(rename = "Custom")]
    Custom,
}

/// Divides the frame by the light the panel put on it, before stage 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlatField {
    pub mask: FlatFieldMask,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub custom: Option<String>,
    pub amount: f32,
    pub temperature: f32,
    pub tint: f32,
    /// The mask the switch lays again, kept while it is off.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub kept: Option<FlatFieldMask>,
}

impl Default for FlatField {
    fn default() -> Self {
        FlatField { mask: FlatFieldMask::None, custom: None, amount: 1.0, temperature: 0.0, tint: 0.0, kept: None }
    }
}

impl FlatField {
    pub const COLOUR_RANGE: (f32, f32) = (-1.0, 1.0);
    pub const AMOUNT_RANGE: (f32, f32) = (0.0, 1.0);

    pub fn is_neutral(&self) -> bool {
        self.mask == FlatFieldMask::None
            || self.amount <= 0.0
            || (self.mask == FlatFieldMask::Custom && self.custom.is_none())
    }
}

mod parts;
#[cfg(test)]
mod tests;

/// A painted dust or scratch stroke, in fractions of the scan before stage 0 (no turn, mirror, angle
/// or crop), origin top-left, so it stays on its speck whatever the framing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Correction {
    pub id: Id,
    pub stroke: Vec<Point>,
    /// The brush width at the time of the stroke, in full-resolution pixels.
    pub radius: f64,
    /// The gesture that laid it with others, a long stroke or a reading's removal: each one's patch is searched
    /// with the others' dust left out. None when laid alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gesture: Option<Id>,
}

impl Correction {
    pub const DEFAULT_RADIUS: f64 = 12.0;
    pub const RADIUS_RANGE: (f64, f64) = (4.0, 120.0);

    pub fn new(stroke: Vec<Point>) -> Self {
        Correction { id: Id::new(), stroke, radius: Self::DEFAULT_RADIUS, gesture: None }
    }
}

/// Every key may be absent: a missing id is a fresh one, a missing radius the default brush, a missing gesture none.
impl<'de> Deserialize<'de> for Correction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = tolerant::object(Value::deserialize(d)?, "Correction")?;
        Ok(Correction {
            id: tolerant::opt::<Id, D::Error>(&map, "id")?.unwrap_or_default(),
            stroke: tolerant::opt::<Vec<Point>, D::Error>(&map, "stroke")?.unwrap_or_default(),
            radius: tolerant::opt::<f64, D::Error>(&map, "radius")?.unwrap_or(Self::DEFAULT_RADIUS),
            gesture: tolerant::opt::<Id, D::Error>(&map, "gesture")?,
        })
    }
}

/// A contact sheet's grid: where its frames lie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContactSheetGrid {
    pub columns: i64,
    pub rows: i64,
    pub frames: i64,
    pub tile: Size,
    pub margin: f64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub windows: Option<Vec<Rect>>,
}

/// A pass's magnification and turn about the frame's centre, then its offset in frame widths.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Fit {
    pub scale: f64,
    pub rotation: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Default for Fit {
    fn default() -> Self {
        Fit { scale: 1.0, rotation: 0.0, dx: 0.0, dy: 0.0 }
    }
}

impl<'de> Deserialize<'de> for Fit {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = tolerant::object(Value::deserialize(d)?, "Fit")?;
        let f = |key: &str, default: f64| -> Result<f64, D::Error> {
            Ok(tolerant::opt::<f64, D::Error>(&map, key)?.unwrap_or(default))
        };
        Ok(Fit { scale: f("scale", 1.0)?, rotation: f("rotation", 0.0)?, dx: f("dx", 0.0)?, dy: f("dy", 0.0)? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Registration {
    pub red: Fit,
    pub blue: Fit,
}

/// A frame exposed three times under narrowband light, one file per pass; the lead names the three.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RgbPasses {
    pub red: String,
    pub green: String,
    pub blue: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub registration: Option<Registration>,
}

impl RgbPasses {
    pub fn name(&self, channel: Channel) -> &str {
        match channel {
            Channel::Red => &self.red,
            Channel::Green => &self.green,
            Channel::Blue => &self.blue,
        }
    }
}

/// A pass's band, red, green then blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Red,
    Green,
    Blue,
}

impl Channel {

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn letter(self) -> &'static str {
        ["R", "G", "B"][self.index()]
    }
}

/// The order a rig takes its three exposures in: read off the first triplet on a click, moved by the hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PassOrder {
    Bgr,
    Brg,
    Gbr,
    Grb,
    Rbg,
    Rgb,
}

impl PassOrder {
    pub const ALL: [PassOrder; 6] = [PassOrder::Bgr, PassOrder::Brg, PassOrder::Gbr, PassOrder::Grb, PassOrder::Rbg, PassOrder::Rgb];

    /// The bands in capture order.
    pub fn channels(self) -> [Channel; 3] {
        use Channel::{Blue as B, Green as G, Red as R};
        match self {
            PassOrder::Bgr => [B, G, R],
            PassOrder::Brg => [B, R, G],
            PassOrder::Gbr => [G, B, R],
            PassOrder::Grb => [G, R, B],
            PassOrder::Rbg => [R, B, G],
            PassOrder::Rgb => [R, G, B],
        }
    }

    /// `label`: the letters spaced, "B G R".
    pub fn label(self) -> String {
        self.channels().map(Channel::letter).join(" ")
    }

    /// `init?(fitting:)`: the order whose bands carry most of each file's own light, the shares in
    /// capture order; under narrowband light a pass's band holds most of its signal.
    pub fn fitting(shares: &[[f64; 3]]) -> Option<PassOrder> {
        if shares.len() != 3 {
            return None;
        }
        let score = |o: PassOrder| shares.iter().zip(o.channels()).map(|(s, c)| s[c.index()]).sum::<f64>();
        // `max(by:)` keeps the first of equal scores.
        PassOrder::ALL.into_iter().fold(None, |best: Option<PassOrder>, o| match best {
            Some(b) if score(b) >= score(o) => Some(b),
            _ => Some(o),
        })
    }
}

/// Where a negative's whites stand past its blacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Whites {
    /// On its film's spans, their proportions kept, scaled so the longest channel reaches its lights.
    #[default]
    Film,
    /// Each channel's on its own lights.
    Extremes,
    /// On the spans read off the photo itself, or its whole roll (`Spreads`), scaled as its film's are: what its whites say
    /// against what its contrasts say, these with the contrast of layers evenly exposed, or every reading melted into one.
    Camps,
    Regards,
    Jury,
}

impl Whites {
    fn is_film(&self) -> bool {
        *self == Whites::Film
    }

    /// Whether they stand on spans read off the photos, no film's nor each channel's own lights.
    pub fn is_read(self) -> bool {
        matches!(self, Whites::Camps | Whites::Regards | Whites::Jury)
    }
}

/// How far red and blue spread over green, as each reading of `Whites` finds it; none where nothing sure was said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spreads {
    pub camps: Option<[f32; 2]>,
    pub regards: Option<[f32; 2]>,
    pub jury: Option<[f32; 2]>,
}

impl Spreads {
    /// The spans `whites` stand on, green's 1; none for a choice that reads none.
    pub fn of(&self, whites: Whites) -> Option<[f32; 3]> {
        let [red, blue] = match whites {
            Whites::Camps => self.camps,
            Whites::Regards => self.regards,
            Whites::Jury => self.jury,
            Whites::Film | Whites::Extremes => None,
        }?;
        Some([red, 1.0, blue])
    }
}

/// What a photo says of itself alone, read over `black`: its lights, shares of the axis at its reference's stops, and its spreads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    pub black: [f32; 3],
    pub lights: [f32; 3],
    pub spreads: Spreads,
}

/// The lights read for a reference, each channel's, as shares of the axis at its stops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lights {
    /// Where they stand on the reference's own frames, whatever black is picked.
    At([f32; 3]),
    /// How far over the black they stand on other photos of the film, which a black picked again carries.
    Over([f32; 3]),
}

/// The per-channel window a whole roll was measured on, kept by every frame measured with it. `white` is what `whites`
/// lays from the black, the film and the lights (`crate::span::placed`), never read back to place it again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RollReference {
    pub id: Id,
    pub stops: [f32; 3],
    pub black: [f32; 3],
    pub white: [f32; 3],
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub median: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Whites::is_film", default)]
    pub whites: Whites,
    /// Its film's spans, each channel's white over its black (`StockReference::laid_roll`).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub film: Option<[f32; 3]>,
    /// None while no frame was read for them: the film's spans then stand as they are.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub lights: Option<Lights>,
    /// The spreads read with those lights; none on a roll measured for its lights alone, or never measured.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub spreads: Option<Spreads>,
    /// The frame's own reading, the one part of a reference its roll never shares.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub own: Option<Own>,
    /// The frame put back on its own reading by the hand, though its roll has one to share.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub alone: bool,
    /// Prepared without its bare film: the editor asks for the base before any other colour setting.
    #[serde(rename = "awaitingBase", skip_serializing_if = "std::ops::Not::not", default)]
    pub awaiting_base: bool,
    /// Read on a RAW's own channels, no camera matrix, as every roll is laid: one of an older format says no, a measured
    /// one then measured again as it opens, a generic one until its original can say its camera.
    #[serde(rename = "cameraChannels", skip_serializing_if = "std::ops::Not::not", default)]
    pub camera_channels: bool,
    /// Laid on its film's spans before any frame was read, its frames on the decode it names; a measure keeps it so.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub generic: bool,
    /// The stock whose film it stands on, by its catalogue key; none for a roll that named none.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub stock: Option<String>,
    /// The same roll on its other decode, which formats before 99 kept: read by their migration alone.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub kept: Option<Box<RollReference>>,
}

impl RollReference {
    pub const FACTOR_RANGE: (f32, f32) = (0.25, 4.0);

    /// Whether the frame's whites stand on the reading its roll shares rather than on its own; none while none is shared.
    /// Of spreads read, the roll shares the proportions alone: each frame reaches its own lights.
    pub fn linked(&self) -> Option<bool> {
        let shared = self.lights.is_some() && (!self.whites.is_read() || self.spreads.is_some());
        shared.then_some(!self.alone)
    }

    /// Whether the frame's whites wait on its own reading, never made or made over another black. A film never measured
    /// stands on its spans as they are and reads nothing.
    pub fn unread(&self) -> bool {
        let wanted = match self.linked() {
            Some(true) => self.whites.is_read(),
            Some(false) => true,
            None => self.whites != Whites::Film,
        };
        wanted && self.film.is_some() && !self.awaiting_base && self.own.is_none_or(|o| o.black != self.black)
    }
}
