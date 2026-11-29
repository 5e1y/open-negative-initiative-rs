//! The output clip, the only bound above in the chain, then the print's ends laid on the clipped light: a tone the clip or
//! the windows flattened stays flat, lifted or lowered whole.

use super::*;

/// The print's black and white, each channel's, the clipped light laid between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ends {
    pub black: V3,
    pub white: V3,
}

impl Ends {
    /// Pure black and pure white: the clip alone.
    pub const PURE: Ends = Ends { black: [0.0; 3], white: [1.0; 3] };

    pub fn rows(&self) -> Vec<V4> {
        vec![v3(self.black, 0.0), v3(self.white, 0.0)]
    }
}

/// The light clipped to [0, 1]; alpha kept.
pub fn output_clip(s: V4) -> V4 {
    output_ended(s, &Ends::PURE)
}

/// The light clipped to [0, 1], then laid between `e`'s black and white; alpha kept.
pub fn output_ended(s: V4, e: &Ends) -> V4 {
    with_alpha(map(rgb(s), |c, x| e.black[c] + clamp(x, 0.0, 1.0) * (e.white[c] - e.black[c])), s[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_lift_the_clipped_light_whole_and_keep_what_the_clip_flattened_flat() {
        let e = Ends { black: [0.01, 0.012, 0.011], white: [0.8, 0.75, 0.9] };
        assert_eq!(rgb(output_ended([0.0, 0.0, 0.0, 1.0], &e)), e.black);
        assert!((0..3).all(|c| (output_ended([1.0; 4], &e)[c] - e.white[c]).abs() < 1e-7));
        // Two blacks the windows crushed under nought, two whites burnt past 1: each pair lands on one value.
        assert_eq!(output_ended([-0.02, -0.3, -0.001, 1.0], &e), output_ended([-0.5, -0.01, -0.2, 1.0], &e));
        assert_eq!(output_ended([1.02, 1.3, 1.001, 1.0], &e), output_ended([1.5, 1.01, 1.2, 1.0], &e));
        // Twin: the ends laid before the clip tell the crushed tones apart.
        let before = |v: f32| clamp(e.black[0] + v * (e.white[0] - e.black[0]), 0.0, 1.0);
        assert!((before(-0.002) - before(-0.012)).abs() > 1e-3);
        assert_eq!(output_clip([1.4, -0.2, 0.5, 0.5]), [1.0, 0.0, 0.5, 0.5]);
    }
}
