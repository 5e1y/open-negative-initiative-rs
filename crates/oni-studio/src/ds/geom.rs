//! Where named elements were laid out last, in window points: a drag reads its track there.

use gpui::{Bounds, IntoElement, Pixels, Styled, canvas};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static GEOM: RefCell<HashMap<String, Bounds<Pixels>>> = RefCell::new(HashMap::new());
}

pub fn get(name: &str) -> Option<Bounds<Pixels>> {
    GEOM.with(|g| g.borrow().get(name).copied())
}

/// Every element recorded, by name, as a scripted run reads them back.
pub fn all() -> Vec<(String, Bounds<Pixels>)> {
    GEOM.with(|g| g.borrow().iter().map(|(n, b)| (n.clone(), *b)).collect())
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
            let was = GEOM.with(|g| g.borrow_mut().insert(name, bounds));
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
