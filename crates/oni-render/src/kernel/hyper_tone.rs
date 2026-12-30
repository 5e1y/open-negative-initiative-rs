//! Hyper-Tone, the automatic dodging and burning of a Frontier's print: a photo's dark places lifted and its light ones
//! held by the density of their surroundings, the three layers moved together, so an edge keeps its contrast.

use super::grid::between;
use super::*;

/// Each layer's part in the lightness the surroundings are read on.
const LIGHTNESS: V3 = [0.30, 0.59, 0.11];
/// The most a share counts for in that lightness, and the most the lightness does.
const SHARE_TOP: f32 = 1.5;
const LIGHTNESS_TOP: f32 = 1.2;
/// The variance at which a place's surroundings keep half of its own lightness, so a halo stays along no edge.
const EDGE: f32 = 0.237_037;
/// The lightness left where it stands is the photo's mean, held here: a dark photo stays dark, a light one light.
const MIDDLE: (f32, f32) = (0.36, 0.60);
/// Stops at the black, risen, and at the white, lowered, under the whole amount.
const LIFTED: f32 = 3.0;
const HELD: f32 = 2.0;
/// The stops of light a doubled share stands for.
const DISPLAY_GAMMA: f32 = 2.2;

/// Hyper-Tone's amount, 0 none to 1 whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HyperTone {
    pub amount: f32,
}

impl HyperTone {
    /// The map's blur, a share of the photo's long side; its coefficients take half of it.
    pub const REACH: f64 = 0.05;

    /// The uniform rows of the kernel, `place` taking a pixel's centre onto the map.
    pub fn rows(&self, place: [[f32; 3]; 2]) -> Vec<V4> {
        let [x, y] = place;
        vec![
            [self.amount * LIFTED, self.amount * HELD, LIGHTNESS_TOP, DISPLAY_GAMMA],
            v3(LIGHTNESS, SHARE_TOP),
            [x[0], x[1], x[2], 0.0],
            [y[0], y[1], y[2], 0.0],
        ]
    }

    pub fn moments_rows() -> Vec<V4> {
        vec![v3(LIGHTNESS, SHARE_TOP), [LIGHTNESS_TOP, 0.0, 0.0, 0.0]]
    }

    pub fn coefficients_rows() -> Vec<V4> {
        vec![[EDGE, MIDDLE.0, MIDDLE.1, 0.0]]
    }
}

fn lightness(v: V4) -> f32 {
    dot(map(rgb(v), |_, x| clamp(x, 0.0, SHARE_TOP)), LIGHTNESS).min(LIGHTNESS_TOP)
}

/// The lightness of one pixel's window shares and its square.
pub fn hyper_moments(v: V4) -> V4 {
    let y = lightness(v);
    [y, y * y, 0.0, 1.0]
}

/// What one place of the map keeps of a pixel's own lightness, then its blurred rest, off the blurred moments `v`; the
/// photo's middle past them, off its `mean`.
pub fn hyper_coefficients(v: V4, mean: V4) -> V4 {
    let spread = (v[1] - v[0] * v[0]).max(0.0);
    let kept = spread / (spread + EDGE);
    [kept, v[0] * (1.0 - kept), clamp(mean[0], MIDDLE.0, MIDDLE.1), 1.0]
}

/// One pixel's window shares `v` at `at`, in the graph's pixels, under Hyper-Tone, its surroundings read off `drawn`,
/// the photo's map, where `place` takes the pixel's centre; alpha kept.
pub fn hyper_tone(v: V4, at: V2, drawn: &Grid, place: [[f32; 3]; 2], k: &HyperTone) -> V4 {
    let m = between(drawn, at, place);
    let around = clamp(m[0] * lightness(v) + m[1], 0.0, LIGHTNESS_TOP);
    let middle = m[2];
    let stops = if around < middle { k.amount * LIFTED * (1.0 - around / middle) } else { -k.amount * HELD * (around - middle) / (1.0 - middle) };
    let gain = (stops / DISPLAY_GAMMA).exp2();
    with_alpha(rgb(v).map(|x| x * gain), v[3])
}
