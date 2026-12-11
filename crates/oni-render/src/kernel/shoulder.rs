//! Secret Sauce, one tone curve on each window share before a paper prints it, no neighbour read: right of rest the
//! lights rise in a dome and the white lies down flat; left of it the mids darken and the top steepens, the white held.

use super::*;

/// A curve at the track's end, `x + x³ ((1 − x) S(x) + W − 1)`, `S` a cubic by its powers: through the black at slope 1
/// with no bend, through its white `W`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub s: [f32; 4],
    pub white: f32,
}

impl Bend {
    /// Its slope at the white less 1, which carries it on past the window.
    pub fn past(&self) -> f32 {
        3.0 * (self.white - 1.0) - (self.s[0] + self.s[1] + self.s[2] + self.s[3])
    }

    pub fn at(&self, t: f32) -> f32 {
        let s = ((self.s[3] * t + self.s[2]) * t + self.s[1]) * t + self.s[0];
        t + t * t * t * ((1.0 - t) * s + (self.white - 1.0))
    }
}

/// Right of rest at the track's end, its slope 0.03 + 0.97 (1 − x)⁴ (1 + 4x + a x²): rising over the low lights to 1.5,
/// then falling as a dome to 0.03 at its white, 0.77.
pub(crate) const SHOULDER_RIGHT: Bend = Bend { s: [11.58, -27.32, 22.27, -6.25], white: 0.77 };

/// Left of rest at the track's end: the mids 0.12 under at a half and 0.15 at seven tenths, the top steepened to 1.8,
/// landing on the white held at slope 0.4.
pub(crate) const SHOULDER_LEFT: Bend = Bend { s: [0.108, -8.603, 9.095, 0.0], white: 1.0 };

/// The track's end, where the curve takes its whole bend.
pub(crate) const SHOULDER_END: f32 = 50.0;

/// The print's light laid lower past the output clip at the track's right end, as a White lift of a quarter lays it: the
/// lights gather there on any paper, which a curve before the paper could not do.
pub(crate) const SHOULDER_LOWERING: f32 = 0.25;

/// Secret Sauce's amount, the slider's own value: 0 lays nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shoulder {
    pub amount: f32,
}

impl Shoulder {
    pub const NONE: Shoulder = Shoulder { amount: 0.0 };

    /// Its share of the track's end and the bend it takes.
    pub fn laid(&self) -> (f32, Bend) {
        let bend = if self.amount >= 0.0 { SHOULDER_RIGHT } else { SHOULDER_LEFT };
        (self.amount.abs() / SHOULDER_END, bend)
    }

    /// The share of the print's light it lays lower past the output clip, as White lift does: none left of rest.
    pub fn lowering(&self) -> f32 {
        if self.amount > 0.0 { SHOULDER_LOWERING * self.amount / SHOULDER_END } else { 0.0 }
    }

    pub fn rows(&self) -> Vec<V4> {
        let (m, b) = self.laid();
        vec![[m, b.white - 1.0, b.past(), 0.0], b.s]
    }
}

/// One share under Secret Sauce `g`: its share of the way from the identity to the track's end's bend, which rises
/// throughout, so every amount does; carried on under 0 as it is and past 1 along the slope there.
pub fn shouldered(x: f32, g: f32) -> f32 {
    let (m, b) = Shoulder { amount: g }.laid();
    let t = clamp(x, 0.0, 1.0);
    x + m * (b.at(t) - t + (x - 1.0).max(0.0) * b.past())
}

/// One pixel's window shares under Secret Sauce, each channel on its own; alpha kept, every bit at rest.
pub fn shoulder(t: V4, k: &Shoulder) -> V4 {
    if k.amount == 0.0 {
        return t;
    }
    with_alpha(map(rgb(t), |_, x| shouldered(x, k.amount)), t[3])
}

#[cfg(test)]
mod tests;
