//! Format 110 rests a scanned colour negative on Colour sauce and Hue bands: every older document takes both whole,
//! converted or not, as no earlier format held an amount a hand could have laid.

use super::chain::COLOUR_SAUCE_VERSION;
use crate::PipelineSettings;
use crate::tone::Print;

/// `settings` of `version` on their mode's two amounts, their own print kept.
pub fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < COLOUR_SAUCE_VERSION {
        let Print { colour_sauce, hue_bands, .. } = Print::rest(settings.mode);
        settings.print = Print { colour_sauce, hue_bands, ..settings.print };
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn a_photo_converted_before_takes_both_and_keeps_its_own_light() {
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let mut lit = PipelineSettings { print: Print::default(), ..rest.clone() };
        lit.print.exposure = 0.5;
        let print = Print { exposure: 0.5, ..rest.print };
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION - 1, lit.clone()), PipelineSettings { print, ..lit.clone() });
        // Twin: a photo of this format laid at none by hand stays there, and a digital one rests on none.
        assert_eq!(caught_up(COLOUR_SAUCE_VERSION, lit.clone()), lit);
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
