//! Colour sauce, Secret Sauce's dome laid on the vivid colours instead of the lights: a vivid pixel's strongest window share
//! rises then lies flat on one plateau, its three shares moved together; a grey stays.

use super::shoulder::SHOULDER_RIGHT;
use super::*;

/// The share a pure red, green or blue lies flat at, and how much higher a yellow, cyan or magenta does, which holds twice
/// the light.
pub(crate) const PLATEAU: f32 = 0.45;
pub(crate) const PLATEAU_SECOND: f32 = 0.32;

/// How much of the dome's rise a colour under its plateau takes: whole, it lights up hair and skin.
pub(crate) const RISE: f32 = 0.45;

/// The saturations of a pixel's shares, 1 − least / greatest, between which the dome comes in: under the first a skin, a
/// grey and its grain stay.
pub(crate) const VIVID_FROM: f32 = 0.3;
pub(crate) const VIVID_TO: f32 = 0.7;

/// Colour sauce's amount, 0 none to 1 the whole dome, past which it would fold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourSauce {
    pub amount: f32,
}

impl ColourSauce {
    pub const NONE: ColourSauce = ColourSauce { amount: 0.0 };

    pub fn rows(&self) -> Vec<V4> {
        vec![[self.amount, SHOULDER_RIGHT.white, 0.0, 0.0], SHOULDER_RIGHT.s]
    }
}

fn eased(from: f32, to: f32, x: f32) -> f32 {
    let t = clamp((x - from) / (to - from), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The gain one pixel's shares take together under the sauce `m`.
pub(crate) fn sauced(shares: V3, m: f32) -> f32 {
    let v = shares.map(|x| x.max(0.0));
    let (most, least) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
    let (spread, over) = (most - least, most.max(1e-4));
    let second = (v[0] + v[1] + v[2] - most - least - least) / spread.max(1e-4);
    // The share the dome's own white stands for, so its flat top lies on this hue's plateau.
    let top = (PLATEAU + PLATEAU_SECOND * second) / SHOULDER_RIGHT.white;
    let z = most / top;
    let bent = SHOULDER_RIGHT.at(z.min(1.0));
    let laid = if bent > z { z + RISE * (bent - z) } else { bent };
    1.0 + m * eased(VIVID_FROM, VIVID_TO, spread / over) * (laid * top / over - 1.0)
}

/// One pixel's window shares under Colour sauce; alpha kept, every bit at rest.
pub fn colour_sauce(t: V4, k: &ColourSauce) -> V4 {
    if k.amount == 0.0 {
        return t;
    }
    let gain = sauced(rgb(t), k.amount);
    with_alpha(rgb(t).map(|x| x * gain), t[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red of strongest share `x`, its two others a tenth of it.
    fn red(x: f32) -> V3 {
        [x, 0.1 * x, 0.1 * x]
    }

    #[test]
    fn vivid_colours_rise_then_lie_flat_on_their_plateau_and_none_folds() {
        for shape in [[1.0, 0.1, 0.1], [0.1, 1.0, 0.1], [1.0, 0.9, 0.1], [1.0, 0.45, 0.1]] {
            for m in [0.25, 0.6, 1.0] {
                let laid: Vec<f32> = (1..=1500).map(|i| i as f32 * 1e-3).map(|x| x * sauced(shape.map(|s| s * x), m)).collect();
                assert!(laid.windows(2).all(|w| w[1] - w[0] > -1e-6), "{shape:?} {m} rises throughout");
            }
        }
        let strongest = |x: f32| x * sauced(red(x), 1.0);
        assert!(strongest(0.35) > 0.35, "a middling red rises");
        assert!((strongest(0.7) - PLATEAU).abs() < 1e-5 && (strongest(1.2) - PLATEAU).abs() < 1e-5, "the vivid ones on one plateau");
        // Twin: a yellow's plateau is higher, and past the whole dome the reds fold.
        assert!((sauced([1.0, 1.0, 0.0], 1.0) - PLATEAU - PLATEAU_SECOND).abs() < 1e-5);
        assert!(0.9 * sauced(red(0.9), 1.6) < 0.7 * sauced(red(0.7), 1.6));
    }

    #[test]
    fn a_grey_a_skin_and_a_photo_at_rest_keep_every_bit_and_hues_hold() {
        let (grey, skin, vivid) = ([0.5, 0.5, 0.5, 1.0], [0.8, 0.66, 0.58, 1.0], [0.9, 0.2, 0.1, 0.5]);
        let whole = ColourSauce { amount: 1.0 };
        for p in [grey, skin, [-0.2, -0.1, 0.0, 1.0]] {
            assert_eq!(colour_sauce(p, &whole).map(f32::to_bits), p.map(f32::to_bits), "{p:?}");
        }
        assert_eq!(colour_sauce(vivid, &ColourSauce::NONE), vivid);
        // Twin: a vivid colour moves, its shares' proportions held.
        let moved = colour_sauce(vivid, &whole);
        assert!(moved[0] < 0.8 && moved[3] == 0.5, "{moved:?}");
        assert!((moved[1] / moved[0] - 0.2 / 0.9).abs() < 1e-6 && (moved[2] / moved[0] - 0.1 / 0.9).abs() < 1e-6);
    }
}
