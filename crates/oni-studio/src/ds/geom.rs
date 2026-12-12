//! Where named elements were laid out, in window points: a drag reads its track there. Only what the last frame laid
//! is held, so an element gone from the window is gone from here.

use gpui::{Bounds, IntoElement, Pixels, Styled, canvas};
use std::cell::RefCell;
use std::collections::HashMap;

type Laid = HashMap<String, Bounds<Pixels>>;

thread_local! {
    /// What this frame laid so far, and what the frame before laid, read while this one has not laid it yet.
    static GEOM: RefCell<(Laid, Laid)> = RefCell::new((HashMap::new(), HashMap::new()));
}

/// A frame begins, its view built from what the last one laid: what this one does not lay again is gone once it ends.
pub fn frame() {
    GEOM.with(|g| {
        let (now, before) = &mut *g.borrow_mut();
        *before = std::mem::take(now);
    });
}

pub fn get(name: &str) -> Option<Bounds<Pixels>> {
    GEOM.with(|g| {
        let (now, before) = &*g.borrow();
        now.get(name).or_else(|| before.get(name)).copied()
    })
}

/// Every element the last frame laid, by name, as a scripted run reads them back.
pub fn all() -> Vec<(String, Bounds<Pixels>)> {
    GEOM.with(|g| g.borrow().0.iter().map(|(n, b)| (n.clone(), *b)).collect())
}

/// An invisible element filling its parent that records the parent's bounds under `name` at each layout.
pub fn probe(name: impl Into<String>) -> impl IntoElement {
    record(name, false)
}

/// `probe` for an overlay laid from the bounds in the window: the view is drawn again once they move, so the overlay
/// never stands where they were a frame before.
pub fn anchor(name: impl Into<String>) -> impl IntoElement {
    record(name, true)
}

fn record(name: impl Into<String>, followed: bool) -> impl IntoElement {
    let name = name.into();
    canvas(
        move |bounds, window, _cx| {
            let was = get(&name);
            GEOM.with(|g| g.borrow_mut().0.insert(name, bounds));
            if followed && was != Some(bounds) {
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(name: &str, x: f32) {
        GEOM.with(|g| g.borrow_mut().0.insert(name.into(), Bounds::new(gpui::point(gpui::px(x), gpui::px(0.0)), gpui::size(gpui::px(1.0), gpui::px(1.0)))));
    }

    #[test]
    fn an_element_a_frame_no_longer_lays_is_gone_once_it_ends_and_read_from_the_last_until_then() {
        laid("kept", 1.0);
        laid("gone", 2.0);
        frame();
        // Building the frame: both read as the last one laid them.
        assert_eq!((get("kept").is_some(), get("gone").is_some()), (true, true));
        laid("kept", 3.0);
        let names: Vec<String> = all().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["kept"], "only what this frame laid is listed");
        assert_eq!(get("kept").map(|b| f32::from(b.origin.x)), Some(3.0), "where this frame laid it");
        frame();
        laid("kept", 3.0);
        frame();
        // Twin: never laid again, it is gone; the one laid each frame stays.
        assert_eq!((get("kept").is_some(), get("gone").is_some()), (true, false));
    }
}
