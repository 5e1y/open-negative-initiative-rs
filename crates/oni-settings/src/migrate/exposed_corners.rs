//! The vignette counts as Exposure does from format 101: what darkened the corners above 0 darkens them below it.

use super::chain::EXPOSED_CORNERS_VERSION;
use crate::PipelineSettings;

/// `settings` of `version` with its vignette in Exposure's sense, those of this format as stored.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < EXPOSED_CORNERS_VERSION {
        settings.vignette.stops = 0.0 - settings.vignette.stops;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, VERSION};

    fn read(stops: f32, version: i64) -> f32 {
        let mut s = PipelineSettings::default();
        s.vignette.stops = stops;
        let mut value = serde_json::to_value(Document::of(s)).unwrap();
        value["version"] = version.into();
        crate::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings.vignette.stops
    }

    #[test]
    fn a_vignette_stored_before_keeps_its_corners_dark_or_light() {
        for stops in [1.5, -0.75] {
            assert_eq!(read(stops, EXPOSED_CORNERS_VERSION - 1), -stops);
            // Twin: one of this format reads as stored.
            assert_eq!(read(stops, VERSION), stops);
        }
        assert!(read(0.0, EXPOSED_CORNERS_VERSION - 1).is_sign_positive(), "a rest stays the rest, no sign written");
    }
}
