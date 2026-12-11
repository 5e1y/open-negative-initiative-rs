//! Photos dragged from the gallery onto a project, as the Finder drags a selection: a press on a tile already selected
//! keeps the selection, which a release without a drag narrows to that tile.

use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::trn;

/// The tile a drag started on; the photos it carries are the selection it holds.
pub struct Dragged(pub usize);

/// The count of photos following the pointer.
pub struct Badge(pub usize);

impl Render for Badge {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let words = trn("{n} photo", "{n} photos", self.0 as u64);
        div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge()).bg(c(theme::KEYCAP)).text_color(c(theme::TEXT)).child(words)
    }
}

impl Studio {
    /// The photos a drag from tile `i` would carry, for its badge.
    pub fn carried(&self, i: usize) -> usize {
        if self.selected.contains(&i) { self.selected.len() } else { 1 }
    }

    /// A plain press on a tile of a wider selection keeps it, for a drag to carry; whether it did.
    pub fn press_kept(&mut self, i: usize, clicks: usize, plain: bool) -> bool {
        let kept = plain && clicks == 1 && self.selected.len() > 1 && self.selected.contains(&i);
        self.gallery.kept_press = kept.then_some(i);
        if kept {
            self.index = i;
        }
        kept
    }

    /// A release on the tile pressed with no drag between: the selection narrows to it.
    pub fn released(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.gallery.kept_press.take() == Some(i) {
            self.selected = [i].into();
            cx.notify();
        }
    }

    /// The selection dropped on project `at`, as Add to Project lays it; a tile dragged out of the selection carries itself.
    pub fn dropped_on_project(&mut self, at: usize, dragged: &Dragged, window: &mut Window, cx: &mut Context<Self>) {
        self.gallery.kept_press = None;
        if !self.selected.contains(&dragged.0) {
            self.selected = [dragged.0].into();
        }
        self.add_to_project(at, window, cx);
    }
}
