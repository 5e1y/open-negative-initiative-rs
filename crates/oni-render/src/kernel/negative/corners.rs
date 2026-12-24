//! The vignette on the negative: Exposure on the corners alone, each pixel read with its share of it.

use super::*;
use crate::kernel::vignette::{falloff, round_half_side};

/// The vignette: Exposure's own gain on the odds, `odds` more at the corner, falling to none at `midpoint` of the way
/// out from the centre of the frame it is laid on, along the frame's own ellipse or, `circular`, a circle in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corners {
    pub odds: f32,
    pub midpoint: f32,
    pub circular: bool,
    pub centre: V2,
    pub half_side: V2,
}

impl Corners {
    pub const NONE: Self = Self { odds: 0.0, midpoint: 0.0, circular: false, centre: [0.0; 2], half_side: [1.0; 2] };
}

impl Negative {
    /// The negative laid on a frame of `size` at `origin`, which its vignette is centred on.
    pub fn on_extent(&self, origin: V2, size: V2) -> Self {
        let half = size.map(|v| v / 2.0);
        let half_side = if self.corners.circular { [round_half_side(size[0], size[1]); 2] } else { half };
        Self { corners: Corners { centre: [origin[0] + half[0], origin[1] + half[1]], half_side, ..self.corners }, ..*self }
    }

    /// The negative as the pixel at `at` reads it: the vignette's share there laid as so much more Exposure.
    pub fn at(&self, at: V2) -> Self {
        let Corners { odds, midpoint, centre, half_side, .. } = self.corners;
        if odds == 0.0 {
            return *self;
        }
        Self { odds: self.odds + odds * falloff(at, centre, half_side, midpoint), corners: Corners::NONE, ..*self }
    }
}
