//! A block's body under its head, sliding shut or open as its fold turns: laid at its own height whatever shows of it,
//! clipped only while it slides, as a well's lip and a raised face's shadow lie past its bounds, and gone once shut.

use crate::ds::theme::px;
use crate::ds::{geom, motion};
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div};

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
            Fold::of("check-block", open)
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
}
