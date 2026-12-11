//! A fold's chevron, the app's one look for folding: a bare chevron turning a quarter down as what it governs opens, with
//! the rows it lets out.

use crate::ds::icons::icon;
use crate::ds::motion;
use crate::ds::theme::{self, c, px};
use crate::ds::tip::Told;
use gpui::{Div, InteractiveElement, ParentElement, SharedString, Styled, Transformation, div, radians};

/// The chevron `key` names across the interface, down while `open`, turning `QUICK` as it changes; a ghost mini key's
/// veil under the hand around it, telling `help`.
pub fn turning(key: &str, open: bool, help: impl Into<SharedString>) -> Div {
    let turn = motion::eased(&format!("turn-{key}"), if open { 1.0 } else { 0.0 }, motion::QUICK, motion::EASE_OUT);
    let chevron = icon("chevron-right", theme::CHEVRON_ZONE, theme::TEXT).with_transformation(Transformation::rotate(radians(turn.at * std::f32::consts::FRAC_PI_2)));
    let reach = (theme::MINI_KEY - theme::CHEVRON_ZONE) / 2.0;
    let ground = div().id(SharedString::from(format!("fold-mark-{key}"))).absolute().left(px(-reach)).top(px(-reach)).size(px(theme::MINI_KEY));
    let ground = ground.rounded(theme::radius_track()).hover(|s| s.bg(c(theme::HAND))).told(help);
    div().relative().size(px(theme::CHEVRON_ZONE)).flex_none().flex().child(ground).child(chevron).children(turn.frames())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_chevron_turns_a_quarter_over_its_pace() {
        let t0 = Instant::now();
        motion::hold(Some(t0));
        let _ = turning("check", false, "Show Check");
        let _ = turning("check", true, "Hide Check");
        let at = |ms: u64| {
            motion::hold(Some(t0 + Duration::from_millis(ms)));
            motion::eased("turn-check", 1.0, motion::QUICK, motion::EASE_OUT)
        };
        let (start, midway, end) = (at(0), at(70), at(140));
        motion::hold(None);
        assert!(start.at == 0.0 && start.moving, "it sets off from where it lay: {start:?}");
        assert!(midway.at > 0.5 && midway.at < 1.0, "ease out: past half the turn at half the pace: {midway:?}");
        assert!(end.at == 1.0 && !end.moving, "a quarter turned once the pace has run: {end:?}");
        // Twin: a linear turn stands at half way at half the pace, which the check refuses.
        let mut linear = motion::Tween::at_rest(0.0);
        linear.aim(1.0, motion::QUICK.full(), motion::LINEAR, t0);
        let l = linear.at(t0 + Duration::from_millis(70));
        assert!(!(l > 0.5 && l < 1.0), "{l}");
    }
}
