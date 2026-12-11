//! `FilterBalance`: the print's light read by FFCC (`crate::ffcc`) on the rendered frame's unsaturated pixels, brought
//! onto grey by Temperature and Tint; Balance strength then doses it.

use oni_settings::tone::{Print, Tone};
use oni_settings::PipelineSettings;

/// The side the rendered frame is read at: the light is read on areas and their edges, not on grain.
pub const READ_SIDE: f64 = 480.0;

/// The Newton step's probe on each axis, and its most iterations: a halved step takes more of them.
pub const STEP: f32 = 0.02;
pub(crate) const ITERATIONS: usize = 16;

/// The three exposures the two axes write.
pub(crate) fn axes_to_filters(temperature: f32, tint: f32) -> [f32; 3] {
    let (a, b) = (Print::TEMPERATURE_AXIS, Print::TINT_AXIS);
    [temperature * a[0] + tint * b[0], temperature * a[1] + tint * b[1], temperature * a[2] + tint * b[2]]
}

/// `Print.temperature` and `Print.tint` read off three exposures.
pub fn filters_to_axes(f: [f32; 3]) -> (f32, f32) {
    (f[0] - f[2], (f[0] + f[2]) / 2.0 - f[1])
}

/// A pixel the print can show; a dust past white rides through the filters and pulls the light its way.
pub fn printable(p: [f32; 3]) -> bool {
    p.iter().all(|v| *v < 1.0) && finite(p)
}

/// The most a pixel's brightest channel holds over its darkest and still shows the light, whatever the cast: past it a
/// surface shows its dye, and one wide enough, a billiard's felt, reads as the light itself.
pub const SATURATION: f32 = 5.0;

/// How far, in log chroma, a pixel past `SATURATION` may lie from a lamp's or a sky's light and still show it.
pub(crate) const LOCUS_BAND: f32 = 0.8;

/// A pixel the key reads the light by: printable, and within `SATURATION` of grey or within `LOCUS_BAND` of a light on
/// the Planckian locus, from a sodium lamp's 1667 K to a blue sky's 25000 K, whose greys lie far past five to one.
pub fn witness(p: [f32; 3]) -> bool {
    let (low, high) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
    printable(p) && low > 0.0 && (high <= SATURATION * low || locus::near((p[1] / p[0]).ln(), (p[1] / p[2]).ln()))
}

mod locus {
    use std::sync::OnceLock;

    /// The table's side and the log chroma it spans either way, u = ln(g / r) and v = ln(g / b).
    const SIDE: usize = 256;
    const SPAN: f32 = 4.0;

    /// The Planckian locus in linear Rec. 2020, D65 grey, at `kelvin` (Kim et al. 2002's cubic splines of CIE xy).
    fn at(kelvin: f32) -> (f32, f32) {
        let t = f64::from(kelvin);
        let x = if t < 4000.0 {
            -0.266_123_9e9 / t.powi(3) - 0.234_358_9e6 / t.powi(2) + 0.877_695_6e3 / t + 0.179_910
        } else {
            -3.025_846_9e9 / t.powi(3) + 2.107_037_9e6 / t.powi(2) + 0.222_634_7e3 / t + 0.240_390
        };
        let y = if t < 2222.0 {
            -1.106_381_4 * x.powi(3) - 1.348_110_20 * x.powi(2) + 2.185_558_32 * x - 0.202_196_83
        } else if t < 4000.0 {
            -0.954_947_6 * x.powi(3) - 1.374_185_93 * x.powi(2) + 2.091_370_15 * x - 0.167_488_67
        } else {
            3.081_758_0 * x.powi(3) - 5.873_386_70 * x.powi(2) + 3.751_129_97 * x - 0.370_014_83
        };
        let xyz = [x / y, 1.0, (1.0 - x - y) / y];
        let m = [[1.716_651_2, -0.355_670_8, -0.253_366_3], [-0.666_684_4, 1.616_481_2, 0.015_768_5], [0.017_639_9, -0.042_770_6, 0.942_103_1]];
        let rgb: [f64; 3] = std::array::from_fn(|r| m[r][0] * xyz[0] + m[r][1] * xyz[1] + m[r][2] * xyz[2]);
        ((rgb[1] / rgb[0]).ln() as f32, (rgb[1] / rgb[2]).ln() as f32)
    }

    /// Each cell of the table, whether it lies within `LOCUS_BAND` of the locus drawn as 48 segments.
    fn table() -> &'static [bool] {
        static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
        TABLE.get_or_init(|| {
            let points: Vec<(f32, f32)> = (0..=48).map(|i| at(1667.0 * (25_000.0f32 / 1667.0).powf(i as f32 / 48.0))).collect();
            let cell = |i: usize| -SPAN + (i as f32 + 0.5) * 2.0 * SPAN / SIDE as f32;
            (0..SIDE * SIDE)
                .map(|k| {
                    let (u, v) = (cell(k / SIDE), cell(k % SIDE));
                    points.windows(2).any(|w| {
                        let ((au, av), (bu, bv)) = (w[0], w[1]);
                        let (du, dv) = (bu - au, bv - av);
                        let t = (((u - au) * du + (v - av) * dv) / (du * du + dv * dv)).clamp(0.0, 1.0);
                        (u - au - t * du).hypot(v - av - t * dv) <= super::LOCUS_BAND
                    })
                })
                .collect()
        })
    }

    /// Whether a chroma lies within the band; past the table's span, never.
    pub fn near(u: f32, v: f32) -> bool {
        let index = |x: f32| ((x + SPAN) / (2.0 * SPAN) * SIDE as f32).floor();
        let (i, j) = (index(u), index(v));
        (0.0..SIDE as f32).contains(&i) && (0.0..SIDE as f32).contains(&j) && table()[i as usize * SIDE + j as usize]
    }
}

/// Every pixel kept, the twin a check reads to see the dust it should leave out.
pub fn finite(p: [f32; 3]) -> bool {
    !p.iter().any(|v| v.is_nan()) && p[0].min(p[1]).min(p[2]).is_finite()
}

/// The settings a press reads: the photo before Lighting, its filters alone laid, and before its paper, which prints past
/// Lighting, as Auto White Point reads it; a press moves neither with the light dialled nor with the paper.
pub fn unlit(s: &PipelineSettings) -> PipelineSettings {
    let mut out = s.clone();
    out.print = Print { red: s.print.red, green: s.print.green, blue: s.print.blue, ..Print::default() };
    out.print_paper = None;
    out
}

/// The three filters written as the press writes them, each a bare exposure.
pub fn filtered(s: &mut PipelineSettings, f: [f32; 3]) {
    s.print.red = Tone::exposure(f[0]);
    s.print.green = Tone::exposure(f[1]);
    s.print.blue = Tone::exposure(f[2]);
}

/// The full correction: Temperature and Tint bringing the light `read` returns onto grey, Newton on the kernel's own
/// output; none in monochrome.
pub fn filters(monochrome: bool, mut read: impl FnMut([f32; 3]) -> Option<[f32; 3]>) -> Option<[f32; 3]> {
    if monochrome {
        return Some([0.0; 3]);
    }
    let low = [Print::TEMPERATURE_RANGE.0, Print::TINT_RANGE.0];
    let high = [Print::TEMPERATURE_RANGE.1, Print::TINT_RANGE.1];
    let e = grey(|e| read(axes_to_filters(e[0], e[1])), low, high)?;
    Some(axes_to_filters(e[0], e[1]))
}

/// The two axes, held to `low`…`high`, that bring red and blue of the light read through `read` onto green: Newton
/// from zero on the frame as it renders, a step halved until the frame reads there; the nearest grey it read wins.
pub fn grey(mut read: impl FnMut([f32; 2]) -> Option<[f32; 3]>, low: [f32; 2], high: [f32; 2]) -> Option<[f32; 2]> {
    let mut error = |e: [f32; 2]| -> Option<[f32; 2]> {
        let means = read(e)?;
        let green = means[1].max(1e-6);
        Some([(means[0].max(1e-6) / green).ln(), (means[2].max(1e-6) / green).ln()])
    };
    let size = |v: [f32; 2]| v[0].hypot(v[1]);
    let mut e = [0.0f32; 2];
    let mut here = error(e)?;
    // A walk crosses farther from grey before it nears it: a lamp-lit night reads near grey on its few white-lit pixels.
    let mut best = (size(here), e);
    for _ in 0..ITERATIONS {
        if !(here[0].abs() > 1e-4 || here[1].abs() > 1e-4) {
            break;
        }
        let (Some(t), Some(u)) = (error([e[0] + STEP, e[1]]), error([e[0], e[1] + STEP])) else { break };
        let dt = [(t[0] - here[0]) / STEP, (t[1] - here[1]) / STEP];
        let du = [(u[0] - here[0]) / STEP, (u[1] - here[1]) / STEP];
        let det = dt[0] * du[1] - du[0] * dt[1];
        if !(det.abs() > 1e-8) {
            break;
        }
        let mut delta = [(du[0] * here[1] - here[0] * du[1]) / det, (dt[1] * here[0] - dt[0] * here[1]) / det];
        // A reading whose prior holds it short of the cast asks a long step, which can reach where no pixel is read.
        let mut landed = None;
        for _ in 0..HALVINGS {
            // Held at the track's stop, never refused: a cast past it still moves as far as it can.
            let next = [(e[0] + delta[0]).max(low[0]).min(high[0]), (e[1] + delta[1]).max(low[1]).min(high[1])];
            if let Some(there) = error(next) {
                landed = Some((next, there));
                break;
            }
            delta = delta.map(|d| d / 2.0);
        }
        let Some((next, there)) = landed else { break };
        (e, here) = (next, there);
        if size(here) < best.0 {
            best = (size(here), e);
        }
    }
    Some(best.1)
}

/// The most times a step is halved before the walk stops where it stands, its nearest grey kept.
pub(crate) const HALVINGS: usize = 6;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newton_lands_a_linear_cast_on_grey_and_monochrome_takes_nothing() {
        // A frame whose means move by exp of each filter: the press must undo the cast exactly.
        let cast = [0.3f32, 0.0, -0.2];
        let read = |f: [f32; 3]| Some([0, 1, 2].map(|c| 0.4 * (cast[c] + f[c]).exp()));
        let found = filters(false, read).unwrap();
        let means = read(found).unwrap();
        assert!((means[0] / means[1] - 1.0).abs() < 1e-4 && (means[2] / means[1] - 1.0).abs() < 1e-4, "{means:?}");
        assert!((found[0] + found[1] + found[2]).abs() < 1e-6, "no common part: {found:?}");
        assert_eq!(filters(true, read), Some([0.0; 3]));
        // Twin: left at zero the same frame stays parted.
        let bare = read([0.0; 3]).unwrap();
        assert!((bare[0] / bare[1] - 1.0).abs() > 0.1);
    }

    #[test]
    fn a_step_past_where_the_frame_reads_is_halved_until_it_reads() {
        // A reading held short of the cast, as a prior holds it, which reads nothing past a Temperature of 0.6.
        let read = |e: [f32; 2]| (e[0].abs() < 0.6).then(|| [(0.3 * ((0.4 - e[0]) / 0.3).tanh()).exp(), 1.0, (0.2 - e[1]).exp()]);
        let found = grey(read, [-4.0, -4.0], [4.0, 4.0]).expect("the walk stays where the frame reads");
        assert!((found[0] - 0.4).abs() < 1e-3 && (found[1] - 0.2).abs() < 1e-3, "{found:?}");
        // Twin: the first full step lands where nothing reads.
        let (here, ahead) = (read([0.0, 0.0]).unwrap()[0].ln(), read([STEP, 0.0]).unwrap()[0].ln());
        assert!((-here / ((ahead - here) / STEP)).abs() > 0.6, "the first step stays inside: no halving was needed");
        assert!(grey(|_| None, [-4.0, -4.0], [4.0, 4.0]).is_none(), "a frame that reads nothing has no balance");
    }

    #[test]
    fn a_saturated_surface_is_no_witness_of_the_light_and_a_lamps_grey_is() {
        assert!(witness([0.3, 0.3, 0.3]) && witness([0.5, 0.3, 0.11]));
        // A grey under a sodium lamp, past five to one, still shows a light; a billiard's felt and a dust past white do not.
        let sodium = [0.5, 0.33, 0.06];
        assert!(witness(sodium) && sodium[0] > 5.0 * sodium[2]);
        assert!(!witness([0.02, 0.07, 0.3]) && !witness([0.0, 0.2, 0.2]) && !witness([1.2, 1.1, 1.0]));
        // Twin: as saturated a colour where no light lies, a green, is no witness; a green cast under five to one is.
        assert!(!witness([sodium[2], sodium[0], sodium[1]]) && witness([0.2, 0.45, 0.3]));
    }

    #[test]
    fn the_axes_round_trip_through_the_filters() {
        let f = axes_to_filters(0.42, -0.17);
        let (t, u) = filters_to_axes(f);
        assert!((t - 0.42).abs() < 1e-6 && (u + 0.17).abs() < 1e-6);
        assert!(!printable([1.0, 0.2, 0.2]) && printable([0.99, 0.2, 0.2]) && finite([5.0, 0.0, 0.0]));
    }
}
