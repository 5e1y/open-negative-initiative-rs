//! What a roll says of its photos, and each photo of itself: where a negative's whites stand, and on whose reading.

use crate::id::Id;
use serde::{Deserialize, Serialize};

/// Where a negative's whites stand past its blacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Whites {
    /// On its film's spans, their proportions kept, scaled so the longest channel reaches its lights.
    #[default]
    Film,
    /// Each channel's on its own lights.
    Extremes,
    /// On the spans read off the photo itself, or its whole roll (`Spreads`), scaled as its film's are: whites against
    /// contrasts, these with layers evenly exposed, every reading melted, or contrasts read with the film's toe undone.
    Camps,
    Regards,
    Jury,
    Straightened,
}

impl Whites {
    fn is_film(&self) -> bool {
        *self == Whites::Film
    }

    /// Whether they stand on spans read off the photos, no film's nor each channel's own lights.
    pub fn is_read(self) -> bool {
        matches!(self, Whites::Camps | Whites::Regards | Whites::Jury | Whites::Straightened)
    }
}

/// How far red and blue spread over green, as each reading of `Whites` finds it; none where nothing sure was said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spreads {
    pub camps: Option<[f32; 2]>,
    pub regards: Option<[f32; 2]>,
    pub jury: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub straightened: Option<[f32; 2]>,
}

impl Spreads {
    /// The spans `whites` stand on, green's 1; none for a choice that reads none.
    pub fn of(&self, whites: Whites) -> Option<[f32; 3]> {
        let [red, blue] = match whites {
            Whites::Camps => self.camps,
            Whites::Regards => self.regards,
            Whites::Jury => self.jury,
            Whites::Straightened => self.straightened,
            Whites::Film | Whites::Extremes => None,
        }?;
        Some([red, 1.0, blue])
    }

    /// Whether what `whites` stand on was read: formats before 107 never read the film straightened, though a photo that
    /// says something to the jury says something there too.
    pub fn holds(&self, whites: Whites) -> bool {
        whites != Whites::Straightened || self.straightened.is_some() || self.jury.is_none()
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
        let shared = self.lights.is_some() && (!self.whites.is_read() || self.spreads.is_some_and(|s| s.holds(self.whites)));
        shared.then_some(!self.alone)
    }

    /// Whether the frame's whites wait on its own reading, never made, made over another black or without them. A film never measured
    /// stands on its spans as they are and reads nothing.
    pub fn unread(&self) -> bool {
        let wanted = match self.linked() {
            Some(true) => self.whites.is_read(),
            Some(false) => true,
            None => self.whites != Whites::Film,
        };
        wanted && self.film.is_some() && !self.awaiting_base && self.own.is_none_or(|o| o.black != self.black || !o.spreads.holds(self.whites))
    }
}
