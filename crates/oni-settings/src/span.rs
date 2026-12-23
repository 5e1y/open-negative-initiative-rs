//! Where a negative's whites stand past the black its base laid: each channel on its own lights, or its film's spans
//! scaled onto the longest channel. A reference keeps what they are placed from, so no pick reads a width it laid.

use crate::frame::{Lights, RollReference, Whites};

/// The narrowest span a channel may keep, a share of the measured window: below it the channel is flat.
pub const MINIMUM_SPAN: f32 = 0.02;

/// Each channel's white, a share of the axis: on its light, or on `film`'s spans over `black`, scaled together so the
/// longest channel reaches its light; never nearer its black than `MINIMUM_SPAN` nor past the axis' end.
pub fn placed_on(whites: Whites, black: [f32; 3], film: [f32; 3], lights: [f32; 3]) -> [f32; 3] {
    let scale = (0..3).map(|c| (lights[c] - black[c]).max(MINIMUM_SPAN) / film[c].max(MINIMUM_SPAN)).fold(0.0f32, f32::max);
    [0, 1, 2].map(|c| {
        let white = match whites {
            Whites::Extremes => lights[c],
            Whites::Film => black[c] + film[c] * scale,
        };
        white.max(black[c] + MINIMUM_SPAN).min(1.0)
    })
}

/// `reference` with its whites placed anew over its black, from its film and the lights read for it alone: whatever was
/// picked or chosen before leaves no trace. The film's spans stand as they are while no light is read.
pub fn placed(reference: RollReference) -> RollReference {
    let black = reference.black;
    let over = |spans: [f32; 3]| [0, 1, 2].map(|c| black[c] + spans[c]);
    let lights = match reference.lights {
        Some(Lights::At(lights)) => Some(lights),
        Some(Lights::Over(spans)) => Some(over(spans)),
        None => None,
    };
    let white = match (lights, reference.film) {
        (Some(lights), Some(film)) => placed_on(reference.whites, black, film, lights),
        (Some(lights), None) => placed_on(Whites::Extremes, black, [1.0; 3], lights),
        (None, Some(film)) => placed_on(Whites::Extremes, black, film, over(film)),
        // A reference no format before 97 migrated, whose whites are all it says of itself.
        (None, None) => placed_on(Whites::Extremes, black, [1.0; 3], reference.white),
    };
    RollReference { white, ..reference }
}
