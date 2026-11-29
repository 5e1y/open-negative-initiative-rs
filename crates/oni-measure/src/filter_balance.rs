//! `FilterBalance`: the print's light read by FFCC (`crate::ffcc`) on the rendered frame's unsaturated pixels, brought
//! onto grey by Temperature and Tint; Balance strength then doses it.

use oni_settings::tone::{Print, Tone};
use oni_settings::PipelineSettings;

/// The side the rendered frame is read at: the light is read on areas and their edges, not on grain.
pub const READ_SIDE: f64 = 480.0;

/// The Newton step's probe on each axis, and its most iterations.
pub const STEP: f32 = 0.02;
pub const ITERATIONS: usize = 8;

/// The three exposures the two axes write.
pub fn axes_to_filters(temperature: f32, tint: f32) -> [f32; 3] {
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

/// The most a pixel's brightest channel holds over its darkest and still shows the light: past it a surface shows its
/// dye, and one wide enough, a billiard's felt, reads as the light itself.
pub const SATURATION: f32 = 5.0;

/// A pixel the key reads the light by: printable, and no more saturated than `SATURATION`.
pub fn witness(p: [f32; 3]) -> bool {
    printable(p) && p[0].max(p[1]).max(p[2]) <= SATURATION * p[0].min(p[1]).min(p[2]).max(0.0)
}

/// Every pixel kept, the twin a check reads to see the dust it should leave out.
pub fn finite(p: [f32; 3]) -> bool {
    !p.iter().any(|v| v.is_nan()) && p[0].min(p[1]).min(p[2]).is_finite()
}

/// The settings a press reads: Lighting at rest but for its filters, so a press does not move with the light dialled.
pub fn unlit(s: &PipelineSettings) -> PipelineSettings {
    let mut out = s.clone();
    out.print = Print { red: s.print.red, green: s.print.green, blue: s.print.blue, ..Print::default() };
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
/// from zero on the frame as it renders, each step halved until the frame reads there and lies nearer grey.
pub fn grey(mut read: impl FnMut([f32; 2]) -> Option<[f32; 3]>, low: [f32; 2], high: [f32; 2]) -> Option<[f32; 2]> {
    let mut error = |e: [f32; 2]| -> Option<[f32; 2]> {
        let means = read(e)?;
        let green = means[1].max(1e-6);
        Some([(means[0].max(1e-6) / green).ln(), (means[2].max(1e-6) / green).ln()])
    };
    let size = |v: [f32; 2]| v[0].hypot(v[1]);
    let mut e = [0.0f32; 2];
    let mut here = error(e)?;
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
            if let Some(there) = error(next).filter(|there| size(*there) < size(here)) {
                landed = Some((next, there));
                break;
            }
            delta = delta.map(|d| d / 2.0);
        }
        let Some((next, there)) = landed else { break };
        (e, here) = (next, there);
    }
    Some(e)
}

/// The most times a step is halved before the walk stops where it stands.
pub const HALVINGS: usize = 6;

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
    fn a_saturated_surface_is_no_witness_of_the_light() {
        assert!(witness([0.3, 0.3, 0.3]) && witness([0.5, 0.3, 0.11]));
        // Twins: a billiard's felt, a black channel and a dust past white are left out.
        assert!(!witness([0.02, 0.07, 0.3]) && !witness([0.0, 0.2, 0.2]) && !witness([1.2, 1.1, 1.0]));
    }

    #[test]
    fn the_axes_round_trip_through_the_filters() {
        let f = axes_to_filters(0.42, -0.17);
        let (t, u) = filters_to_axes(f);
        assert!((t - 0.42).abs() < 1e-6 && (u + 0.17).abs() < 1e-6);
        assert!(!printable([1.0, 0.2, 0.2]) && printable([0.99, 0.2, 0.2]) && finite([5.0, 0.0, 0.0]));
    }
}
