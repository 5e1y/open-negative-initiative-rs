//! A fold, the app's one look for folding: a bare chevron turning a quarter down as what it governs opens, and the body
//! it governs sliding shut or open, laid at its own height whatever shows of it, clipped only while it slides, as a
//! well's lip and a raised face's shadow lie past its bounds, and gone once shut.

use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use crate::ds::tip::Told;
use crate::ds::{geom, motion};
use gpui::{AnyElement, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, Transformation, div, radians};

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

/// A block's fold as it shows now.
pub struct Fold {
    key: String,
    open: bool,
    shown: motion::Shown,
}

impl Fold {
    /// Block `name`'s fold, `open` or shut, sliding over `TRAVEL` on `FIRM` from the moment it turns.
    pub fn of(name: &str, open: bool) -> Fold {
        let key = format!("fold-{name}");
        let shown = motion::eased(&key, if open { 1.0 } else { 0.0 }, motion::TRAVEL, motion::FIRM);
        Fold { key, open, shown }
    }

    /// Whether its body is laid: open, or on its way.
    pub fn laid(&self) -> bool {
        self.open || self.shown.moving
    }

    /// The body as much as shows of it: as it lies at rest, and in a clip its fold's share of its height while it slides.
    pub fn body(self, body: impl IntoElement) -> AnyElement {
        let probe = geom::probe(self.key.clone());
        if !self.shown.moving {
            return div().relative().child(body).child(probe).into_any_element();
        }
        let tall = geom::get(&self.key).map_or(0.0, |b| f32::from(b.size.height));
        let content = div().absolute().top_0().left_0().right_0().child(body).child(probe);
        let clip = div().relative().overflow_hidden().h(px(shut_at(tall, self.shown.at)));
        clip.child(content).children(self.shown.frames()).into_any_element()
    }
}

/// The height a body `tall` shows at `share` of its way open, in whole points.
fn shut_at(tall: f32, share: f32) -> f32 {
    (tall * share.max(0.0)).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_fold_slides_its_body_shut_and_lays_it_no_more_once_shut() {
        let t0 = Instant::now();
        let at = |ms: u64, open: bool| {
            motion::hold(Some(t0 + Duration::from_millis(ms)));
            Fold::of("check-body", open)
        };
        let rest = at(0, true);
        assert!(rest.laid() && !rest.shown.moving, "open at rest, laid as it lies");
        let start = at(0, false);
        assert!(start.laid() && start.shown.moving && start.shown.at == 1.0, "turned, it sets off from open");
        let midway = at(210, false);
        assert!(midway.shown.at > 0.0 && midway.shown.at < 0.5, "a firm spring past halfway at half its pace: {}", midway.shown.at);
        let shut = at(2000, false);
        motion::hold(None);
        assert!(!shut.laid(), "shut, its body leaves the tree");
        assert_eq!(shut_at(180.0, midway.shown.at), (180.0 * midway.shown.at).round());
        // Twin: a body shown whole while it slides would hold its 180 points, which the check refuses.
        assert_ne!(shut_at(180.0, midway.shown.at), 180.0);
    }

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
