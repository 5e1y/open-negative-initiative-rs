//! A photo a sidecar before format 42 kept read Exposure once on the print's curve: its distance from its rest
//! halved, so its render stays where it was. A slide keeps its own: projected, its film re-exposed, it reads no gear.

use super::chain::EXPOSURE_GEAR_VERSION;
use super::departure::former_rest;
use crate::PipelineSettings;
use crate::tone::Print;

/// The print's odds gain from format 42 took Exposure's distance from its rest twice.
pub const GEAR: f32 = 2.0;

/// The settings of an earlier format with Exposure in this format's units.
pub fn caught_up(version: i64, settings: PipelineSettings) -> PipelineSettings {
    if version >= EXPOSURE_GEAR_VERSION || settings.mode.is_slide() {
        return settings;
    }
    PipelineSettings { print: geared(settings.print, former_rest(settings.mode)), ..settings }
}

/// An earlier format's print, resting at `rest`, in format 42's units: what its curve took, undone of the gear.
pub fn geared(print: Print, rest: f32) -> Print {
    Print { exposure: rest + (print.exposure - rest) / GEAR, ..print }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn an_earlier_exposure_keeps_its_curve_and_a_rest_stays() {
        let older = EXPOSURE_GEAR_VERSION - 1;
        for mode in ConversionMode::ALL.into_iter().filter(|m| !m.is_slide()) {
            let r = former_rest(mode);
            let rest = PipelineSettings { print: Print { exposure: r, ..Print::default() }, ..PipelineSettings::rest(mode, true) };
            assert_eq!(caught_up(older, rest.clone()), rest, "{mode:?}: a rest stays");
            let mut lit = rest.clone();
            lit.print.exposure += 0.8;
            let moved = caught_up(older, lit.clone());
            assert!((r + GEAR * (moved.print.exposure - r) - lit.print.exposure).abs() < 1e-6, "{mode:?}");
            assert_eq!(PipelineSettings { print: Print { exposure: lit.print.exposure, ..moved.print }, ..moved.clone() }, lit, "nothing else moves");
            // Twin: a document of this format keeps its value, which a second pass would halve again.
            assert_eq!(caught_up(EXPOSURE_GEAR_VERSION, moved.clone()), moved);
            assert!((caught_up(older, moved.clone()).print.exposure - moved.print.exposure).abs() > 0.1);
        }
    }

    #[test]
    fn a_slide_of_an_earlier_format_keeps_its_exposure_as_its_projector_reads_it() {
        let older = EXPOSURE_GEAR_VERSION - 1;
        let mut slide = PipelineSettings::rest(ConversionMode::Positive, true);
        (slide.print.exposure, slide.print.highlights) = (0.98, 0.04);
        slide.print.set_filters([0.11, 0.09, -0.2]);
        assert_eq!(caught_up(older, slide.clone()), slide, "a slide's Lighting kept whole");
        // Twin: the same edit on a negative reads the print's gear, its distance from its rest halved.
        let negative = PipelineSettings { mode: ConversionMode::Negative, ..slide.clone() };
        let r = former_rest(ConversionMode::Negative);
        assert!((caught_up(older, negative).print.exposure - (r + (0.98 - r) / GEAR)).abs() < 1e-6);
    }
}
