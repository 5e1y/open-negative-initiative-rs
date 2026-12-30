//! The colours laid as a photographic paper's dyes lay them, on the window's three shares: Hue bands draws neighbouring
//! hues together, then Colour sauce lays the vivid ones flat at the height such a paper holds their hue at.

use super::shoulder::SHOULDER_RIGHT;
use super::*;

/// The share red, yellow, green, cyan, blue and magenta lie flat at: the mean of the seven data sheets' papers, whose full
/// dyes hold their own light back.
pub(crate) const PLATEAUS: [f32; 6] = [0.47, 0.73, 0.40, 0.62, 0.51, 0.52];

/// The six families hues are drawn into, red, beige, yellow, green, blue and magenta: each one's lower edge, centre and
/// upper edge on a wheel of six, red 0, yellow 1, green 2, cyan 3, blue 4 and magenta 5; magenta's upper edge is red's lower.
pub(crate) const FAMILIES: [V3; 6] = [
    [-0.5784, 0.1939, 0.25],
    // The skins', whose hues lie from 0.3 to 0.5: an edge among them would part one face in red and yellow specks.
    [0.25, 0.4, 0.55],
    [0.55, 0.6755, 0.9071],
    [0.9071, 1.7849, 3.2893],
    [3.2893, 3.7725, 4.3718],
    [4.3718, 4.7758, 5.4216],
];

/// The saturations of a pixel's shares, 1 − least / greatest, between which its hue begins to close: under the first it is
/// the grain's own.
pub(crate) const HUED_FROM: f32 = 0.0032;
pub(crate) const HUED_TO: f32 = 0.6;

/// How much of the dome's rise a colour under its plateau takes: whole, it lights up hair and skin.
pub(crate) const RISE: f32 = 0.45;

/// The saturations between which the dome comes in: under the first a skin, a grey and its grain keep their light.
pub(crate) const VIVID_FROM: f32 = 0.3;
pub(crate) const VIVID_TO: f32 = 0.7;

/// Colour sauce's amount and Hue bands', each 0 none to 1 whole, past which the dome would fold and the hues cross.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourSauce {
    pub amount: f32,
    pub bands: f32,
}

impl ColourSauce {
    pub const NONE: ColourSauce = ColourSauce { amount: 0.0, bands: 0.0 };

    pub fn rows(&self) -> Vec<V4> {
        let mut rows = vec![[self.amount, self.bands, SHOULDER_RIGHT.white, 0.0], SHOULDER_RIGHT.s];
        rows.extend(FAMILIES.map(|f| [f[0], f[1], f[2], 0.0]));
        rows.extend(PLATEAUS.map(|p| [p, 0.0, 0.0, 0.0]));
        rows
    }
}

fn eased(from: f32, to: f32, x: f32) -> f32 {
    let t = clamp((x - from) / (to - from), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A pixel's shares as a hue on the wheel, from red's lower edge up, then its strongest and its weakest.
fn hued(v: V3) -> V3 {
    let (most, least) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
    let e = (most - least).max(1e-6);
    let h = if most == v[0] {
        (v[1] - v[2]) / e
    } else if most == v[1] {
        (v[2] - v[0]) / e + 2.0
    } else {
        (v[0] - v[1]) / e + 4.0
    };
    [if h < FAMILIES[0][0] { h + 6.0 } else { h }, most, least]
}

/// The shares of hue `h` between a strongest and a weakest one: the third slides between them.
fn unhued([h, most, least]: V3) -> V3 {
    [5.0, 3.0, 1.0].map(|n| {
        let k = h + n;
        let k = if k >= 6.0 { k - 6.0 } else { k };
        most - (most - least) * clamp(k.min(4.0 - k), 0.0, 1.0)
    })
}

/// Hue `h` drawn toward its family's centre by `w`: a centre and an edge stay, so two hues never cross.
pub(crate) fn gathered(h: f32, w: f32) -> f32 {
    let [low, centre, high] = *FAMILIES.iter().find(|f| h < f[2]).unwrap_or(&FAMILIES[FAMILIES.len() - 1]);
    let reach = if h >= centre { high - centre } else { low - centre };
    let t = clamp((h - centre) / reach, 0.0, 1.0);
    centre + reach * (t - w * (std::f32::consts::PI * t).sin() / std::f32::consts::PI)
}

/// The share hue `h` lies flat at, eased from one of the six to the next.
pub(crate) fn plateau(h: f32) -> f32 {
    let h = if h < 0.0 { h + 6.0 } else { h };
    let (i, t) = (h.floor(), eased(0.0, 1.0, h - h.floor()));
    let (one, next) = (PLATEAUS[i as usize % 6], PLATEAUS[(i as usize + 1) % 6]);
    one + (next - one) * t
}

/// The gain a pixel's shares take together under the sauce `m`, by their hue, their strongest and their weakest.
fn sauced([h, most, least]: V3, m: f32) -> f32 {
    let over = most.max(1e-4);
    // The share the dome's own white stands for, so its flat top lies on this hue's plateau.
    let top = plateau(h) / SHOULDER_RIGHT.white;
    let z = most / top;
    let bent = SHOULDER_RIGHT.at(z.min(1.0));
    let laid = if bent > z { z + RISE * (bent - z) } else { bent };
    1.0 + m * eased(VIVID_FROM, VIVID_TO, (most - least) / over) * (laid * top / over - 1.0)
}

/// One pixel's window shares, their hue drawn in, then under Colour sauce; alpha kept, every bit of a grey and at rest.
pub fn colour_sauce(t: V4, k: &ColourSauce) -> V4 {
    if *k == ColourSauce::NONE {
        return t;
    }
    let v = rgb(t).map(|x| x.max(0.0));
    let mut hue = hued(v);
    let w = k.bands * eased(HUED_FROM, HUED_TO, (hue[1] - hue[2]) / hue[1].max(1e-4));
    let mut shares = rgb(t);
    if w > 0.0 {
        hue[0] = gathered(hue[0], w);
        // The move alone is laid, so a share under the film's black stays there.
        let drawn = unhued(hue);
        shares = map(shares, |c, x| x + (drawn[c] - v[c]));
    }
    let gain = sauced(hue, k.amount);
    with_alpha(shares.map(|x| x * gain), t[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAUCE: ColourSauce = ColourSauce { amount: 1.0, bands: 0.0 };
    const BANDS: ColourSauce = ColourSauce { amount: 0.0, bands: 1.0 };
    const BOTH: ColourSauce = ColourSauce { amount: 1.0, bands: 1.0 };

    fn laid(v: V3, k: &ColourSauce) -> V3 {
        rgb(colour_sauce(with_alpha(v, 1.0), k))
    }

    fn strongest(v: V3) -> f32 {
        v[0].max(v[1]).max(v[2])
    }

    #[test]
    fn vivid_colours_rise_then_lie_flat_on_their_plateau_and_none_folds() {
        for shape in (0..60).map(|i| unhued([i as f32 * 0.1 - 0.5, 1.0, 0.1])) {
            for amount in [0.25, 0.6, 1.0] {
                let k = ColourSauce { amount, bands: 0.0 };
                let rising: Vec<f32> = (1..=1500).map(|i| strongest(laid(shape.map(|s| s * i as f32 * 1e-3), &k))).collect();
                assert!(rising.windows(2).all(|w| w[1] - w[0] > -1e-6), "{shape:?} {amount} rises throughout");
            }
        }
        // Each of the six on its own plateau, wherever its light started past it.
        for (i, flat) in PLATEAUS.iter().enumerate() {
            let pure = |most: f32| strongest(laid(unhued([if i == 5 { 5.0 } else { i as f32 }, most, 0.1 * most]), &SAUCE));
            assert!((pure(1.0) - flat).abs() < 1e-5 && (pure(1.3) - flat).abs() < 1e-5, "{i}: {} on {flat}", pure(1.0));
        }
        let red = |x: f32| strongest(laid([x, 0.1 * x, 0.1 * x], &SAUCE));
        assert!(red(0.35) > 0.35, "a middling red rises");
        // Twin: past the whole dome the reds fold.
        let folded = |x: f32| strongest(laid([x, 0.1 * x, 0.1 * x], &ColourSauce { amount: 1.6, bands: 0.0 }));
        assert!(folded(0.9) < folded(0.7));
    }

    #[test]
    fn neighbouring_hues_close_on_their_family_and_never_cross() {
        let wheel: Vec<f32> = (0..=6000).map(|i| FAMILIES[0][0] + i as f32 * 1e-3).collect();
        for w in [0.3, 1.0] {
            assert!(wheel.windows(2).all(|h| gathered(h[1], w) - gathered(h[0], w) > -1e-5), "{w}: the hues keep their order");
        }
        assert!((FAMILIES[5][2] - 6.0 - FAMILIES[0][0]).abs() < 1e-6 && FAMILIES.windows(2).all(|f| f[0][2] == f[1][0]), "the wheel closes");
        for h in FAMILIES.iter().flatten() {
            assert!((gathered(*h, 1.0) - h).abs() < 1e-5, "{h}");
        }
        // Two greens either side of their centre come within half their distance.
        assert!(gathered(2.2, 1.0) - gathered(1.4, 1.0) < 0.4);
        // Twin: past the whole, hues cross.
        assert!(wheel.windows(2).any(|h| gathered(h[1], 2.5) < gathered(h[0], 2.5)));
    }

    #[test]
    fn an_orange_drawn_to_beige_keeps_its_strongest_and_weakest_shares_so_it_never_turns_pink() {
        let orange = [0.9, 0.5, 0.1];
        let drawn = laid(orange, &BANDS);
        assert!(drawn[1] < orange[1] - 0.02, "its green falls: {drawn:?}");
        assert!((drawn[0] - 0.9).abs() < 1e-6 && (drawn[2] - 0.1).abs() < 1e-6, "{drawn:?}");
        // Twin: past beige's edge the same move brings an orange to yellow, its green raised.
        assert!(laid([0.9, 0.56, 0.1], &BANDS)[1] > 0.57);
    }

    #[test]
    fn a_lamp_lit_skin_closes_on_beige_and_a_red_stays_red() {
        // Two pixels of one face, either side of its middle: their hues close, neither leaves for red or yellow.
        let faces = [[0.5, 0.262, 0.14], [0.5, 0.309, 0.14]];
        let hue = |v: V3| hued(v)[0];
        let [low, high] = faces.map(|v| hue(laid(v, &BANDS)));
        assert!(high - low < 0.35 * (hue(faces[1]) - hue(faces[0])), "{low} {high}");
        assert!((0.38..0.43).contains(&low) && (0.38..0.43).contains(&high), "{low} {high}");
        // Twin: families with an edge at 0.4232, inside the skins, would hold that edge; beige moves it.
        assert!(gathered(0.4232, 1.0) < 0.41);
        let red = hue(laid([0.9, 0.2, 0.1], &BANDS));
        assert!((0.125..0.2).contains(&red), "{red}");
    }

    #[test]
    fn a_grey_and_a_photo_at_rest_keep_every_bit_a_skin_its_light_and_a_share_under_the_black_stays_under() {
        let (grey, skin, vivid) = ([0.5, 0.5, 0.5, 1.0], [0.8, 0.66, 0.58, 1.0], [0.9, 0.2, 0.1, 0.5]);
        for p in [grey, [0.5, 0.4995, 0.499, 1.0], [-0.2, -0.1, 0.0, 1.0]] {
            assert_eq!(colour_sauce(p, &BOTH).map(f32::to_bits), p.map(f32::to_bits), "{p:?}");
        }
        assert_eq!(colour_sauce(skin, &SAUCE).map(f32::to_bits), skin.map(f32::to_bits));
        assert_eq!(colour_sauce(vivid, &ColourSauce::NONE), vivid);
        // Twin: a vivid colour moves, its shares' proportions held by the sauce alone, its alpha kept.
        let moved = colour_sauce(vivid, &SAUCE);
        assert!(moved[0] < 0.8 && moved[3] == 0.5, "{moved:?}");
        assert!((moved[1] / moved[0] - 0.2 / 0.9).abs() < 1e-6 && (moved[2] / moved[0] - 0.1 / 0.9).abs() < 1e-6);
        assert!((laid([0.9, 0.3, -0.05], &BANDS)[2] + 0.05).abs() < 1e-6);
    }
}
