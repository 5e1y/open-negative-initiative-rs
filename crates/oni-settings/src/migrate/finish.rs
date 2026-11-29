//! A photo stored before format 89 printed its paper on pure ends unless Print lift laid its own, and its colour
//! compression read another scale: its lifts lay those ends, and its compression rests on its paper's own.

use super::chain::FINISH_VERSION;
use crate::PipelineSettings;
use serde_json::Value;

/// `settings` of `version` with its print's ends held as Print lift laid them, its colour compression at its paper's rest.
pub fn caught_up(version: i64, mut settings: PipelineSettings, stored: Option<&Value>) -> PipelineSettings {
    if version >= FINISH_VERSION {
        return settings;
    }
    let lifted = stored.and_then(|s| s.get("print")).and_then(|p| p.get("printLift")).and_then(Value::as_bool) == Some(true);
    let own = settings.print_paper.and_then(|p| p.rests()).filter(|_| lifted).map_or((0.0, 0.0), |r| r.lifts());
    settings.print.colour_compression = None;
    (settings.print.black_lift, settings.print.white_lift) = own;
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConversionMode, PaperStock};
    use serde_json::json;

    #[test]
    fn print_lift_on_lays_its_papers_own_ends_off_pure_ones_and_compression_rests() {
        let mut s = PipelineSettings { print_paper: Some(PaperStock::of("kodak-endura-premier")), ..PipelineSettings::rest(ConversionMode::Negative, true) };
        s.print.colour_compression = Some(0.4);
        let at = |stored: Value| caught_up(FINISH_VERSION - 1, s.clone(), Some(&stored)).print;
        let off = at(json!({"print": {}}));
        assert_eq!((off.colour_compression, off.black_lift, off.white_lift), (None, 0.0, 0.0));
        let on = at(json!({"print": {"printLift": true}}));
        assert_eq!((on.black_lift, on.white_lift), PaperStock::of("kodak-endura-premier").rests().unwrap().lifts());
        // Twin: a photo of this format keeps what it stores, and one with no paper lifted lays none.
        assert_eq!(caught_up(FINISH_VERSION, s.clone(), Some(&json!({}))), s);
        let bare = PipelineSettings { print_paper: None, ..s.clone() };
        assert_eq!(caught_up(FINISH_VERSION - 1, bare, Some(&json!({"print": {"printLift": true}}))).print.black_lift, 0.0);
    }
}
