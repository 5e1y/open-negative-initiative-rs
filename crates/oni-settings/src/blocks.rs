//! The small blocks of the chain: gains, chroma decompression's doses, the vignette, the grain, the halation, texture, sharpening, chroma denoise, the paper's gains.

use crate::axis::pipeline;
use serde::{Deserialize, Serialize};

mod grain;

pub use grain::Grain;

/// Stage 4: per-channel gains, in stops, `gain = 2^s`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gains {
    pub stops: [f32; 3],
}

impl Gains {
    pub const BASE: f32 = 0.0;
    pub const RANGE: (f32, f32) = (-3.0, 3.0);
}

/// How much colour the windows decompress with the tones.
pub mod chroma_decompression {
    /// Halfway: every balance key writes it unless the hand dialled another.
    pub const BASE: f32 = 0.5;
    /// The key's former dose; a frame still on it, not the hand's, moves to `BASE`.
    pub(crate) const FORMER_KEY_REST: f32 = 0.0;
    /// The dose a frame written before the rest moved renders at until a key balances it.
    pub const FORMER_REST: f32 = 1.0;
}

/// The Auto White Balance choices, each with the share of the correction it lays.
pub mod filter_balance {
    use serde::{Deserialize, Serialize};

    /// How far Auto Warm and Auto Cold move Temperature from Auto Neutral, in EV either way.
    pub const WARMTH: f32 = 0.5;

    /// The Auto White Balance choices: Original lays none, the photo as its decode holds it; Neutral the whole correction,
    /// Soft half of it, Warm and Cold the whole of it with Temperature moved `WARMTH` either way. A photo keeps its own.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Auto {
        Original,
        Neutral,
        #[serde(alias = "natural")]
        Soft,
        Warm,
        Cold,
    }

    impl Auto {
        /// In the segments' order.
        pub const ALL: [Auto; 5] = [Auto::Original, Auto::Neutral, Auto::Soft, Auto::Warm, Auto::Cold];

        /// The share of the correction it lays.
        pub fn dose(self) -> f32 {
            match self {
                Auto::Original => 0.0,
                Auto::Soft => 0.5,
                Auto::Neutral | Auto::Warm | Auto::Cold => 1.0,
            }
        }

        /// The Temperature it adds to the correction.
        pub fn warmth(self) -> f32 {
            match self {
                Auto::Warm => WARMTH,
                Auto::Cold => -WARMTH,
                Auto::Original | Auto::Neutral | Auto::Soft => 0.0,
            }
        }

        /// The filters it lays for the key's `full` correction: its warmth added, then its share.
        pub fn laid(self, full: [f32; 3]) -> [f32; 3] {
            // Exactly the filters at rest: a share of none would write −0 on a negative correction.
            if self == Auto::Original {
                return [0.0; 3];
            }
            let axis = crate::tone::Print::TEMPERATURE_AXIS;
            std::array::from_fn(|c| (full[c] + axis[c] * self.warmth()) * self.dose())
        }
    }
}

/// Exposure laid on the corners, in its stops: above 0 they lighten, below they darken; 0 is the identity. `reach` is
/// how far it comes in from the corner, 1 at the centre, along the frame's own ellipse or, `circular`, a circle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vignette {
    pub stops: f32,
    pub reach: f32,
    pub circular: bool,
}

impl Default for Vignette {
    fn default() -> Self {
        Vignette { stops: 0.0, reach: Vignette::REACH_REST, circular: false }
    }
}

impl Vignette {
    pub const REACH_REST: f32 = 0.7;
    /// A digital photo's rest: none laid, one laid being a circle that comes in further (owner's call).
    pub const DIGITAL: Vignette = Vignette { stops: 0.0, reach: 0.85, circular: true };
    /// Never to the corner itself, where the fall would have no width left.
    pub const REACH_RANGE: (f32, f32) = (0.1, 1.0);
    /// Twice Exposure's reach either way, so a corner Exposure lifts whole is still taken down.
    pub const RANGE: (f32, f32) = (-8.0, 8.0);
}

/// The light a film's base sends back into its layers, before their development: its dose, the share of a clipped
/// light's exposure its glow adds, and the glow's deviation on the film, in micrometres of a 135 frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Halation {
    pub amount: f32,
    pub size: f32,
}

impl Default for Halation {
    fn default() -> Self {
        Halation { amount: 0.0, size: Halation::SIZE_REST }
    }
}

impl Halation {
    /// To past the films reported to glow most, whose dose is 0.92.
    pub const AMOUNT_RANGE: (f32, f32) = (0.0, 1.0);
    /// From an eighth of the rest's width to twice it.
    pub const SIZE_RANGE: (f32, f32) = (25.0, 400.0);
    /// Portra 800's red glow past a lamp, which falls as this Gaussian's from 150 to 450 µm on the film.
    pub const SIZE_REST: f32 = 200.0;

    /// The glow's deviation in pixels of a scan whose long side is `long` pixels.
    pub fn pixels(&self, long: f64) -> f64 {
        Grain::pixels(self.size, long)
    }
}

/// What a digital photo is shown in past its frame: the film round it, its perforations cut by the holder, and the white
/// the holder leaves on a scan made at home.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FilmEdge {
    pub film: bool,
    pub white: bool,
}

impl FilmEdge {
    pub const NONE: FilmEdge = FilmEdge { film: false, white: false };

    pub fn is_none(self) -> bool {
        self == FilmEdge::NONE
    }
}

/// A film's own blur, the light its emulsion spreads before its development: its deviation on the film, in micrometres
/// of a 135 frame, none at rest.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bloom {
    pub size: f32,
}

impl Bloom {
    /// To six times the softest sheet's, a 20 cycles/mm film's.
    pub const RANGE: (f32, f32) = (0.0, 20.0);

    /// The blur's deviation in pixels of a scan whose long side is `long` pixels.
    pub fn pixels(&self, long: f64) -> f64 {
        Grain::pixels(self.size, long)
    }
}

/// Mid-frequency local contrast on the luma.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Texture {
    pub amount: f32,
}

impl Texture {
    pub const RANGE: (f32, f32) = (-1.0, 2.0);
}

/// Stage 10: unsharp mask on the luma. Its rest is on, not off: neutralise with `is_neutral`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sharpen {
    /// Blur radius in full-resolution pixels.
    pub radius: f32,
    pub amount: f32,
    pub halo: f32,
}

impl Default for Sharpen {
    fn default() -> Self {
        Sharpen { radius: Self::RADIUS_ANCHOR, amount: 1.0, halo: 0.5 }
    }
}

impl Sharpen {
    pub const RADIUS_ANCHOR: f32 = 2.092;
    pub const AMOUNT_RANGE: (f32, f32) = (0.0, 3.0);
    pub const HALO_RANGE: (f32, f32) = (0.0, 1.0);
    /// The fraction of the largest side an untouched block carried before radii were pixels.
    pub const FORMER_REST: f32 = 0.0001;
    /// The amount the stage rested at before the decoder's own sharpening was pinned off.
    pub const FORMER_AMOUNT: f32 = 0.67;

    /// From the floor a fitted preview leaves inert to past the widest dose the films pay for.
    pub fn radius_range() -> (f32, f32) {
        (pipeline::preview_visible_radius() as f32, 8.0)
    }

    pub fn is_neutral(&self) -> bool {
        self.amount <= 0.0 || self.radius <= 0.0
    }
}

/// Chroma-only denoise after the inversion. Its rest is on; `OFF` is off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromaDenoise {
    pub radius: f32,
    pub force: f32,
}

impl Default for ChromaDenoise {
    fn default() -> Self {
        ChromaDenoise { radius: 4.0, force: 0.2 }
    }
}

impl ChromaDenoise {
    pub const OFF: ChromaDenoise = ChromaDenoise { radius: 0.0, force: 0.0 };
    pub const RADIUS_RANGE: (f32, f32) = (0.0, 6.0);
    /// The pairs an untouched block carried, in the fraction of the largest side they were written in.
    pub const FORMER_RESTS: [(f32, f32); 2] = [(0.0001, 0.33), (0.00133, 0.33)];

    pub fn is_neutral(&self) -> bool {
        self.force <= 0.0 || self.radius <= 0.0
    }

    pub fn retired(radius: f32, force: f32) -> bool {
        Self::FORMER_RESTS.iter().any(|&(r, f)| r == radius && f == force)
    }
}

/// Gains answering the paper the print is proofed on; inert on any other working space.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PaperCorrection {
    pub stops: [f32; 3],
}

impl PaperCorrection {
    /// A sixth of the roll's gains' track: a paper's tint is a fraction of a stop.
    pub const RANGE: (f32, f32) = (-0.5, 0.5);

    /// The grey the gains are solved on; a paper's tint scales every level alike.
    pub const PROBE: f32 = 0.18;

    pub fn is_neutral(&self) -> bool {
        self.stops == [0.0; 3]
    }

    pub fn gains(&self) -> [f32; 3] {
        self.stops.map(libm::exp2f)
    }

    /// The gains on interleaved RGBA pixels, alpha untouched.
    pub fn apply(&self, pixels: &mut [f32]) {
        if self.is_neutral() {
            return;
        }
        let gain = self.gains();
        for p in pixels.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] *= gain[c];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paper_gains_are_powers_of_two_and_neutral_moves_nothing() {
        let mut px = vec![0.2, 0.2, 0.2, 1.0];
        PaperCorrection { stops: [0.0, 0.0, -0.5] }.apply(&mut px);
        assert!((px[2] - 0.2 * 0.5f32.sqrt()).abs() < 1e-6 && px[0] == 0.2);
        let mut rest = vec![0.2, 0.2, 0.2, 1.0];
        PaperCorrection::default().apply(&mut rest);
        assert_eq!(rest, vec![0.2, 0.2, 0.2, 1.0]);
        // Twin: a gain read as a linear factor would halve the blue.
        assert!((px[2] - 0.2 * 0.5).abs() > 0.03);
    }

    #[test]
    fn the_paper_stops_serialise_as_an_array() {
        let json = serde_json::to_value(PaperCorrection { stops: [0.25, 0.0, -0.5] }).unwrap();
        assert_eq!(json, serde_json::json!({ "stops": [0.25, 0.0, -0.5] }));
        let back: PaperCorrection = serde_json::from_str(r#"{"stops":[0.1,0.2,0.3]}"#).unwrap();
        assert_eq!(back.stops, [0.1, 0.2, 0.3]);
        // Twin: a renamed field is not the stops: they read their rest.
        let renamed: PaperCorrection = serde_json::from_str(r#"{"gains":[0.1,0.2,0.3]}"#).unwrap();
        assert_eq!(renamed, PaperCorrection::default());
    }
}
