//! The laboratory's hold on a photo: the recipe that draws a picture out of a ruined negative, and how much of it.

use serde::{Deserialize, Serialize};

/// A way of bringing a negative's three layers together. The screen names each by a letter alone: none promises to mend one
/// defect, so the eye chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Recipe {
    /// The three votes of the conversion, each layer from its own darkest.
    Votes,
    /// Each layer between its own ends.
    Ends,
    /// Each layer's tones on the others', rank for rank.
    Ranks,
    /// Their middles, then how far they part from it.
    Middles,
    /// The cast of the greys, tone by tone.
    Greys,
    /// What drifts across the picture taken off.
    Places,
    /// The weakest layer drawn again from the two others.
    Pair,
    /// One grey.
    Silver,
}

impl Recipe {
    /// In the order they are offered.
    pub const ALL: [Recipe; 8] = [Self::Votes, Self::Ends, Self::Ranks, Self::Middles, Self::Greys, Self::Places, Self::Pair, Self::Silver];

    /// Its stable key, as a sidecar writes it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Votes => "votes",
            Self::Ends => "ends",
            Self::Ranks => "ranks",
            Self::Middles => "middles",
            Self::Greys => "greys",
            Self::Places => "places",
            Self::Pair => "pair",
            Self::Silver => "silver",
        }
    }

    /// Whether it only brings the layers together, which a film holding one grey has no use for.
    pub fn is_colour(self) -> bool {
        !matches!(self, Self::Places | Self::Silver)
    }
}

/// The recipe laid on a photo, `amount` of it, 1 whole, the rest its own conversion.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rescue {
    pub recipe: Recipe,
    pub amount: f32,
}

impl Rescue {
    pub const RANGE: (f32, f32) = (0.0, 1.0);

    pub fn whole(recipe: Recipe) -> Rescue {
        Rescue { recipe, amount: 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipe_is_written_under_its_key() {
        for r in Recipe::ALL {
            assert_eq!(serde_json::to_value(r).unwrap(), r.key());
        }
    }
}
