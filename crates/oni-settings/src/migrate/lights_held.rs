//! Auto White Point lays Highlights from format 114: one stored before gives back the White point and the Exposure it laid,
//! then waits on its lights being read again, so no value it left acts unseen.

use super::chain::LIGHTS_HELD_VERSION;
use crate::PipelineSettings;
use crate::tone::{GREY, Print, code, odds, stop_odds};

/// How far a stored handle may lie from the one the mode laid and still be it.
const LAID: f32 = 1e-4;

/// The Exposure the former mode laid on one at rest, in stops, its lights aimed at `white` and its greys held at `grey`.
fn held(white: f32, grey: f32) -> f32 {
    let ratio = libm::expf(odds(grey) - odds(white));
    (odds(white) - odds((grey - ratio) / (grey * (1.0 - ratio)))) / stop_odds()
}

/// The White point it laid from its `reading` under `exposure`, the lights aimed at `white`.
fn laid(reading: f32, exposure: f32, white: f32) -> f32 {
    let o = libm::expf(odds(white) - exposure * stop_odds());
    (1.0 - (1.0 - reading) * (1.0 + o) / o).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1)
}

/// `settings` of `version` with what the former mode laid taken back, an Exposure the hand moved since keeping its move; a
/// White point the hand moved stays, its reading dropped, and a Highlights the hand moved is never read over.
pub(super) fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    if version >= LIGHTS_HELD_VERSION {
        return settings;
    }
    let Some(reading) = settings.auto_white_point.take() else { return settings };
    let (white, grey) = if settings.paper().is_some() { (0.818, 0.30) } else { (code(0.90), code(GREY)) };
    let (print, own) = (&mut settings.print, held(white, grey));
    let on = |exposure: f32, point: f32| (laid(reading, exposure, white) - point).abs() < LAID;
    if on(own, print.white_point) {
        print.exposure = if (print.exposure - own).abs() < LAID { 0.0 } else { print.exposure - own };
    } else if !on(print.exposure, print.white_point) {
        return settings;
    }
    print.white_point = 0.0;
    settings.auto_white_point = Some(0.0);
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, VERSION};
    use crate::{ConversionMode, PaperStock};

    fn read(s: &PipelineSettings, version: i64) -> PipelineSettings {
        let mut value = serde_json::to_value(Document::of(s.clone())).unwrap();
        value["version"] = version.into();
        crate::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings
    }

    /// A negative as format 113 left it, its reading `0.05`, its White point and Exposure the mode's own.
    fn stored() -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.print_paper = Some(PaperStock::ONI_DEFAULT);
        s.auto_white_point = Some(0.05);
        s.print.exposure = held(0.818, 0.30);
        s.print.white_point = laid(0.05, s.print.exposure, 0.818);
        s
    }

    #[test]
    fn what_the_former_mode_laid_goes_and_the_hand_s_moves_stay() {
        let s = stored();
        // What the former mode laid on ONI Default: 0.606 stops, its lights on 0.754 of the window.
        assert!((s.print.exposure - 0.606).abs() < 1e-3 && (s.print.white_point + 0.26).abs() < 1e-3, "{:?}", s.print);
        let print = |s: &PipelineSettings| (s.print.exposure, s.print.white_point, s.auto_white_point);
        assert_eq!(print(&read(&s, 113)), (0.0, 0.0, Some(0.0)));
        // An Exposure moved since, or set before the mode laid its White point under it, keeps the hand's own stops.
        let mut exposed = s.clone();
        exposed.print.exposure += 0.5;
        let now = read(&exposed, 113);
        assert!((now.print.exposure - 0.5).abs() < 1e-5 && now.print.white_point == 0.0);
        let mut before = s.clone();
        before.print.exposure = -0.4;
        before.print.white_point = laid(0.05, -0.4, 0.818);
        assert_eq!(print(&read(&before, 113)), (-0.4, 0.0, Some(0.0)));
        // Twins: a White point the hand moved stays with no reading kept, one never read stays whole, and this format's reads
        // as stored.
        let mut hand = s.clone();
        hand.print.white_point = -0.1;
        assert_eq!(print(&read(&hand, 113)), (hand.print.exposure, -0.1, None));
        let never = PipelineSettings { auto_white_point: None, ..hand };
        assert_eq!(read(&never, 113), never);
        assert_eq!(read(&s, VERSION), s);
    }
}
