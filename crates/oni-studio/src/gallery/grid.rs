//! The gallery's grid: its bands laid by `oni_engine::gallery::Layout` on a scroll the studio keeps, only the cells in
//! view made, each band's heading held at the top while its photos pass under it.

use crate::ds::marks;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, ObjectFit, Pixels, ScrollEvent, SharedString, Window, canvas, div, img, prelude::*};
use oni_engine::gallery::{Layout, Metrics};
use std::ops::Range;

/// The layout last laid, the photo at each of its cells, and each band's heading.
pub struct Laid {
    pub layout: Layout,
    pub order: Vec<usize>,
    pub headings: Vec<(String, String)>,
}

impl Laid {
    /// The cell showing photo `i`.
    pub fn cell_of(&self, i: usize) -> Option<usize> {
        self.order.iter().position(|&j| j == i)
    }
}

/// A length laid between two document points `from` and `to` scrolled by `top`, whole: neighbours share their edges.
fn span(from: f32, to: f32, top: f32) -> (f32, f32) {
    let (a, b) = ((from - top).round(), (to - top).round());
    (a, b - a)
}

/// The grid's scroller, its handle holding the scroll a drag of the knob lays.
const KNOB: &str = "gallery-grid";

impl Studio {
    /// The grid's layout for `width` laid on the photos shown, the scroll kept inside it and a photo aimed at revealed;
    /// a drag of the knob scrolls it, and the knob follows every other scroll.
    pub(crate) fn lay_grid(&mut self, width: f32) {
        let knob = crate::ds::scroller::handle(KNOB);
        let dragged = -f32::from(knob.offset().y);
        if dragged != self.gallery.knob {
            self.gallery.scroll = dragged;
        }
        // A flight landed, or whose photo another folder laid in the gallery took away, is over.
        if self.gallery.homing.as_ref().is_some_and(|h| h.travel.gone().is_none() || self.paths.get(h.index) != Some(&h.path)) {
            self.gallery.homing = None;
        }
        let shown = self.shown();
        let bands = self.gallery_bands(&shown);
        let counts: Vec<(String, String, usize)> = bands.iter().map(|(t, c, b)| (t.clone(), c.clone(), b.len())).collect();
        let layout = Layout::new(&counts, self.gallery.columns, width, Metrics::GALLERY);
        let headings = bands.iter().map(|(t, c, _)| (t.clone(), c.clone())).collect();
        let laid = Laid { layout, order: bands.into_iter().flat_map(|(_, _, b)| b).collect(), headings };
        let viewport = self.grid_height();
        if let Some(aim) = self.gallery.aim.take().and_then(|i| laid.cell_of(i)) {
            self.gallery.scroll = laid.layout.reveal(aim, self.gallery.scroll, viewport).unwrap_or(self.gallery.scroll);
        }
        self.gallery.scroll = laid.layout.clamped(self.gallery.scroll, viewport);
        // A scroll is no length laid: the trackpad leaves it between points.
        knob.set_offset(gpui::point(gpui::px(0.0), gpui::px(-self.gallery.scroll)));
        self.gallery.knob = -f32::from(knob.offset().y);
        self.gallery.laid = Some(laid);
        self.view_asked();
    }

    /// The grid's height on screen as last laid, the window's before it ever was.
    fn grid_height(&self) -> f32 {
        self.gallery.area.map_or(1000.0, |a| f32::from(a.size.height))
    }

    /// The drawer told the photos in view that lack their tile, in the view's order, once the view changes.
    fn view_asked(&mut self) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let cells = laid.layout.cells(self.gallery.scroll, self.grid_height());
        let wanted: Vec<String> = cells.filter_map(|k| self.paths.get(*laid.order.get(k)?)).filter(|p| !self.gallery.tiles.contains_key(*p)).cloned().collect();
        if wanted != self.gallery.viewed {
            self.gallery.drawer.view(wanted.clone());
            self.gallery.viewed = wanted;
        }
    }

    /// The wheel or the trackpad moved the grid, kept inside its document.
    fn grid_scrolled(&mut self, e: &ScrollEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(laid) = self.gallery.laid.as_ref() else { return };
        let by = f32::from(e.delta.pixel_delta(window.line_height()).y);
        let next = laid.layout.clamped(self.gallery.scroll - by, self.grid_height());
        if next != self.gallery.scroll {
            self.gallery.scroll = next;
            self.view_asked();
            cx.notify();
        }
    }

    /// The grid: the cells and headings in view on the scroll, the band under the top edge held there.
    pub(crate) fn grid(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let me = cx.weak_entity();
        // Its room measured as laid, a change laying the grid again at once.
        let room = canvas(
            move |bounds: Bounds<Pixels>, _w, cx| {
                let _ = me.update(cx, |s, cx| {
                    if s.gallery.area != Some(bounds) {
                        s.gallery.area = Some(bounds);
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let mut grid = div().id("gallery").relative().size_full().overflow_hidden().child(room).child(crate::ds::geom::probe("gallery"));
        grid = grid.on_scroll(cx.listener(|this, e: &ScrollEvent, w, cx| this.grid_scrolled(e, w, cx)));
        // A press on the ground between the tiles picks none and, outside the ONI Trash, lets the anchor go; in a folder
        // the Kit takes the roll's column.
        grid = grid.on_mouse_down(MouseButton::Left, cx.listener(|this, _e, _w, cx| {
            this.selected.clear();
            this.chosen_in_gallery();
            this.gallery.let_go |= !this.gallery.trash_open;
            this.gallery.kit_asked |= !this.gallery.trash_open && this.projects.showing.is_none();
            cx.notify();
        }));
        if let Some(laid) = self.gallery.laid.as_ref() {
            let (top, viewport) = (self.gallery.scroll, self.grid_height());
            let cells: Range<usize> = laid.layout.cells(top, viewport);
            grid = grid.children(laid.layout.headers(top, viewport).map(|b| self.band_heading(laid, b, top, false, window, cx)));
            grid = grid.children(cells.filter_map(|k| self.cell(laid, k, top, cx)));
            grid = grid.children(laid.layout.pinned(top).map(|(b, _)| self.band_heading(laid, b, top, true, window, cx)));
            grid = grid.child(crate::ds::scroller::over(KNOB, laid.layout.height));
        }
        grid.children(self.empty_grid(cx)).into_any_element()
    }

    /// Cell `k` of the layout: the photo's tile in its well, its marks and its rings.
    fn cell(&self, laid: &Laid, k: usize, top: f32, cx: &Context<Self>) -> Option<AnyElement> {
        let i = *laid.order.get(k)?;
        let path = self.paths.get(i)?;
        let frame = laid.layout.frame(k)?;
        let (x, w) = span(frame.x, frame.x + laid.layout.tile.0, 0.0);
        let (y, h) = span(frame.y, frame.y + laid.layout.tile.1, top);
        // A drag lands only beside a project's photos, so the archive and the ONI Trash start none.
        let ghost = self.projects.showing.is_some().then(|| self.ghost(path));
        let group = SharedString::from(format!("tile-group-{i}"));
        let mut tile = div()
            .id(SharedString::from(format!("tile-{i}")))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::radius_card())
            .bg(c(theme::TILE))
            .cursor_pointer()
            .group(group.clone())
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                cx.stop_propagation();
                let plain = e.modifiers == Modifiers::default();
                if e.modifiers.control {
                    this.tile_menu(i, e.position, cx)
                } else if this.press_kept(i, e.click_count, plain) {
                    this.gallery.cursor = Some(i);
                } else {
                    this.pick(i, e.click_count, e.modifiers, cx)
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(move |this, _e, _w, cx| this.released(i, cx)))
            .when_some(ghost, |d, ghost| d.on_drag(crate::gallery::tile_drag::Dragged(i), move |_d, at, _w, cx| cx.new(|_| ghost.clone().held(at))))
            .child(crate::ds::geom::probe(format!("tile-{i}")))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                cx.stop_propagation();
                this.tile_menu(i, e.position, cx);
            }));
        // The photo flying home from the editor covers its tile, blank under it until it lands.
        let covered = self.gallery.homing.as_ref().is_some_and(|h| h.index == i && h.travel.gone().is_some());
        if let Some(t) = self.gallery.tiles.get(path).filter(|_| !covered) {
            self.gallery.tiles.seen(path);
            // An image paints its own corners: the cell's rounding clips nothing.
            let faded = if self.gallery.away.contains_key(path) { marks::FADED } else { 1.0 };
            tile = tile.child(img(t.clone()).size_full().rounded(theme::radius_card()).object_fit(ObjectFit::Contain).opacity(faded));
        }
        tile = tile.children(self.tile_marks(i, (w, h), group.clone(), cx));
        if self.selected.contains(&i) {
            tile = tile.child(marks::selected());
        }
        if self.cursor() == Some(i) {
            tile = tile.child(marks::focused());
        }
        tile = tile.child(marks::hovered().invisible().group_hover(group, |s| s.visible()));
        // Only a project rearranges its photos by drag; a folder and the ONI Trash keep their own order.
        if self.projects.showing.is_some() {
            tile = self.beside_drops(tile, &format!("tile-{i}"), path, true, cx);
        }
        Some(tile.into_any_element())
    }
}
