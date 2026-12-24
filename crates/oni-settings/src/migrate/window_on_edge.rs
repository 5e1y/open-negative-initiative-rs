//! Format 106 lays the measuring window on the picture's edge and reads it clear of a margin: an older one, read to its own
//! edge, is widened to read what it read.

use super::chain::WINDOW_ON_EDGE_VERSION;
use crate::PipelineSettings;
use crate::cg::Rect;
use crate::geometry::{on_scan, read_as};

/// `settings` of `version` with its window as this format reads it, those of this format as stored.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version < WINDOW_ON_EDGE_VERSION {
        settings.geometry.measure_window = settings.geometry.measure_window.map(widened);
    }
    settings
}

/// A window once read to its edge, widened by the margin now left unread, as far as the scan goes.
pub(crate) fn widened(window: Rect) -> Rect {
    on_scan(read_as(window))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, VERSION};

    fn read(window: Option<Rect>, version: i64) -> crate::frame::Geometry {
        let mut s = PipelineSettings::default();
        s.geometry.measure_window = window;
        let mut value = serde_json::to_value(Document::of(s)).unwrap();
        value["version"] = version.into();
        crate::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings.geometry
    }

    fn close(a: Rect, b: Rect) -> bool {
        [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].iter().all(|d| d.abs() < 1e-9)
    }

    #[test]
    fn an_older_window_reads_the_pixels_it_read() {
        // The one a build before this format proposed, a tenth in, and one drawn by hand.
        for drawn in [Rect::new(0.1, 0.1, 0.8, 0.8), Rect::new(0.3, 0.25, 0.4, 0.6)] {
            let before = read(Some(drawn), WINDOW_ON_EDGE_VERSION - 1);
            assert!(close(before.read_in_crop().unwrap(), drawn), "{before:?} for {drawn:?}");
            // Twin: taken as it was stored, it would read a margin less.
            let now = read(Some(drawn), VERSION);
            assert_eq!(now.measure_window, Some(drawn));
            assert!(!close(now.read_in_crop().unwrap(), drawn));
        }
        assert_eq!(read(None, WINDOW_ON_EDGE_VERSION - 1).measure_window, None, "one never laid still follows the crop");
        // Near the scan's edge there is no more to widen into: the window stops on it.
        assert_eq!(read(Some(Rect::UNIT), WINDOW_ON_EDGE_VERSION - 1).measure_window, Some(Rect::UNIT));
    }
}
