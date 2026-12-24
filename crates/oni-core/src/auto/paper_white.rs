//! Auto White Point's aim: the photo's lights on the white of a photo paper, short of the screen's own, so they keep their
//! matter; Exposure at rest is laid with it, so the photo's greys stay where they print.

use oni_settings::PipelineSettings;
use oni_settings::tone::{GREY, Print, code, odds, stop_odds};

/// The light a photo paper's white gives back, a share of the screen's (owner's call).
pub const PAPER_WHITE: f32 = 0.90;

/// The tone shares a paper prints that white and a scene's grey at: every paper's within a few hundredths, so a paper
/// chosen later asks for no other reading.
pub const PRINTED_WHITE: f32 = 0.818;
pub const PRINTED_GREY: f32 = 0.30;

/// The tone shares the photo's print shows the paper's white and a scene's grey at.
fn printed(s: &PipelineSettings) -> (f32, f32) {
    if s.paper().is_some() { (PRINTED_WHITE, PRINTED_GREY) } else { (code(PAPER_WHITE), code(GREY)) }
}

/// The share under which the photo's lights lie before an Exposure of `gain` on its odds takes them to the paper's white.
fn before(white: f32, gain: f32) -> f32 {
    let o = odds(white).exp() / gain;
    o / (1.0 + o)
}

/// The Exposure that keeps a grey on its share once the lights are laid on the paper's white, in stops.
fn holding(white: f32, grey: f32) -> f32 {
    // The grey is lowered with the lights, `grey · t`, then both gain the same odds: one share `t` answers.
    let ratio = (odds(grey) - odds(white)).exp();
    let t = (grey - ratio) / (grey * (1.0 - ratio));
    (odds(white) - odds(t)) / stop_odds()
}

/// The photo with its lights on the paper's white, `white` being the White point that would lay them on the screen's. An
/// Exposure the hand set stays, the lights still landing there; one at rest is laid where it holds the greys.
pub fn laid(s: &PipelineSettings, white: f32) -> PipelineSettings {
    let (paper, grey) = printed(s);
    let mut out = s.clone();
    if out.print.exposure == 0.0 {
        out.print.exposure = holding(paper, grey);
    }
    let share = before(paper, (out.print.exposure * stop_odds()).exp());
    out.print.white_point = (1.0 - (1.0 - white) / share).clamp(Print::POINT_RANGE.0, Print::POINT_RANGE.1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::{ConversionMode, PaperStock};

    /// The tone share a light reading `share` before its points shows at on `s`.
    fn shown(s: &PipelineSettings, share: f32) -> f32 {
        let o = odds(share / (1.0 - s.print.white_point)) + s.print.exposure * stop_odds();
        o.exp() / (1.0 + o.exp())
    }

    fn on(paper: Option<PaperStock>, exposure: f32) -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        (s.print_paper, s.print.exposure) = (paper, exposure);
        s
    }

    #[test]
    fn the_lights_land_on_the_paper_s_white_and_an_exposure_at_rest_holds_the_greys() {
        for paper in [Some(PaperStock::ONI_DEFAULT), None] {
            for white in [0.0, 0.2, -0.1] {
                let rest = on(paper, 0.0);
                let (target, grey) = printed(&rest);
                let s = laid(&rest, white);
                assert!((shown(&s, 1.0 - white) - target).abs() < 1e-4, "{paper:?} {white}");
                assert!((shown(&s, grey * (1.0 - white)) - grey).abs() < 1e-4, "the grey of a photo whose lights lay on the screen's white");
                assert_eq!(laid(&s, white), s, "a second press moves nothing");
                // Twin: the White point alone lays the lights there and darkens the greys.
                let mut alone = rest.clone();
                alone.print.white_point = 1.0 - (1.0 - white) / target;
                assert!((shown(&alone, 1.0 - white) - target).abs() < 1e-4 && shown(&alone, grey * (1.0 - white)) < grey - 0.01);
            }
        }
    }

    #[test]
    fn an_exposure_the_hand_set_stays_and_the_lights_still_land_there() {
        for exposure in [-0.5, 0.6, 1.0] {
            let s = laid(&on(Some(PaperStock::ONI_DEFAULT), exposure), 0.05);
            assert_eq!(s.print.exposure, exposure);
            assert!((shown(&s, 0.95) - PRINTED_WHITE).abs() < 1e-4, "{exposure}");
        }
    }
}
