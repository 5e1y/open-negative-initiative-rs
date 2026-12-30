//! A digital photo rests on lifted blacks and a round vignette from format 111: one stored before takes each value it left
//! on the former rest there, so every photo stands on the same departure.

use super::chain::DIGITAL_RESTS_VERSION;
use crate::PipelineSettings;
use crate::blocks::Vignette;
use crate::tone::Print;

/// `settings` of `version` with a digital photo's former rests on today's, a value a hand moved kept.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version >= DIGITAL_RESTS_VERSION || !settings.mode.is_digital() {
        return settings;
    }
    let former = Vignette::default();
    if settings.vignette.reach == former.reach {
        settings.vignette.reach = Vignette::DIGITAL.reach;
    }
    if settings.vignette.circular == former.circular {
        settings.vignette.circular = Vignette::DIGITAL.circular;
    }
    if settings.print.black_lift == 0.0 {
        settings.print.black_lift = Print::DIGITAL_BLACK_LIFT;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;
    use crate::document::{Document, VERSION};

    fn read(s: &PipelineSettings, version: i64) -> PipelineSettings {
        let mut value = serde_json::to_value(Document::of(s.clone())).unwrap();
        value["version"] = version.into();
        crate::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings
    }

    /// A photo of `mode` as format 110 left it at rest, a vignette laid on it.
    fn stored(mode: ConversionMode) -> PipelineSettings {
        let mut s = PipelineSettings::rest(mode, true);
        s.vignette = Vignette { stops: -1.0, ..Vignette::default() };
        s.print.black_lift = 0.0;
        s
    }

    #[test]
    fn a_digital_photo_stored_before_takes_the_new_rests_and_keeps_what_a_hand_moved() {
        let s = stored(ConversionMode::Digital);
        let now = read(&s, DIGITAL_RESTS_VERSION - 1);
        assert_eq!((now.vignette, now.print.black_lift), (Vignette { stops: -1.0, ..Vignette::DIGITAL }, Print::DIGITAL_BLACK_LIFT));
        let mut moved = s.clone();
        (moved.vignette.reach, moved.print.black_lift) = (0.4, 0.02);
        let kept = read(&moved, DIGITAL_RESTS_VERSION - 1);
        assert_eq!((kept.vignette.reach, kept.print.black_lift), (0.4, 0.02));
        // Twins: one of this format reads as stored, pure blacks and an oval included, and a scan keeps its own rests.
        assert_eq!(read(&s, VERSION), s);
        let scan = stored(ConversionMode::Negative);
        let still = read(&scan, DIGITAL_RESTS_VERSION - 1);
        assert_eq!((still.vignette, still.print.black_lift), (scan.vignette, 0.0));
    }
}
