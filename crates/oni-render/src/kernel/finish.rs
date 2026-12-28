//! The print's finish, past the paper or the pure inversion, in Oklab, its lightness kept: its saturated colours compressed
//! toward a ceiling, then neighbouring hues drawn together in five families. Its ends are laid past the output clip (`output_clip::Ends`).

use super::*;

/// The Oklab chroma under which compression moves nothing, past the greens, skies and skins of a photo at rest
/// (their ninth decile 0.08 to 0.12), and the width the excess over it is compressed on.
pub(crate) const COMPRESSION_THRESHOLD: f32 = 0.10;
pub(crate) const COMPRESSION_WIDTH: f32 = 0.10;

const TO_LMS: [V3; 3] = [[0.616_688_44, 0.360_159_07, 0.023_043_294], [0.265_140_2, 0.635_856_5, 0.099_030_234], [0.100_150_645, 0.204_004_32, 0.696_324_7]];
const FROM_LMS: [V3; 3] = [[2.140_140_4, -1.246_355_9, 0.106_431_726], [-0.884_832_45, 2.163_172_7, -0.278_361_6], [-0.048_579_058, -0.454_490_9, 1.502_356_3]];
const TO_LAB: [V3; 3] = [[0.210_454_26, 0.793_617_8, -0.004_072_047], [1.977_998_5, -2.428_592_2, 0.450_593_7], [0.025_904_037, 0.782_771_77, -0.808_675_77]];
const FROM_LAB: [V3; 3] = [[1.0, 0.396_337_8, 0.215_803_76], [1.0, -0.105_561_34, -0.063_854_175], [1.0, -0.089_484_18, -1.291_485_5]];

/// The five families hues are drawn into, red, yellow, green, blue and magenta: each one's lower edge, centre and upper
/// edge in degrees of Oklab hue, red's lower edge under 0.
pub(crate) const FAMILIES: [V3; 5] = [[-10.0, 31.0, 47.0], [47.0, 75.0, 101.0], [101.0, 152.0, 205.0], [205.0, 252.0, 300.0], [300.0, 328.0, 350.0]];

/// How a hue closes on its centre: its distance to it, a share of the way to the edge, taken to this power.
pub(crate) const GATHERING: f32 = 2.5;

/// The chromas between which the hues begin to close: under the first the hue is the grain's own.
pub(crate) const HUED_FROM: f32 = 0.02;
pub(crate) const HUED_TO: f32 = 0.09;

/// The finish: how hard the saturated colours are compressed, and how far neighbouring hues are drawn together, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    pub compression: f32,
    pub bands: f32,
}

impl Finish {
    pub const NONE: Finish = Finish { compression: 0.0, bands: 0.0 };

    pub fn rows(&self) -> Vec<V4> {
        let mut rows = vec![[self.compression, self.bands, 0.0, 0.0]];
        rows.extend(FAMILIES.map(|f| [f[0], f[1], f[2], 0.0]));
        rows
    }
}

fn applied(m: &[V3; 3], v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// A chroma `c` compressed by `k`: unmoved under the threshold, its excess over it then eased toward `WIDTH / k` past it.
pub fn compressed(c: f32, k: f32) -> f32 {
    let excess = c - COMPRESSION_THRESHOLD;
    if k <= 0.0 || excess <= 0.0 {
        return c;
    }
    COMPRESSION_THRESHOLD + excess / (1.0 + k * excess / COMPRESSION_WIDTH)
}

/// The degrees a hue `h` of −180 to 180 at chroma `c` turns to close on its family's centre, `bands` of the way: none on a
/// centre nor on an edge, so two hues never cross.
pub fn gathered(h: f32, c: f32, bands: f32) -> f32 {
    let h = if h < FAMILIES[0][0] { h + 360.0 } else { h };
    let last = FAMILIES[FAMILIES.len() - 1];
    // Past magenta's edge the wheel comes round to red's.
    let h = if h >= last[2] { h - 360.0 } else { h };
    let [low, centre, high] = *FAMILIES.iter().find(|f| h < f[2]).unwrap_or(&last);
    let reach = if h >= centre { high - centre } else { low - centre };
    let t = clamp((h - centre) / reach, 0.0, 1.0);
    let w = clamp((c - HUED_FROM) / (HUED_TO - HUED_FROM), 0.0, 1.0);
    reach * (t.powf(GATHERING) - t) * bands * w * w * (3.0 - 2.0 * w)
}

/// A light in linear Rec. 2020 with its Oklab chroma compressed and its hue drawn in, its lightness kept.
pub(crate) fn finished_light(light: V3, f: &Finish) -> V3 {
    if *f == Finish::NONE {
        return light;
    }
    let lab = applied(&TO_LAB, applied(&TO_LMS, light).map(f32::cbrt));
    let c = lab[1].hypot(lab[2]);
    let to = compressed(c, f.compression);
    let turn = if f.bands > 0.0 { gathered(lab[2].atan2(lab[1]).to_degrees(), to, f.bands).to_radians() } else { 0.0 };
    if to == c && turn == 0.0 {
        return light;
    }
    let (a, b) = (lab[1] * to / c, lab[2] * to / c);
    let (sin, cos) = turn.sin_cos();
    let lms = applied(&FROM_LAB, [lab[0], a * cos - b * sin, a * sin + b * cos]).map(|v| v * v * v);
    applied(&FROM_LMS, lms)
}

/// One pixel of the print finished: its colours compressed and its hues drawn in; alpha kept.
pub fn finish(s: V4, f: &Finish) -> V4 {
    with_alpha(finished_light(rgb(s), f), s[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compressed_light(light: V3, k: f32) -> V3 {
        finished_light(light, &Finish { compression: k, bands: 0.0 })
    }

    fn lab(v: V3) -> V3 {
        applied(&TO_LAB, applied(&TO_LMS, v).map(f32::cbrt))
    }

    #[test]
    fn compression_eases_the_saturated_toward_a_ceiling_and_keeps_lightness_and_hue() {
        assert!((lab([1.0; 3])[0] - 1.0).abs() < 1e-3 && lab([1.0; 3])[1].hypot(lab([1.0; 3])[2]) < 1e-3, "white is white");
        let vivid = [0.8, 0.05, 0.1];
        let (before, after) = (lab(vivid), lab(compressed_light(vivid, 1.0)));
        let (c0, c1) = (before[1].hypot(before[2]), after[1].hypot(after[2]));
        assert!((after[0] - before[0]).abs() < 1e-4 && (after[2].atan2(after[1]) - before[2].atan2(before[1])).abs() < 1e-3);
        assert!((c1 - compressed(c0, 1.0)).abs() < 1e-4 && c1 < c0, "{c0} {c1}");
        // Under the threshold nothing moves, a grey and a pale colour included; past it, the ceiling holds every chroma.
        let pale = [0.5, 0.45, 0.42];
        assert!(lab(pale)[1].hypot(lab(pale)[2]) < COMPRESSION_THRESHOLD && compressed_light(pale, 2.5) == pale);
        assert!((1..100).all(|i| compressed(i as f32 * 0.01, 2.0) < COMPRESSION_THRESHOLD + COMPRESSION_WIDTH / 2.0));
        let rising: Vec<f32> = (0..200).map(|i| compressed(i as f32 * 0.005, 1.5)).collect();
        assert!(rising.windows(2).all(|w| w[1] >= w[0]), "monotone");
        // Twin: none at 0, and the excess at 1 eased, not cut.
        assert_eq!(compressed_light(vivid, 0.0), vivid);
        assert!(compressed(0.3, 1.0) > COMPRESSION_THRESHOLD + 0.05);
    }

    /// A hue of −180 to 180 under the bands, unwrapped along the wheel from −180.
    fn turned(h: f32, bands: f32) -> f32 {
        h + gathered(h, 0.2, bands)
    }

    #[test]
    fn neighbouring_hues_close_on_their_family_and_never_cross() {
        let wheel: Vec<f32> = (0..=3600).map(|i| i as f32 * 0.1 - 180.0).collect();
        for bands in [0.3, 1.0] {
            assert!(wheel.windows(2).all(|w| turned(w[1], bands) - turned(w[0], bands) > -1e-3), "{bands}: the hues keep their order");
            assert!(turned(-180.0, bands) + 360.0 - turned(180.0, bands) < 1e-3, "{bands}: the wheel closes");
        }
        // Two greens 40 degrees apart come within half of it; a centre and an edge stay.
        assert!(turned(172.0, 1.0) - turned(132.0, 1.0) < 20.0);
        for h in FAMILIES.iter().flatten() {
            assert!(gathered(*h, 0.2, 1.0).abs() < 1e-3, "{h}");
        }
        // Twin: a hue of the grain's chroma stays, and an amount past the whole crosses hues.
        assert_eq!(gathered(172.0, HUED_FROM, 1.0), 0.0);
        assert!(wheel.windows(2).any(|w| turned(w[1], 2.5) < turned(w[0], 2.5)));
    }

    #[test]
    fn the_bands_keep_lightness_and_chroma_and_leave_a_grey() {
        let f = Finish { compression: 0.0, bands: 1.0 };
        let leaf = [0.12, 0.4, 0.2];
        let (before, after) = (lab(leaf), lab(finished_light(leaf, &f)));
        assert!((after[0] - before[0]).abs() < 1e-4 && (after[1].hypot(after[2]) - before[1].hypot(before[2])).abs() < 1e-4);
        assert_eq!(finished_light([0.4; 3], &f), [0.4; 3]);
        // Twin: the leaf's hue moved.
        assert!((after[2].atan2(after[1]) - before[2].atan2(before[1])).abs() > 0.01, "{before:?} {after:?}");
    }
}
