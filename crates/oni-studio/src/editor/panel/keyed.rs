//! The panel's rows of tabs on the keyboard: each row one stop of Tab's walk, ← and → taking the tab beside the one shown.

use crate::studio::Studio;
use gpui::{App, Context, Div, Stateful, Window};
use std::rc::Rc;

impl Studio {
    /// `hollow`'s tabs one stop named `id`, ← and → handing `pick` the tab beside the one `taken`, those out of reach
    /// (`live` false) passed over.
    pub(crate) fn keyed<F>(&self, hollow: Div, id: impl Into<gpui::SharedString>, live: Vec<bool>, taken: Option<usize>, pick: F, cx: &Context<Self>) -> Stateful<Div>
    where
        F: Fn(&mut Studio, usize, &mut Window, &mut Context<Studio>) + 'static,
    {
        let this = cx.entity().downgrade();
        let pick = Rc::new(move |i: &usize, window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |studio, cx| pick(studio, *i, window, cx));
        });
        crate::ds::tabs::keyed(hollow, id, live, taken, pick)
    }
}
