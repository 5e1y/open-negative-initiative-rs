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

/// An invisible element filling its parent that records the parent's bounds under `name` at each layout.
pub fn probe(name: impl Into<String>) -> impl IntoElement {
    let name = name.into();
    canvas(
        move |bounds, _window, _cx| {
            GEOM.with(|g| g.borrow_mut().insert(name, bounds));
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
