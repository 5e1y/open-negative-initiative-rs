//! A gain falling off from the frame's centre: a lens's optical vignetting, and the fall the creative vignette lays its
//! exposure on (`negative`).

use super::*;

/// The share of a corner's dose `at` takes, on an ellipse of `half_side` about `centre`: none inside `midpoint`, all of it
/// at the corner, on a square's curve.
pub fn falloff(at: V2, centre: V2, half_side: V2, midpoint: f32) -> f32 {
    let d = [(at[0] - centre[0]) / half_side[0], (at[1] - centre[1]) / half_side[1]];
    let r = (d[0] * d[0] + d[1] * d[1]).sqrt() * 0.707_106_77;
    let t = ((r - midpoint) / (1.0 - midpoint)).max(0.0);
    t * t
}

/// A lens's optical vignetting: a gain of `2^(−stops·r²)`, circular in pixels, `r` 1 at the corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    pub centre: V2,
    /// The half side of the square whose corner lies as far as the frame's.
    pub half_side: f32,
    pub stops: f32,
}

/// The half side of the square whose corner lies as far from its centre as a `w` by `h` frame's: a circle's `half_side`.
pub fn round_half_side(w: f32, h: f32) -> f32 {
    (f64::from(w).hypot(f64::from(h)) / 2.0 / std::f64::consts::SQRT_2) as f32
}

impl Vignette {
    pub fn on_extent(origin: V2, width: usize, height: usize, stops: f32) -> Self {
        let (w, h) = (width as f32, height as f32);
        let half_side = round_half_side(w, h);
        Self { centre: [origin[0] + w / 2.0, origin[1] + h / 2.0], half_side, stops }
    }

    pub fn rows(&self) -> Vec<V4> {
        vec![[self.centre[0], self.centre[1], self.half_side, self.stops]]
    }
}

pub fn vignette(image: &Image, k: &Vignette) -> Image {
    image_map(image, |x, y, s| {
        let gain = (-k.stops * falloff(image.ci_coord(x, y), k.centre, [k.half_side; 2], 0.0)).exp2();
        with_alpha(map(rgb(s), |_, v| v * gain), s[3])
    })
}
