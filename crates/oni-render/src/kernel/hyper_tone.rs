//! Hyper-Tone, a Frontier's dodging and burning, with Highlights and Shadows in the same pass: one gain on the three shares, read
//! on the light of what surrounds them, so an edge keeps its contrast and no colour turns.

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
/// The same variance for the lightness Highlights and Shadows read: a light keeps more of its own, so no halo lines it.
const ZONE_EDGE: f32 = 0.029_63;
/// The share Highlights turns about, all under it left where it stands, and the one Shadows reaches to.
const LIGHTS_FROM: f32 = 0.2;
const DARKS_TO: f32 = 0.42;
/// Highlights at either end of its rail: how hard it folds the lights down, and how far it opens them.
const FOLDED: f32 = 2.4;
const OPENED: f32 = 0.9;
/// Shadows at either end of its rail: the black's gain above one, and how hard the darks are drawn to none.
const RAISED: f32 = 2.6;
const DRAWN: f32 = 0.35;

/// What is laid off the map of a photo's surroundings: Hyper-Tone's amount, 0 none to 1 whole; then Shadows and
/// Highlights, each −1 to 1, 0 none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HyperTone {
    pub amount: f32,
    pub zones: V2,
}

/// Where a render reads its surroundings: `place` takes a pixel's centre onto the map, where the picture's `edges` lie, its
/// left, top, right and bottom; past them the tone fades to none over `fade`, so the film's rebate and holder stay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surroundings {
    pub place: [[f32; 3]; 2],
    pub edges: V4,
    pub fade: f32,
}

impl HyperTone {
    /// The map's blur, a share of the photo's long side; its coefficients take half of it.
    pub const REACH: f64 = 0.05;

    /// The uniform rows of the kernel, its surroundings read `on` the map.
    pub fn rows(&self, on: &Surroundings) -> Vec<V4> {
        let [x, y] = on.place;
        vec![
            [self.amount * LIFTED, self.amount * HELD, LIGHTNESS_TOP, DISPLAY_GAMMA],
            v3(LIGHTNESS, SHARE_TOP),
            [x[0], x[1], x[2], on.fade],
            [y[0], y[1], y[2], 0.0],
            on.edges,
            [self.zones[0], self.zones[1], MIDDLE.0, MIDDLE.1],
        ]
    }

    /// The Highlights that takes a light of share `from` to `to`, a light under the share it turns about opened the most.
    pub fn taking(from: f32, to: f32) -> f32 {
        let over = |v: f32| (1.0 - LIGHTS_FROM) / (v - LIGHTS_FROM).max(0.01);
        let fold = over(to) - over(from);
        if fold > 0.0 { -fold / FOLDED } else { -fold / OPENED }
    }

    pub fn moments_rows() -> Vec<V4> {
        vec![v3(LIGHTNESS, SHARE_TOP), [LIGHTNESS_TOP, 0.0, 0.0, 0.0]]
    }

    pub fn coefficients_rows() -> Vec<V4> {
        vec![[EDGE, ZONE_EDGE, 0.0, 0.0]]
    }
}

/// The lightness Hyper-Tone reads, then the one the zones do, halfway to the strongest layer, so a vivid light counts as one.
fn lightness(v: V4) -> V2 {
    let held = map(rgb(v), |_, x| clamp(x, 0.0, SHARE_TOP));
    let y = dot(held, LIGHTNESS);
    [y, 0.5 * (y + held[0].max(held[1]).max(held[2]))].map(|l| l.min(LIGHTNESS_TOP))
}

/// Both lightnesses of one pixel's window shares, each with its square.
pub fn hyper_moments(v: V4) -> V4 {
    let [y, z] = lightness(v);
    [y, y * y, z, z * z]
}

/// What one place of the map keeps of a pixel's own lightness, then its blurred rest, for both, off the blurred moments `v`.
pub fn hyper_coefficients(v: V4) -> V4 {
    let kept = |mean: f32, square: f32, edge: f32| {
        let spread = (square - mean * mean).max(0.0);
        spread / (spread + edge)
    };
    let (y, z) = (kept(v[0], v[1], EDGE), kept(v[2], v[3], ZONE_EDGE));
    [y, v[0] * (1.0 - y), z, v[2] * (1.0 - z)]
}

/// The gain Highlights `k` lays where the light around is `around`: white itself goes down or up, the darks stay.
fn lit(around: f32, k: f32) -> f32 {
    let t = (around - LIGHTS_FROM) / (1.0 - LIGHTS_FROM);
    if k == 0.0 || t <= 0.0 {
        return 1.0;
    }
    let fold = if k < 0.0 { -FOLDED * k } else { -OPENED * k };
    (LIGHTS_FROM + (1.0 - LIGHTS_FROM) * t / (1.0 + fold * t).max(0.1)) / around
}

/// The gain Shadows `k` lays where the light around is `around`, none from `DARKS_TO` up.
fn shaded(around: f32, k: f32) -> f32 {
    let x = clamp(around / DARKS_TO, 0.0, 1.0);
    let d = 1.0 - x;
    if k >= 0.0 { 1.0 + RAISED * k * d * d } else { (1.0 - d / (1.0 + DRAWN * k * d)).max(0.0) / x.max(1e-3) }
}

/// One pixel's window shares `v` at `at`, in the graph's pixels, under Shadows, Highlights, then Hyper-Tone, its
/// surroundings read `on` `drawn`, the photo's map, and about `mean`, the map's own; alpha kept.
pub fn hyper_tone(v: V4, at: V2, drawn: &Grid, mean: V4, on: &Surroundings, k: &HyperTone) -> V4 {
    let m = between(drawn, at, on.place);
    let [y, z] = lightness(v);
    let near = clamp(m[2] * z + m[3], 1e-3, LIGHTNESS_TOP);
    let zoned = lit(near, k.zones[1]) * shaded(near, k.zones[0]);
    let around = clamp(m[0] * y + m[1], 0.0, LIGHTNESS_TOP) * zoned;
    let middle = clamp(mean[0], MIDDLE.0, MIDDLE.1);
    let stops = if around < middle { k.amount * LIFTED * (1.0 - around / middle) } else { -k.amount * HELD * (around - middle) / (1.0 - middle) };
    let [x, y] = on.place.map(|r| r[0] * at[0] + r[1] * at[1] + r[2]);
    let past = (on.edges[0] - x).max(x - on.edges[2]).max(on.edges[1] - y).max(y - on.edges[3]);
    let held = clamp(1.0 - past / on.fade, 0.0, 1.0);
    let gain = (stops * held / DISPLAY_GAMMA).exp2() * (1.0 + (zoned - 1.0) * held);
    with_alpha(rgb(v).map(|x| x * gain), v[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_moves_white_itself_shadows_the_darks_and_both_stay_monotone() {
        let steps: Vec<f32> = (1..=120).map(|i| i as f32 / 100.0).collect();
        for k in [-1.0f32, -0.4, 0.4, 1.0] {
            for gain in [lit, shaded] {
                let out: Vec<f32> = steps.iter().map(|v| v * gain(*v, k)).collect();
                assert!(out.windows(2).all(|w| w[1] >= w[0]), "{k}");
            }
            assert!((lit(1.0, k) - 1.0) * k > 0.05 && lit(0.2, k) == 1.0);
            assert!((shaded(0.1, k) - 1.0) * k > 0.05 && shaded(0.42, k) == 1.0);
        }
        // The light asked lands where it is asked, either way; twin: half of that Highlights lands elsewhere.
        for (from, to) in [(1.05f32, 0.818), (0.95, 0.818), (0.7, 0.818), (0.8, 0.58)] {
            let k = HyperTone::taking(from, to);
            assert!((from * lit(from, k) - to).abs() < 1e-5, "{from} to {to}");
            assert!((from * lit(from, 0.5 * k) - to).abs() > 0.01);
        }
    }
}
