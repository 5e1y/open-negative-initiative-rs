//! The measuring window: drawn over the photo shown whole while its key is held, a handle dragged moving it within the
//! frame's box; untouched it follows the crop, which never moves it, and Reset lets it follow again.

use super::{Choice, Gesture, Hand, Laying, Mode, Picked};
use crate::{Eyes, Prefs, Tab};
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use oni_settings::geometry::handles::{self, Handle};

/// The block it stands in, after the crop's.
pub const WINDOW: &str = oni_i18n::marked("Measuring Window");
/// Its key, which arms it and proposes a window inside the crop when none is placed.
const SET: &str = oni_i18n::marked("Set Window");
const RESET: &str = "Reset";

pub struct Window;

impl Mode for Window {
    fn id(&self) -> &'static str {
        "crop.window"
    }

    fn label(&self) -> &'static str {
        SET
    }

    fn hint(&self) -> &'static str {
        oni_i18n::marked("Acts on this photo alone: the balance keys and the histogram read only what it frames.")
    }

    fn step(&self) -> &'static str {
        WINDOW
    }

    fn missed(&self) -> &'static str {
        ""
    }

    fn tab(&self) -> Tab {
        Tab::Crop
    }

    fn block(&self) -> &'static str {
        oni_i18n::marked("Aspect Ratio")
    }

    fn offered(&self, _s: &PipelineSettings) -> bool {
        true
    }

    fn hand(&self) -> Hand {
        Hand::Frame
    }

    fn stays(&self) -> bool {
        true
    }

    fn read(&self, _eyes: &dyn Eyes, _path: &str, _s: &PipelineSettings, _gesture: &Gesture, _prefs: Prefs) -> Option<Picked> {
        None
    }

    fn lay(&self, _picked: &Picked, _s: &PipelineSettings) -> Option<Laying> {
        None
    }

    fn frame(&self, s: &PipelineSettings) -> Option<Rect> {
        Some(handles::window_shown(&s.geometry, true))
    }

    fn framed(&self, s: &PipelineSettings, _handle: Handle, proposed: Rect, _scan: (f64, f64)) -> Option<PipelineSettings> {
        let mut g = s.geometry;
        g.measure_window = Some(handles::bounded(proposed));
        (g != s.geometry).then(|| PipelineSettings { geometry: g, ..s.clone() })
    }

    fn choices(&self, _s: &PipelineSettings) -> Vec<Vec<Choice>> {
        let tip = oni_i18n::marked(
            "Shows a frame on the photo; the balance keys and the histogram read only what it holds. Untouched, it follows the crop; the crop never moves it.",
        );
        vec![vec![Choice { label: SET, on: false, section: Some(WINDOW), arms: Some(oni_i18n::marked("Apply Window")), tip }]]
    }

    fn sections(&self) -> &'static [&'static str] {
        &[WINDOW]
    }

    fn choose(&self, s: &PipelineSettings, label: &str, _scan: (f64, f64)) -> Option<PipelineSettings> {
        let mut g = s.geometry;
        match label {
            SET => g.propose_measure_window(s.sheet.is_some()),
            RESET => g.measure_window = None,
            _ => return None,
        }
        (g != s.geometry).then(|| PipelineSettings { geometry: g, ..s.clone() })
    }

    fn rest(&self, s: &PipelineSettings, block: &str) -> Option<PipelineSettings> {
        (block == WINDOW).then(|| self.choose(s, RESET, (0.0, 0.0))).flatten()
    }
}
