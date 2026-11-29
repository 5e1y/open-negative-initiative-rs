//! The card: each frame in its scan's shape, dissolving into the next, the measuring window over it.

use super::*;
use std::time::Duration;

/// The least time from one dissolve's start to the next's, however short `Motion.dissolve`: two dissolves
/// make a flash, so the card flashes under three times a second (WCAG 2.3.1).
pub(super) const PACE: Duration = Duration::from_millis(200);

/// The card's two layers: the frame each holds, whether the second lies on top, and when the last
/// dissolve began; a frame asked within the pace waits for its end, the latest asked laid.
#[derive(Default)]
pub(super) struct Layers {
    paths: [Option<String>; 2],
    second: bool,
    began: Option<Instant>,
    waiting: slint::Timer,
}

impl Layers {
    /// The frame on top, by path.
    pub(super) fn top(&self) -> Option<&str> {
        self.paths[usize::from(self.second)].as_deref()
    }
}

/// What a frame asked does to the layers.
#[derive(Debug, PartialEq)]
enum Lay {
    /// Its picture set on the top layer, which shows that frame or none yet.
    InPlace,
    /// Dissolved in once the pace allows, this long from now.
    After(Duration),
    Dissolve,
}

fn lay(l: &Layers, path: Option<&str>, now: Instant) -> Lay {
    let top = l.top();
    if top.is_none() || top == path {
        return Lay::InPlace;
    }
    match l.began.map(|b| PACE.saturating_sub(now.duration_since(b))) {
        Some(left) if !left.is_zero() => Lay::After(left),
        _ => Lay::Dissolve,
    }
}

/// The frame the card shows, by path, and its picture: the preview, else the tile, else the thumbnail.
pub(super) fn card_picture(s: &State) -> (Option<String>, Image) {
    let Some(f) = s.prepare.shown_frame() else { return (None, Image::default()) };
    let picture = match &s.prepare.card {
        Some((path, image)) if *path == f.path => image.clone(),
        _ => s.prepare.tiles.get(&f.path).cloned().unwrap_or_default(),
    };
    let picture = if picture.size().width == 0 { s.thumbs.get(&f.fingerprint).unwrap_or_default() } else { picture };
    (Some(f.path.clone()), picture)
}

impl Ctl {
    // MARK: - The card

    /// The frame on the card's top layer fitted in the card, so the window lies over the frame shown.
    pub(in crate::app) fn card_box(&self) -> Option<(f64, f64, f64, f64)> {
        let w = self.window()?;
        let p = w.global::<Preparing>();
        let r = &self.state.borrow().prepare;
        let top = r.layers.top().and_then(|t| r.frames.iter().find(|f| f.path == t));
        let aspect = top.or(r.shown_frame()).and_then(|f| f.aspect).unwrap_or(r.aspect);
        Some(fitted(aspect, (f64::from(p.get_card_width()), f64::from(p.get_card_height()))))
    }

    /// Each layer's frame where its crop lies in its own turned scan, in the card.
    pub(super) fn layer_boxes(&self, size: (f64, f64)) -> Vec<f32> {
        let r = &self.state.borrow().prepare;
        let laid = |path: &Option<String>| {
            let f = r.frames.iter().find(|f| Some(&f.path) == path.as_ref());
            let (x, y, w, h) = frames::shown(f.map_or(Rect::UNIT, |f| f.crop), fitted(f.and_then(|f| f.aspect).unwrap_or(r.aspect), size));
            [x as f32, y as f32, w as f32, h as f32]
        };
        r.layers.paths.iter().flat_map(laid).collect()
    }

    /// The shown frame's picture laid on the card: in place, or dissolving in over the frame shown.
    pub(super) fn lay_card(&self, path: Option<String>, picture: Image) {
        let Some(w) = self.window() else { return };
        let p = w.global::<Preparing>();
        let (layer, cleared, second) = {
            let mut s = self.state.borrow_mut();
            let l = &mut s.prepare.layers;
            let now = Instant::now();
            let (layer, cleared) = match lay(l, path.as_deref(), now) {
                Lay::After(left) => {
                    l.waiting.start(slint::TimerMode::SingleShot, left, || with_shell(|c| c.relay_card()));
                    return;
                }
                Lay::InPlace => (usize::from(l.second), l.top().is_none()),
                Lay::Dissolve => {
                    l.second = !l.second;
                    l.began = Some(now);
                    (usize::from(l.second), false)
                }
            };
            l.paths[layer] = path;
            if cleared {
                l.paths[1 - layer] = None;
            }
            (layer, cleared, l.second)
        };
        let set = |layer: usize, picture: Image| if layer == 0 { p.set_card_a(picture) } else { p.set_card_b(picture) };
        set(layer, picture);
        if cleared {
            set(1 - layer, Image::default());
        }
        p.set_card_second(second);
    }

    /// The frame the scrubber stands on, laid at once on both layers, a dissolve under way included: a scrub
    /// replaces each frame with no fade, where a key between frames dissolves.
    pub(super) fn lay_card_at_once(&self, path: Option<String>, picture: Image) {
        let Some(w) = self.window() else { return };
        {
            let l = &mut self.state.borrow_mut().prepare.layers;
            l.waiting.stop();
            l.paths = [path.clone(), path];
        }
        let p = w.global::<Preparing>();
        p.set_card_a(picture.clone());
        p.set_card_b(picture);
    }

    /// The latest frame asked, laid once the pace it waited on has passed.
    fn relay_card(&self) {
        let (path, picture) = card_picture(&self.state.borrow());
        self.lay_card(path, picture);
        self.publish_card();
    }

    pub(in crate::app) fn window_grabbed(self: &Rc<Self>, handle: i32) {
        let (Some(handle), Some(b)) = (Handle::from_index(handle), self.card_box()) else { return };
        let r = &mut self.state.borrow_mut().prepare;
        r.window_gesture = Some((handle, r.window, (b.2, b.3)));
    }

    /// The window kept inside the whole scan, never under 5 %.
    pub(in crate::app) fn window_dragged(self: &Rc<Self>, dx: f64, dy: f64) {
        {
            let r = &mut self.state.borrow_mut().prepare;
            let Some((handle, from, size)) = r.window_gesture else { return };
            r.window = frames::bounded(frames::apply(handle, from, size, (dx, dy)));
        }
        self.publish_card();
    }

    /// A key on the floor holding the keyboard: the measuring window, the one thing a step places; the film step,
    /// or the measure under way, leaves it to the photos.
    pub(in crate::app) fn floor_key(self: &Rc<Self>, text: &str, shift: bool, option: bool) -> bool {
        let placing = {
            let r = &self.state.borrow().prepare;
            r.step == Step::Window && r.progress.is_none()
        };
        placing && self.window_key(text, shift, option)
    }

    /// The arrows move the measuring window over the card, ⌥ its right and bottom edges, as a drag does.
    fn window_key(self: &Rc<Self>, text: &str, shift: bool, option: bool) -> bool {
        let Some((handle, by)) = frames::arrow(text, shift, option) else { return false };
        let Some(b) = self.card_box() else { return true };
        {
            let r = &mut self.state.borrow_mut().prepare;
            r.window = frames::bounded(frames::apply(handle, r.window, (b.2, b.3), by));
        }
        self.publish_card();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Lay, Layers, PACE, lay};
    use std::time::{Duration, Instant};

    #[test]
    fn a_frame_dissolves_in_only_once_the_pace_allows() {
        let now = Instant::now();
        let mut l = Layers::default();
        assert_eq!(lay(&l, Some("a"), now), Lay::InPlace, "the first frame is laid as it comes");
        l.paths[0] = Some("a".into());
        assert_eq!(lay(&l, Some("a"), now), Lay::InPlace, "a sharper picture of the frame shown");
        assert_eq!(lay(&l, Some("b"), now), Lay::Dissolve);
        l.began = Some(now);
        let soon = now + Duration::from_millis(50);
        assert_eq!(lay(&l, Some("b"), soon), Lay::After(PACE - Duration::from_millis(50)), "the next waits for the pace");
        // Twin: once the pace has passed, the next one begins at once.
        assert_eq!(lay(&l, Some("b"), now + PACE), Lay::Dissolve);
        assert!(PACE * 2 > Duration::from_millis(1000) / 3, "two dissolves, a flash, take over a third of a second");
    }
}
