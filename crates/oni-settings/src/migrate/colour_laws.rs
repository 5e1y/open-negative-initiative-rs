//! Colour sauce and Hue bands rest on none from format 113: a block's reset stored them whole where they rested so, and
//! such a photo takes none as one storing neither does.

use super::chain::COLOUR_LAWS_OFF_VERSION;
use crate::{ConversionMode, PipelineSettings};

/// Whether Colour sauce rested whole on `s`: on every digital photo, on a scanned negative but on a data sheet's paper and
/// ONI 1.6 Frontier.
fn sauce_rested_whole(s: &PipelineSettings) -> bool {
    let flat = |key: &str| key.starts_with("kodak-") || key.starts_with("fujifilm-crystal-") || key == "frontier-16";
    s.mode.is_digital() || !s.print_paper.is_some_and(|p| flat(p.key()))
}

/// `settings` of `version` with both colour laws at none where they lay whole by rest, a value a hand moved kept.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version >= COLOUR_LAWS_OFF_VERSION || !(settings.mode.is_digital() || settings.mode == ConversionMode::Negative) {
        return settings;
    }
    if settings.print.colour_sauce == 1.0 && sauce_rested_whole(&settings) {
        settings.print.colour_sauce = 0.0;
    }
    if settings.print.hue_bands == 1.0 {
        settings.print.hue_bands = 0.0;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaperStock;
    use crate::document::{Document, VERSION};

    /// Colour sauce and Hue bands as a photo of `mode` on `paper`, stored with them at `laid`, reads from `version`.
    fn read(mode: ConversionMode, paper: &'static str, laid: (f32, f32), version: i64) -> (f32, f32) {
        let mut s = PipelineSettings { print_paper: Some(PaperStock::of(paper)), ..PipelineSettings::rest(mode, true) };
        (s.print.colour_sauce, s.print.hue_bands) = laid;
        let mut value = serde_json::to_value(Document::of(s)).unwrap();
        value["version"] = version.into();
        let print = crate::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings.print;
        (print.colour_sauce, print.hue_bands)
    }

    #[test]
    fn a_photo_stored_before_takes_neither_law_and_keeps_what_a_hand_moved() {
        use ConversionMode::{Digital, Negative, Positive};
        let before = COLOUR_LAWS_OFF_VERSION - 1;
        for (mode, paper) in [(Negative, "oni-default"), (Negative, "fujifilm-frontier-sp-3000"), (Digital, "oni-default"), (Digital, "kodak-endura-premier")] {
            for laid in [(0.0, 0.0), (1.0, 1.0)] {
                assert_eq!(read(mode, paper, laid, before), (0.0, 0.0), "{mode:?} {paper} {laid:?}");
            }
            assert_eq!(read(mode, paper, (0.4, 0.7), before), (0.4, 0.7), "{mode:?} {paper}");
        }
        // Whole where it rested on none, the sauce is a hand's.
        for paper in ["kodak-endura-premier", "fujifilm-crystal-archive-digital-dpii", "frontier-16"] {
            assert_eq!(read(Negative, paper, (1.0, 1.0), before), (1.0, 0.0), "{paper}");
        }
        assert_eq!(read(Positive, "oni-default", (1.0, 1.0), before), (1.0, 1.0));
        // Twin: whole in this format is a hand's.
        assert_eq!(read(Negative, "oni-default", (1.0, 1.0), VERSION), (1.0, 1.0));
    }
}
