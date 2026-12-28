//! Format 110 rests a scanned colour negative on Colour sauce and Hue bands: a photo converted before it keeps its colours,
//! one not converted yet has none to keep and takes them, or it would read as one a hand moved off its rest.

use super::chain::COLOUR_SAUCE_VERSION;
use crate::PipelineSettings;
use crate::tone::Print;

/// `settings` of `version`, on their mode's print where nothing converted them yet.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < COLOUR_SAUCE_VERSION && unconverted(&settings) {
        settings.print = Print::rest(settings.mode);
    }
    settings
}

/// Whether no roll measured the photo and no hand lit it.
fn unconverted(s: &PipelineSettings) -> bool {
    let rest = PipelineSettings::rest(s.mode, s.decoded_from_mosaic);
    s.roll_reference.is_none() && s.print == Print::default() && s.levels == rest.levels && s.gains == rest.gains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn a_photo_converted_before_keeps_its_colours_and_an_untouched_one_rests() {
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let older = PipelineSettings { print: Print::default(), ..rest.clone() };
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION - 1, older.clone()), rest);
        let mut lit = older.clone();
        lit.print.exposure = 0.5;
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION - 1, lit.clone()), lit);
        // Twin: a photo of this format laid at none stays there, and a digital one rests on none.
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION, older.clone()), older);
        let digital = PipelineSettings::rest(ConversionMode::Digital, true);
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION - 1, digital.clone()), digital);
    }

    #[test]
    fn a_mode_taken_lays_its_own_rest_and_keeps_a_hand_s_amount() {
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        assert_eq!(rest.carried(ConversionMode::Digital).print, Print::default());
        assert_eq!(rest.carried(ConversionMode::Monochrome).carried(ConversionMode::Negative).print, rest.print);
        // Twin: an amount laid by hand goes along.
        let mut held = rest.clone();
        held.print.colour_sauce = 0.4;
        assert_eq!(held.carried(ConversionMode::Digital).print.colour_sauce, 0.4);
    }
}
