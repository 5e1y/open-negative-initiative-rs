//! Colour sauce and Hue bands rest on none from format 113, on their paper's own from 115: a block's reset stored them at
//! their rest of the time, and such a photo takes today's as one storing neither does.

use super::chain::{COLOUR_LAWS_OFF_VERSION, PAPER_SAUCE_VERSION};
use crate::{ConversionMode, PipelineSettings};

/// Whether Colour sauce rested whole on `s`: on every digital photo, on a scanned negative but on a data sheet's paper and
/// ONI 1.6 Frontier.
fn sauce_rested_whole(s: &PipelineSettings) -> bool {
    let flat = |key: &str| key.starts_with("kodak-") || key.starts_with("fujifilm-crystal-") || key == "frontier-16";
    s.mode.is_digital() || !s.print_paper.is_some_and(|p| flat(p.key()))
}

/// `settings` of `version` with neither colour law stored where it lay at its rest, a value a hand moved kept.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < PAPER_SAUCE_VERSION {
        settings.print.colour_sauce = settings.print.colour_sauce.filter(|&v| v != 0.0);
        settings.print.hue_bands = settings.print.hue_bands.filter(|&v| v != 0.0);
    }
    if version >= COLOUR_LAWS_OFF_VERSION || !(settings.mode.is_digital() || settings.mode == ConversionMode::Negative) {
        return settings;
    }
    if sauce_rested_whole(&settings) {
        settings.print.colour_sauce = settings.print.colour_sauce.filter(|&v| v != 1.0);
    }
    settings.print.hue_bands = settings.print.hue_bands.filter(|&v| v != 1.0);
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaperStock;
    use crate::document::{Document, VERSION};

    /// Colour sauce and Hue bands as a photo of `mode` on `paper`, stored with them at `laid`, reads from `version`.
    fn read(mode: ConversionMode, paper: &'static str, laid: (f32, f32), version: i64) -> (Option<f32>, Option<f32>) {
        let mut s = PipelineSettings { print_paper: Some(PaperStock::of(paper)), ..PipelineSettings::rest(mode, true) };
        (s.print.colour_sauce, s.print.hue_bands) = (Some(laid.0), Some(laid.1));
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
                assert_eq!(read(mode, paper, laid, before), (None, None), "{mode:?} {paper} {laid:?}");
            }
            assert_eq!(read(mode, paper, (0.4, 0.7), before), (Some(0.4), Some(0.7)), "{mode:?} {paper}");
        }
        // Whole where it rested on none, the sauce is a hand's.
        for paper in ["kodak-endura-premier", "fujifilm-crystal-archive-digital-dpii", "frontier-16"] {
            assert_eq!(read(Negative, paper, (1.0, 1.0), before), (Some(1.0), None), "{paper}");
        }
        assert_eq!(read(Positive, "oni-default", (1.0, 1.0), before), (Some(1.0), Some(1.0)));
        // None stored before a paper laid its own is that paper's today.
        assert_eq!(read(Negative, "fujifilm-crystal-archive-digital-dpii", (0.0, 0.4), PAPER_SAUCE_VERSION - 1), (None, Some(0.4)));
        // Twin: whole in this format is a hand's.
        assert_eq!(read(Negative, "oni-default", (1.0, 0.0), VERSION), (Some(1.0), Some(0.0)));
    }
}
