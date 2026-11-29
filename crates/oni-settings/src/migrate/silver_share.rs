//! A black and white photo developed its Contrast on the C-41 sheets' mean curve; from format 92 on its window's share as a
//! colour photo's: its Contrast moves to the value whose print lies nearest, Lighting's other moves laying alike on both.

use super::chain::SILVER_SHARE_VERSION;
use crate::PipelineSettings;
use crate::tone::Print;

/// The first format ONI 2.0 wrote; an older photo stands on a legacy print, which reads the sheets' curve still.
const FIRST_OF_2_0: i64 = 44;

/// Contrast on the share nearest the former Contrast's print at each tenth from -0.5 to 2, a scanned roll at rest and a
/// photo on a black and white film, fitted on the luma of the window's tones (`oni-pipeline` tests/silver_share.rs).
pub const SCANNED: [f32; 26] = [
    -0.6765, -0.5622, -0.4358, -0.2996, -0.1536, 0.0, 0.1597, 0.3239, 0.4887, 0.6524, 0.8086, 0.9651, 1.1114, 1.2527, 1.3979, 1.5514, 1.71,
    1.8852, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0,
];
pub const DIGITAL: [f32; 26] = [
    -0.99, -0.7838, -0.5789, -0.3801, -0.1864, 0.0, 0.1789, 0.3509, 0.515, 0.6732, 0.8246, 0.9736, 1.1205, 1.262, 1.4071, 1.559, 1.7207,
    1.8933, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0, 2.0,
];

/// The Contrast rail a black and white photo of formats 44 to 91 held, the tables' first node at its foot.
pub const FORMER_FOOT: f32 = -0.5;

/// The Contrast on the share nearest `contrast` on the sheets' curve, along `table`.
pub fn nearest(table: &[f32; 26], contrast: f32) -> f32 {
    let at = ((contrast - FORMER_FOOT) / 0.1).clamp(0.0, 25.0);
    let (i, t) = ((at.floor() as usize).min(24), at - at.floor().min(24.0));
    (table[i] + (table[i + 1] - table[i]) * t).clamp(Print::CONTRAST_RANGE.0, Print::CONTRAST_RANGE.1)
}

/// `settings` of `version`, a black and white photo of ONI 2.0 off a legacy print its Contrast carried onto the share.
pub fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    let carried = (FIRST_OF_2_0..SILVER_SHARE_VERSION).contains(&version) && settings.is_monochrome() && settings.legacy().is_none();
    if carried && settings.print.contrast != 0.0 {
        let table = if settings.film().is_some() { &DIGITAL } else { &SCANNED };
        settings.print.contrast = nearest(table, settings.print.contrast);
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConversionMode, LegacyMachine, LegacyPrint};

    fn contrasted(mode: ConversionMode, contrast: f32) -> PipelineSettings {
        let mut s = PipelineSettings::rest(mode, true);
        s.print.contrast = contrast;
        s
    }

    #[test]
    fn a_black_and_white_photo_of_2_0_takes_the_contrast_nearest_its_print_and_no_other_does() {
        let before = SILVER_SHARE_VERSION - 1;
        let mono = caught_up(before, contrasted(ConversionMode::Monochrome, 0.5));
        assert!((mono.print.contrast - 0.8086).abs() < 1e-4, "{}", mono.print.contrast);
        assert!((caught_up(before, contrasted(ConversionMode::Monochrome, 0.55)).print.contrast - 0.8869).abs() < 1e-3, "between two tenths");
        assert_eq!(caught_up(before, contrasted(ConversionMode::Monochrome, 1.9)).print.contrast, 2.0, "held on the track");
        // Twins: a colour photo, a legacy print, a photo of this format and one older than 2.0 keep their Contrast.
        assert_eq!(caught_up(before, contrasted(ConversionMode::Negative, 0.5)).print.contrast, 0.5);
        let mut legacy = contrasted(ConversionMode::Monochrome, 0.5);
        legacy.legacy_print = Some(LegacyPrint { machine: LegacyMachine::Frontier, d: 0, c: 0, m: 0, y: 0, w: 0, laid: true });
        assert_eq!(caught_up(before, legacy).print.contrast, 0.5);
        assert_eq!(caught_up(SILVER_SHARE_VERSION, contrasted(ConversionMode::Monochrome, 0.5)).print.contrast, 0.5);
        assert_eq!(caught_up(FIRST_OF_2_0 - 1, contrasted(ConversionMode::Monochrome, 0.5)).print.contrast, 0.5);
        assert_eq!(nearest(&SCANNED, 0.0), 0.0, "a Contrast at rest stays at rest");
    }
}
