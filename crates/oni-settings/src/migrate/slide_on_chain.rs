//! A slide before format 93 was projected or kept on a legacy print; it is read on a negative's chain now, its edits kept
//! as stored, on ONI Flat, and a digital photo on a reversal film reads its scan through its stock's windows on a positive's axis.

use super::chain::SLIDE_ON_CHAIN_VERSION;
use crate::PipelineSettings;
use crate::axis::density_axis;
use crate::levels::Levels;

/// `settings` of `version` in this format: a slide, scanned or a digital photo's on a reversal film, on no paper and no
/// legacy print.
pub fn caught_up(version: i64, settings: PipelineSettings) -> PipelineSettings {
    if version >= SLIDE_ON_CHAIN_VERSION || !settings.reads_positive() {
        return settings;
    }
    let read = match settings.film() {
        Some(f) => settings.on_stock(f.stock),
        None => ceiling_rested(settings),
    };
    PipelineSettings { print_paper: None, legacy_print: None, ..read }
}

/// A scanned slide on its former rest, the axis' base, read on a negative's ceiling: each window's black on that rest
/// laid on the new one's, every other value kept.
fn ceiling_rested(s: PipelineSettings) -> PipelineSettings {
    let (former, rest) = (density_axis::base(), density_axis::rest(s.decoded_from_mosaic, s.mode));
    if s.density_ceiling != former || rest == former {
        return s;
    }
    let (was, now) = (Levels::resting_black(s.mode, former), Levels::resting_black(s.mode, rest));
    let mut out = PipelineSettings { density_ceiling: rest, ..s };
    for w in [&mut out.levels.red, &mut out.levels.green, &mut out.levels.blue] {
        if w.black == was {
            w.set_black(now);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConversionMode, LegacyPrint, PaperStock, VirtualStock};

    #[test]
    fn a_slide_of_an_earlier_format_keeps_its_edits_on_oni_flat() {
        let older = SLIDE_ON_CHAIN_VERSION - 1;
        let mut slide = PipelineSettings::rest(ConversionMode::Positive, true);
        (slide.print.exposure, slide.gains.stops, slide.print_paper) = (0.98, [-0.14, 0.0, -0.28], Some(PaperStock::ONI_DEFAULT));
        assert_eq!(caught_up(older, slide.clone()), PipelineSettings { print_paper: None, ..slide.clone() });
        // A mosaic slide on the former rest, the axis' base, reads a negative's ceiling, its black at rest with it.
        let based = PipelineSettings { density_ceiling: density_axis::base(), levels: crate::levels::LevelsSet::neutral(ConversionMode::Positive, density_axis::base()), ..slide.clone() };
        let read = caught_up(older, based.clone());
        assert_eq!((read.density_ceiling, read.levels), (density_axis::MOSAIC_REST, slide.levels), "on a mosaic's rest");
        // Twin: a black the hand moved stays, and so does a ceiling set by hand.
        let mut moved = based.clone();
        moved.levels.red.black = 1.3;
        assert_eq!(caught_up(older, moved).levels.red.black, 1.3);
        assert_eq!(caught_up(older, PipelineSettings { density_ceiling: 2.6, ..based }).density_ceiling, 2.6);
        let digital = PipelineSettings { print_paper: Some(PaperStock::ONI_DEFAULT), ..PipelineSettings::rest(ConversionMode::Digital, true) };
        let velvia = VirtualStock::of("fujifilm-velvia-100");
        let mut on_slide = PipelineSettings { print_paper: Some(PaperStock::ONI_DEFAULT), ..digital.picking(velvia) };
        on_slide.levels = PipelineSettings::rest(ConversionMode::Negative, true).levels;
        let read = caught_up(older, on_slide);
        assert_eq!((read.print_paper, read.levels), (None, velvia.levels()), "a digital photo on a reversal film reads as a slide");
        let kept = PipelineSettings { legacy_print: Some(LegacyPrint::default()), ..slide.clone() };
        assert_eq!(caught_up(older, kept).legacy_print, None, "a slide kept on a legacy print");
        // Twins: a negative keeps its paper and its legacy print, and a slide of this format keeps the paper it names.
        assert_eq!(caught_up(older, digital.clone()), digital);
        let negative = PipelineSettings { legacy_print: Some(LegacyPrint::default()), ..PipelineSettings::rest(ConversionMode::Negative, true) };
        assert_eq!(caught_up(older, negative.clone()), negative);
        assert_eq!(caught_up(SLIDE_ON_CHAIN_VERSION, slide.clone()), slide);
    }
}
