//! Prepare's second step on a film roll: the measuring window drawn over each measured frame in turn on the canvas's
//! card, taken by its corners, edges and body, or by the arrows once Tab gave the card the keyboard; PREPARE ROLL then
//! measures them.

use crate::ds::frame::{badge, handle_at, hatched};
use crate::ds::geom;
use crate::ds::motion;
use crate::ds::theme::{self, px};
use crate::editor::canvas::pictures::{Ask, Look, Shows, Slot};
use crate::studio::Studio;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement,
    Pixels, Point, SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage, div, img,
};
use oni_settings::cg::Rect;
use oni_settings::geometry::handles::{self, Handle};

/// The room inside the card the frame is laid whole in, and the stop on Tab's walk that gives the window the arrows.
const ROOM: &str = "prepare-card";
const KEYS: &str = "prepare-card-keys";

/// The step under way: the window in the scan's fractions, the measured frame the card shows and the one it dissolves
/// from, the steps a key took so far, and the hand on the window.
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
    /// Frame `path` of the roll in the card's room: its tile laid whole inside it.
    fn frame_laid(&self, path: &str) -> Option<(f64, f64, f64, f64)> {
        let tile = self.gallery.tiles.get(path)?;
        let size = tile.size(0);
        let bounds = geom::get(ROOM)?;
        let room = (f64::from(bounds.size.width), f64::from(bounds.size.height));
        Some(fitted(f64::from(size.width.0) / f64::from(size.height.0).max(1.0), room))
    }

    /// Frames `shown` as Prepare reads them, on the roll's film and flat-field, framed and uninverted, at the size the card
    /// shows them once each lands; none before the card is laid.
    fn card_pictures(&self, shown: &[&String], cx: &Context<Self>) -> Vec<(String, Slot)> {
        let (Some(room), Some(scale)) = (geom::get(ROOM).map(|b| b.size), crate::editor::canvas::picture_scale()) else { return Vec::new() };
        let room = (f64::from(room.width) * scale, f64::from(room.height) * scale, 0.0);
        let shows = Shows::Framed(self.prepare.film, self.roll_mask());
        let look = |path: &String| Look { shows: shows.clone(), tile: self.gallery.tiles.get(path).map(|t| t.id) };
        let asks: Vec<Ask> = shown.iter().map(|path| ((*path).clone(), look(path), room)).collect();
        shown.iter().map(|path| (*path).clone()).zip(self.renderer.pictures.showing(&asks, cx)).collect()
    }

    /// The measured frame the card shows, in the room's points.
    fn card_frame(&self) -> Option<(f64, f64, f64, f64)> {
        self.frame_laid(self.measured_frames().get(self.prepare.placing?.shown)?)
    }

    /// Where `handle` of the window lies on the window, for a scripted drag.
    pub fn window_handle_point(&self, handle: Handle) -> Option<Point<Pixels>> {
        let (x, y, w, h) = handles::shown(self.prepare.placing?.window, self.card_frame()?);
        let origin = geom::get(ROOM)?.origin;
        let (fx, fy) = handle.anchor();
        // A point on the photo, which lies on the screen's own pixels.
        Some(gpui::point(origin.x + gpui::px((x + w * fx) as f32), origin.y + gpui::px((y + h * fy) as f32)))
    }

    /// The window step shown on `placing`, its demo played from its start.
    pub(crate) fn window_step(&mut self, placing: Placing, cx: &mut Context<Self>) {
        self.prepare.placing = Some(placing);
        self.play_tutorial(cx);
    }

    /// The press takes the window's handle under it.
    pub fn grab_window(&mut self, at: Point<Pixels>) {
        let (frame, origin, busy) = (self.card_frame(), geom::get(ROOM).map(|b| b.origin), self.prepare.busy());
        let Some(p) = self.prepare.placing.as_mut().filter(|_| !busy) else { return };
        let (Some(frame), Some(origin)) = (frame, origin) else { return };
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

    /// An arrow on the window step where the card does not hold the keyboard: ← and →, bare or with ⇧, walk the measured
    /// frames. Whether the key was the step's.
    pub fn window_key(&mut self, key: &str, _shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        if self.prepare.placing.is_none() || self.prepare.busy() {
            return false;
        }
        let by = match (key, option) {
            ("left", false) => -1,
            ("right", false) => 1,
            _ => return false,
        };
        self.show_frame(by, cx);
        true
    }

    /// An arrow while the card holds the keyboard: the window moved as a drag moves it, ⌥ its right and bottom edges,
    /// ⇧ ten times as far. Whether the key moved it.
    fn arrow_window(&mut self, key: &str, shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        let (Some(frame), Some((handle, by))) = (self.card_frame(), handles::arrow(key, shift, option)) else { return false };
        let busy = self.prepare.busy();
        let Some(p) = self.prepare.placing.as_mut().filter(|_| !busy) else { return false };
        p.window = handles::bounded(handles::apply(handle, p.window, (frame.2, frame.3), by));
        self.save_draft(cx);
        cx.notify();
        true
    }

    /// The card shows another frame of the roll, by `by` frames: a key's step dissolves into it, a scrub lays it at once.
    pub fn show_frame(&mut self, by: isize, cx: &mut Context<Self>) {
        self.frame_shown(by, true, cx);
    }

    /// The card on the measured frame `by` frames on.
    pub(crate) fn frame_shown(&mut self, by: isize, dissolving: bool, cx: &mut Context<Self>) {
        let (frames, busy) = (self.measured_frames(), self.prepare.busy());
        if let Some(p) = self.prepare.placing.as_mut().filter(|_| !busy) {
            let to = p.shown.saturating_add_signed(by).min(frames.len().saturating_sub(1));
            if to != p.shown {
                p.before = dissolving.then_some(p.shown);
                p.stepped += u32::from(dissolving);
                p.shown = to;
                self.gallery.drawer.ask_first(&frames[to]);
            }
        }
        cx.notify();
    }

    /// The card on the canvas's grey: the measure's screens while it runs, else the frame shown laid whole in its room,
    /// the one before dissolving out under it, the window over it, its outside hatched, and what the arrows do.
    pub fn window_card(&self, cx: &Context<Self>) -> AnyElement {
        let card = crate::app::card::card().p(px(theme::CARD_PAD)).flex();
        if self.prepare.progress.is_some() {
            return self.with_status(card.child(self.measure_floor(cx)), cx);
        }
        let mut room = div().id(ROOM).relative().size_full().child(geom::anchor(ROOM)).child(crate::editor::canvas::scale_probe());
        if let Some(p) = self.prepare.placing {
            let frames = self.measured_frames();
            let shown = motion::eased("prepare-dissolve", p.stepped as f32, motion::DISSOLVE, motion::EASE);
            let over = dissolved(shown.at, p.stepped);
            let before = p.before.filter(|_| over < 1.0).and_then(|i| frames.get(i)).map(|f| (f, 1.0));
            let layers: Vec<(&String, f32)> = before.into_iter().chain(frames.get(p.shown).map(|f| (f, over))).collect();
            let pictures = self.card_pictures(&layers.iter().rev().map(|(f, _)| *f).collect::<Vec<_>>(), cx);
            for (path, opacity) in &layers {
                let (Some(tile), Some((x, y, w, h))) = (self.gallery.tiles.get(path), self.frame_laid(path)) else { continue };
                let drawn = pictures.iter().find(|(at, _)| at == *path).and_then(|(_, shown)| shown.drawn());
                let picture = img(drawn.unwrap_or_else(|| tile.clone())).absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32));
                room = room.child(picture.object_fit(ObjectFit::Fill).opacity(*opacity));
            }
            if let Some((x, y, w, h)) = frames.get(p.shown).and_then(|f| self.frame_laid(f)) {
                let inside = div().absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32));
                let held = p.held.map(|(handle, ..)| handle);
                room = room.child(inside.children(hatched(handles::shown(p.window, (0.0, 0.0, w, h)), (w, h), held, held.is_some())));
            }
            room = room.children(self.card_keys(p, cx)).children(shown.frames());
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
        self.with_status(card.child(room), cx)
    }

    /// The card's stop on Tab's walk, over its room, read by assistive tools as the frame shown: a press of the hand never
    /// takes it; holding the keyboard it rings the card, gives the arrows to the window and says so under the frame while
    /// no hand holds the window.
    fn card_keys(&self, p: Placing, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let room = geom::get(ROOM)?.size;
        let k = oni_engine::platform::keys(oni_engine::platform::Platform::THIS);
        let told = oni_i18n::tr!("Arrows move the measuring window, {option}-arrows its right or bottom edge, {shift} ten times as far.", option = k.option, shift = k.shift);
        let foot = (f64::from(room.width) / 2.0, f64::from(room.height) - f64::from(theme::SPACE_SM));
        let name = self.measured_frames().get(p.shown).map(|f| oni_library::paths::name(f)).unwrap_or_default();
        let keys = div().id(KEYS).role(gpui::Role::Image).aria_label(name).aria_description(told.clone());
        let keys = keys.absolute().inset_0().opacity(0.0).focus(|s| s.opacity(1.0)).when(p.held.is_none(), |k| k.child(badge(told, foot)));
        let keys = keys.on_key_down(cx.listener(|this, e: &KeyDownEvent, _w, cx| {
            let m = e.keystroke.modifiers;
            if !m.platform && this.arrow_window(&e.keystroke.key, m.shift, m.alt, cx) {
                cx.stop_propagation();
            }
        }));
        Some(crate::ds::keycap::focus::control(keys, &SharedString::from(KEYS), theme::radius_card()))
    }

    /// The step's card above the status line, which says what the measure does.
    fn with_status(&self, card: gpui::Div, cx: &Context<Self>) -> AnyElement {
        div().flex_1().h_full().flex().flex_col().child(card).child(self.status_line(cx)).into_any_element()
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
