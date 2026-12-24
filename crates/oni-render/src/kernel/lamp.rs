//! The lamps of a digital photo's scene, before the film's glow is drawn from them: a sensor stops at its saturation where
//! a film goes on taking the light, so a clipped light is given back part of what it held past it.

use super::*;

/// The share of the sensor's saturation from which a light counts as cut, wholly so at the saturation.
pub(crate) const LAMP_CUT: f32 = 0.7;

/// The light given back to a cut one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// The light the scene lays the sensor's saturation on.
    pub white: f32,
    /// How many times its cut light a lamp gives the film.
    pub gain: f32,
}

impl Lamp {
    pub fn rows(&self) -> Vec<V4> {
        vec![[self.white, self.gain, LAMP_CUT, 0.0]]
    }
}

/// One pixel of the scene with its lamp's light: whole under the cut, `k.gain` times itself at the saturation, read on
/// its brightest channel so a coloured lamp keeps its colour; alpha kept.
pub fn lamp(s: V4, k: &Lamp) -> V4 {
    let cut = clamp((s[0].max(s[1]).max(s[2]) / k.white - LAMP_CUT) / (1.0 - LAMP_CUT), 0.0, 1.0);
    let gain = 1.0 + (k.gain - 1.0) * cut * cut;
    with_alpha(map(rgb(s), |_, v| v * gain), s[3])
}
