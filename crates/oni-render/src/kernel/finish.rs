//! The print's finish, past the paper or the pure inversion: its saturated colours compressed toward a ceiling in Oklab,
//! lightness and hue kept, then its ends, the black and the white the print's light is laid between.

use super::*;

/// The Oklab chroma under which compression moves nothing, past the greens, skies and skins of a photo at rest
/// (their ninth decile 0.08 to 0.12), and the width the excess over it is compressed on.
pub const COMPRESSION_THRESHOLD: f32 = 0.10;
pub const COMPRESSION_WIDTH: f32 = 0.10;

const TO_LMS: [V3; 3] = [[0.616_688_44, 0.360_159_07, 0.023_043_294], [0.265_140_2, 0.635_856_5, 0.099_030_234], [0.100_150_645, 0.204_004_32, 0.696_324_7]];
const FROM_LMS: [V3; 3] = [[2.140_140_4, -1.246_355_9, 0.106_431_726], [-0.884_832_45, 2.163_172_7, -0.278_361_6], [-0.048_579_058, -0.454_490_9, 1.502_356_3]];
const TO_LAB: [V3; 3] = [[0.210_454_26, 0.793_617_8, -0.004_072_047], [1.977_998_5, -2.428_592_2, 0.450_593_7], [0.025_904_037, 0.782_771_77, -0.808_675_77]];
const FROM_LAB: [V3; 3] = [[1.0, 0.396_337_8, 0.215_803_76], [1.0, -0.105_561_34, -0.063_854_175], [1.0, -0.089_484_18, -1.291_485_5]];

/// The finish: how hard the saturated colours are compressed, and each channel's black and white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    pub compression: f32,
    pub black: V3,
    pub white: V3,
}

impl Finish {
    /// No compression, the print's light laid on pure black and pure white.
    pub const NONE: Finish = Finish { compression: 0.0, black: [0.0; 3], white: [1.0; 3] };

    pub fn rows(&self) -> Vec<V4> {
        vec![v3(self.black, self.compression), v3(self.white, 0.0)]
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

/// A light in linear Rec. 2020 with its Oklab chroma compressed by `k`, its lightness and hue kept.
pub fn compressed_light(light: V3, k: f32) -> V3 {
    if k <= 0.0 {
        return light;
    }
    let lab = applied(&TO_LAB, applied(&TO_LMS, light).map(f32::cbrt));
    let c = lab[1].hypot(lab[2]);
    let to = compressed(c, k);
    if to == c {
        return light;
    }
    let lms = applied(&FROM_LAB, [lab[0], lab[1] * to / c, lab[2] * to / c]).map(|v| v * v * v);
    applied(&FROM_LMS, lms)
}

/// One pixel of the print finished: compressed, then laid between its black and its white; alpha kept.
pub fn finish(s: V4, f: &Finish) -> V4 {
    let light = compressed_light(rgb(s), f.compression);
    with_alpha(map(light, |c, v| f.black[c] + v * (f.white[c] - f.black[c])), s[3])
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn the_lifts_lay_the_print_between_its_black_and_its_white() {
        let f = Finish { compression: 0.0, black: [0.01, 0.012, 0.011], white: [0.8, 0.75, 0.9] };
        assert_eq!(rgb(finish([0.0, 0.0, 0.0, 1.0], &f)), f.black);
        assert!((0..3).all(|c| (finish([1.0; 4], &f)[c] - f.white[c]).abs() < 1e-7));
        // Twin: no finish passes the light as it is.
        assert_eq!(finish([0.3, 0.2, 0.1, 0.5], &Finish::NONE), [0.3, 0.2, 0.1, 0.5]);
    }
}
