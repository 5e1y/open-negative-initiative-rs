//! Photos dragged from the gallery onto a project, as the Finder drags a selection: a press on a tile already selected
//! keeps the selection, which a release without a drag narrows to that tile; the lead photo's ghost follows the pointer.

use crate::ds::theme::{self, c, px};
use crate::gallery::Moves;
use crate::studio::Studio;
use gpui::{Context, IntoElement, ObjectFit, Pixels, Point, Render, RenderImage, Window, div, img, prelude::*};
use std::sync::Arc;

/// How much of the ghost's picture shows, the photos under it read through.
pub const GHOST: f32 = 0.85;

/// The tile a drag started on; the photos it carries are the selection it holds.
pub struct Dragged(pub usize);

/// The lead photo's picture under the pointer, the size of its tile, centred on the pointer.
#[derive(Clone)]
pub struct Ghost {
    picture: Option<Arc<RenderImage>>,
    size: (f32, f32),
    held: Point<Pixels>,
}

impl Ghost {
    /// The ghost of a drag held at `held` from its element's corner, where the drag lays this view.
    pub fn held(self, held: Point<Pixels>) -> Self {
        Self { held, ..self }
    }
}

/// The ghost's corner in the drag's view, which stands where the press lay within its element: half the ghost back
/// from the press, so the pointer holds the ghost's centre.
fn corner(held: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    ((held.0 - size.0 / 2.0).round(), (held.1 - size.1 / 2.0).round())
}

impl Render for Ghost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (w, h) = self.size;
        let (left, top) = corner((f32::from(self.held.x), f32::from(self.held.y)), self.size);
        let picture = self.picture.clone().map(|p| img(p).size_full().rounded(theme::radius_card()).object_fit(ObjectFit::Contain));
        let ghost = div().absolute().left(px(left)).top(px(top)).w(px(w)).h(px(h)).rounded(theme::radius_card()).bg(c(theme::TILE));
        div().relative().child(ghost.opacity(GHOST).children(picture).child(crate::ds::geom::probe("drag-ghost")))
    }
}

impl Studio {
    /// The ghost of a drag led by `path`, the size of the gallery's tiles, else three by two across the column.
    pub fn ghost(&self, path: &str) -> Ghost {
        let column = (crate::library::column::INNER, crate::library::column::INNER * 2.0 / 3.0);
        let tile = self.gallery.laid.as_ref().map_or(column, |l| l.layout.tile);
        Ghost { picture: self.gallery.tiles.get(path).cloned(), size: (tile.0.round(), tile.1.round()), held: Point::default() }
    }

    /// A plain press on a tile of a wider selection keeps it, for a drag to carry, the keys and ⇧ standing on that tile;
    /// whether it did.
    pub fn press_kept(&mut self, i: usize, clicks: usize, plain: bool) -> bool {
        let kept = plain && clicks == 1 && self.selected.len() > 1 && self.selected.contains(&i);
        self.gallery.kept_press = kept.then_some(i);
        if kept {
            self.select(self.selected.clone(), Some(i), i, Moves::RING);
        }
        kept
    }

    /// A release on the tile pressed with no drag between: the selection narrows to it.
    pub fn released(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.gallery.kept_press.take() == Some(i) {
            self.select_alone(i, Moves::NONE);
            cx.notify();
        }
    }

    /// The selection dropped on project `at`, as Add to Project lays it; a tile dragged out of the selection carries itself.
    pub fn dropped_on_project(&mut self, at: usize, dragged: &Dragged, cx: &mut Context<Self>) {
        self.gallery.kept_press = None;
        if !self.selected.contains(&dragged.0) {
            self.select_alone(dragged.0, Moves::NONE);
        }
        self.add_to_project(at, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::corner;

    #[test]
    fn the_ghost_is_centred_on_the_pointer() {
        // Pressed 30 points in and 20 down a 200 × 134 tile, the pointer stands at the view's corner plus the press.
        let centred = |(left, top): (f32, f32)| (left + 100.0, top + 67.0) == (30.0, 20.0);
        assert!(centred(corner((30.0, 20.0), (200.0, 134.0))), "the ghost's centre under the pointer");
        assert!(!centred((0.0, 0.0)), "twin: laid at the view's own corner, the pointer holds the press's place instead");
    }
}
