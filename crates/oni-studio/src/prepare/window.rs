//! Prepare's second step on a film roll: the measuring window drawn over each frame in turn on the canvas's card, taken
//! by its corners, edges and body or moved by the arrows, PREPARE ROLL then measuring every frame inside it.

use crate::ds::frame::{handle_at, marks};
use crate::ds::geom;
use crate::ds::motion;
use crate::ds::theme::{self, px};
use crate::editor::canvas::pictures::{Ask, Look, Shows, Slot};
use crate::studio::Studio;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement, Pixels, Point,
    Styled, StyledImage, div, img,
};
use oni_settings::cg::Rect;
use oni_settings::geometry::handles::{self, Handle};

/// The room inside the card the frame is laid whole in.
const ROOM: &str = "prepare-card";

/// The step under way: the window in the scan's fractions, the frame the card shows and the one it dissolves from, the
/// steps a key took so far, and the hand on the window.
#[derive(Clone, Copy)]
pub struct Placing {
    pub window: Rect,
    pub shown: usize,
    pub before: Option<usize>,
    pub stepped: u32,
    held: Option<(Handle, Rect, (f64, f64), Point<Pixels>)>,
}

impl Placing {
    pub fn at(window: Rect) -> Placing {
        Placing { window, ..Default::default() }
    }
}

impl Default for Placing {
    fn default() -> Self {
        Placing { window: oni_settings::geometry::proposal(Rect::UNIT, false), shown: 0, before: None, stepped: 0, held: None }
    }
}

/// A picture of `aspect` laid whole inside `(w, h)`, centred, as `(x, y, w, h)`.
pub fn fitted(aspect: f64, (w, h): (f64, f64)) -> (f64, f64, f64, f64) {
    let (fw, fh) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
    let (fw, fh) = (fw.floor(), fh.floor());
    (((w - fw) / 2.0).round(), ((h - fh) / 2.0).round(), fw, fh)
}

/// The share of the frame stepped to shown over the one before, `eased` the steps' count as it eases toward `stepped`.
pub fn dissolved(eased: f32, stepped: u32) -> f32 {
    (1.0 - (stepped as f32 - eased)).clamp(0.0, 1.0)
}

impl Studio {
    /// Frame `i` of the roll in the card's room: its tile laid whole inside it.
    fn frame_laid(&self, i: usize) -> Option<(f64, f64, f64, f64)> {
        let tile = self.gallery.tiles.get(self.paths.get(i)?)?;
        let size = tile.size(0);
        let bounds = geom::get(ROOM)?;
        let room = (f64::from(bounds.size.width), f64::from(bounds.size.height));
        Some(fitted(f64::from(size.width.0) / f64::from(size.height.0).max(1.0), room))
    }

    /// Frames `shown` as Prepare reads them, on the roll's film and flat-field, framed and uninverted, at the size the card
    /// shows them once each lands; none before the card is laid.
    fn card_pictures(&self, shown: &[usize], cx: &Context<Self>) -> Vec<(usize, Slot)> {
        let (Some(room), Some(scale)) = (geom::get(ROOM).map(|b| b.size), crate::editor::canvas::picture_scale()) else { return Vec::new() };
        let room = (f64::from(room.width) * scale, f64::from(room.height) * scale, 0.0);
        let shows = Shows::Framed(self.prepare.film, self.roll_mask());
        let look = |path: &String| Look { shows: shows.clone(), tile: self.gallery.tiles.get(path).map(|t| t.id) };
        let frames: Vec<(usize, &String)> = shown.iter().filter_map(|i| Some((*i, self.paths.get(*i)?))).collect();
        let asks: Vec<Ask> = frames.iter().map(|(_, path)| ((*path).clone(), look(path), room)).collect();
        frames.iter().map(|(i, _)| *i).zip(self.renderer.pictures.showing(&asks, cx)).collect()
    }

    /// The frame the card shows, in the room's points.
    fn card_frame(&self) -> Option<(f64, f64, f64, f64)> {
        self.frame_laid(self.prepare.placing?.shown)
    }

    /// Where `handle` of the window lies on the window, for a scripted drag.
    pub fn window_handle_point(&self, handle: Handle) -> Option<Point<Pixels>> {
        let (x, y, w, h) = handles::shown(self.prepare.placing?.window, self.card_frame()?);
        let origin = geom::get(ROOM)?.origin;
        let (fx, fy) = handle.anchor();
        // A point on the photo, which lies on the screen's own pixels.
        Some(gpui::point(origin.x + gpui::px((x + w * fx) as f32), origin.y + gpui::px((y + h * fy) as f32)))
    }

    /// The press takes the window's handle under it.
    pub fn grab_window(&mut self, at: Point<Pixels>) {
        let (Some(frame), Some(origin)) = (self.card_frame(), geom::get(ROOM).map(|b| b.origin)) else { return };
        let busy = self.prepare.busy();
        let Some(p) = self.prepare.placing.as_mut().filter(|_| !busy) else { return };
        let point = (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
        p.held = handle_at(handles::shown(p.window, frame), point).map(|h| (h, p.window, (frame.2, frame.3), at));
        if p.held.is_some() {
            crate::app::clicks::press();
        }
    }

    /// The handle held moved to `at`, the window kept inside the whole scan, never under 5 %.
    pub fn drag_window(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.prepare.placing.as_mut() else { return };
        let Some((handle, from, size, start)) = p.held else { return };
        let by = (f64::from(at.x - start.x), f64::from(at.y - start.y));
        p.window = handles::bounded(handles::apply(handle, from, size, by));
        cx.notify();
    }

    pub fn release_window(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.prepare.placing.as_mut().filter(|p| p.held.is_some()) {
            p.held = None;
            crate::app::clicks::release();
            self.save_draft(cx);
        }
    }

    /// An arrow moves the window as a drag does, ⌥ its right and bottom edges; whether it was the window's.
    pub fn window_key(&mut self, key: &str, shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        let Some(frame) = self.card_frame().filter(|_| !self.prepare.busy()) else { return false };
        let (Some(p), Some((handle, by))) = (self.prepare.placing.as_mut(), handles::arrow(key, shift, option)) else { return false };
        p.window = handles::bounded(handles::apply(handle, p.window, (frame.2, frame.3), by));
        self.save_draft(cx);
        cx.notify();
        true
    }

    /// The card shows another frame of the roll, by `by` frames: a key's step dissolves into it, a scrub lays it at once.
    pub fn show_frame(&mut self, by: isize, cx: &mut Context<Self>) {
        self.frame_shown(by, true, cx);
    }

    pub(crate) fn frame_shown(&mut self, by: isize, dissolving: bool, cx: &mut Context<Self>) {
        let (last, busy) = (self.paths.len().saturating_sub(1), self.prepare.busy());
        if let Some(p) = self.prepare.placing.as_mut().filter(|_| !busy) {
            let to = p.shown.saturating_add_signed(by).min(last);
            if to != p.shown {
                p.before = dissolving.then_some(p.shown);
                p.stepped += u32::from(dissolving);
                p.shown = to;
                self.gallery.drawer.ask_first(&self.paths[to]);
            }
        }
        cx.notify();
    }

    /// The card on the canvas's grey: the measure's screens while it runs, else the frame shown laid whole in its room,
    /// the one before dissolving out under it, and the window over it, its outside veiled.
    pub fn window_card(&self, cx: &Context<Self>) -> AnyElement {
        let card = crate::app::card::card().p(px(theme::CARD_PAD)).flex();
        if self.prepare.progress.is_some() {
            return card.child(self.measure_floor(cx)).into_any_element();
        }
        let mut room = div().id(ROOM).relative().size_full().child(geom::anchor(ROOM)).child(crate::editor::canvas::scale_probe());
        if let Some(p) = self.prepare.placing {
            let shown = motion::eased("prepare-dissolve", p.stepped as f32, motion::DISSOLVE, motion::EASE);
            let over = dissolved(shown.at, p.stepped);
            let layers: Vec<(usize, f32)> = p.before.filter(|_| over < 1.0).into_iter().map(|i| (i, 1.0)).chain([(p.shown, over)]).collect();
            let pictures = self.card_pictures(&layers.iter().rev().map(|(i, _)| *i).collect::<Vec<_>>(), cx);
            for (i, opacity) in layers {
                let (Some(tile), Some((x, y, w, h))) = (self.paths.get(i).and_then(|path| self.gallery.tiles.get(path)), self.frame_laid(i)) else { continue };
                let drawn = pictures.iter().find(|(at, _)| *at == i).and_then(|(_, shown)| shown.drawn());
                let picture = img(drawn.unwrap_or_else(|| tile.clone())).absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32));
                room = room.child(picture.object_fit(ObjectFit::Fill).opacity(opacity));
            }
            if let Some((x, y, w, h)) = self.card_frame() {
                let inside = div().absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32));
                let held = p.held.map(|(handle, ..)| handle);
                room = room.child(inside.children(marks(handles::shown(p.window, (0.0, 0.0, w, h)), (w, h), false, held, held.is_some())));
            }
            room = room.children(shown.frames());
        }
        let room = room
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| {
                this.grab_window(e.position);
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    this.drag_window(e.position, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _e, _w, cx| this.release_window(cx)));
        card.child(room).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{dissolved, fitted};

    #[test]
    fn a_frame_is_laid_whole_and_centred_in_the_card() {
        assert_eq!(fitted(1.5, (600.0, 600.0)), (0.0, 100.0, 600.0, 400.0));
        assert_eq!(fitted(0.5, (600.0, 600.0)), (150.0, 0.0, 300.0, 600.0));
        // Twin: laid by its width alone, a portrait frame would spill past the card's foot.
        let (_, y, _, h) = fitted(0.5, (600.0, 600.0));
        assert!(y + h <= 600.0 && (600.0 / 0.5) > 600.0);
    }

    /// A key's step shows the new frame from nothing to whole as the count eases one step on, never past either end;
    /// twin: the count arrived, the frame stands whole, not still dissolving.
    #[test]
    fn a_frame_stepped_to_dissolves_in_over_one_step() {
        assert_eq!(dissolved(2.0, 3), 0.0);
        assert!((dissolved(2.5, 3) - 0.5).abs() < 1e-6);
        assert_eq!(dissolved(3.0, 3), 1.0);
        assert_eq!(dissolved(0.0, 3), 0.0, "steps faster than the dissolve start each from nothing");
        assert_ne!(dissolved(3.0, 3), 0.5);
    }
}
