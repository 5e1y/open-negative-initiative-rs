//! Prepare's second step on a film roll: the measuring window drawn over each frame in turn, taken by its corners,
//! edges and body or moved by the arrows, PREPARE ROLL then measuring every frame inside it.

use crate::editor::tools::crop::{handle_at, marks};
use crate::ds::geom;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit,
    ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement, Styled, StyledImage, div, img, relative,
};
use crate::ds::theme::px;
use oni_engine::prepare::Step;
use oni_i18n::tr;
use oni_settings::cg::Rect;
use oni_settings::geometry::handles::{self, Handle};

/// The step under way: the window in the scan's fractions, the frame the card shows and the hand on the window.
#[derive(Clone, Copy)]
pub struct Placing {
    pub window: Rect,
    pub shown: usize,
    held: Option<(Handle, Rect, (f64, f64), Point<Pixels>)>,
}

impl Placing {
    pub fn at(window: Rect) -> Placing {
        Placing { window, ..Default::default() }
    }
}

impl Default for Placing {
    fn default() -> Self {
        Placing { window: oni_settings::geometry::proposal(Rect::UNIT, false), shown: 0, held: None }
    }
}

/// A picture of `aspect` laid whole inside `(w, h)`, centred, as `(x, y, w, h)`.
pub fn fitted(aspect: f64, (w, h): (f64, f64)) -> (f64, f64, f64, f64) {
    let (fw, fh) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
    let (fw, fh) = (fw.floor(), fh.floor());
    (((w - fw) / 2.0).round(), ((h - fh) / 2.0).round(), fw, fh)
}

/// GPUI's arrow keys as the AppKit characters `handles::arrow` reads.
pub fn arrow_text(key: &str) -> Option<&'static str> {
    Some(match key {
        "left" => "\u{F702}",
        "right" => "\u{F703}",
        "up" => "\u{F700}",
        "down" => "\u{F701}",
        _ => return None,
    })
}

impl Studio {
    /// The frame the card shows, in the card's points: its tile laid whole inside it.
    fn card_frame(&self) -> Option<(f64, f64, f64, f64)> {
        let placing = self.prepare.placing?;
        let tile = self.tiles.get(self.paths.get(placing.shown)?)?;
        let size = tile.size(0);
        let bounds = geom::get("card")?;
        let card = (f64::from(bounds.size.width), f64::from(bounds.size.height));
        Some(fitted(f64::from(size.width.0) / f64::from(size.height.0).max(1.0), card))
    }

    /// Where `handle` of the window lies on the window, for a scripted drag.
    pub fn window_handle_point(&self, handle: Handle) -> Option<Point<Pixels>> {
        let (x, y, w, h) = handles::shown(self.prepare.placing?.window, self.card_frame()?);
        let origin = geom::get("card")?.origin;
        let (fx, fy) = match handle {
            Handle::Body => (0.5, 0.5),
            Handle::TopLeft => (0.0, 0.0),
            Handle::TopRight => (1.0, 0.0),
            Handle::BottomLeft => (0.0, 1.0),
            Handle::BottomRight => (1.0, 1.0),
            Handle::Left => (0.0, 0.5),
            Handle::Right => (1.0, 0.5),
            Handle::Top => (0.5, 0.0),
            Handle::Bottom => (0.5, 1.0),
        };
        // A point on the photo, which lies on the screen's own pixels.
        Some(gpui::point(origin.x + gpui::px((x + w * fx) as f32), origin.y + gpui::px((y + h * fy) as f32)))
    }

    /// The press takes the window's handle under it.
    pub fn grab_window(&mut self, at: Point<Pixels>) {
        let (Some(frame), Some(origin)) = (self.card_frame(), geom::get("card").map(|b| b.origin)) else { return };
        let Some(p) = self.prepare.placing.as_mut() else { return };
        let point = (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
        p.held = handle_at(handles::shown(p.window, frame), point).map(|h| (h, p.window, (frame.2, frame.3), at));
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
        if let Some(p) = self.prepare.placing.as_mut() {
            p.held = None;
        }
        self.save_draft(cx);
    }

    /// An arrow moves the window as a drag does, ⌥ its right and bottom edges; whether it was the window's.
    pub fn window_key(&mut self, key: &str, shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        let (Some(text), Some(frame)) = (arrow_text(key), self.card_frame()) else { return false };
        let (Some(p), Some((handle, by))) = (self.prepare.placing.as_mut(), handles::arrow(text, shift, option)) else { return false };
        p.window = handles::bounded(handles::apply(handle, p.window, (frame.2, frame.3), by));
        self.save_draft(cx);
        cx.notify();
        true
    }

    /// The card shows another frame of the roll, by `by` frames.
    pub fn show_frame(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.paths.len().saturating_sub(1);
        if let Some(p) = self.prepare.placing.as_mut() {
            p.shown = p.shown.saturating_add_signed(by).min(last);
            self.drawer.ask_first(&self.paths[p.shown]);
        }
        cx.notify();
    }

    /// The card: the frame shown laid whole, the window over it.
    pub fn window_card(&self, cx: &Context<Self>) -> AnyElement {
        let mut card = div().id("card").flex_1().h_full().relative().m(px(theme::SPACE_MD)).child(geom::probe("card"));
        let path = self.prepare.placing.and_then(|p| self.paths.get(p.shown));
        if let (Some(tile), Some(frame), Some(p)) = (path.and_then(|p| self.tiles.get(p)), self.card_frame(), self.prepare.placing) {
            let (x, y, w, h) = frame;
            let picture = img(tile.clone()).absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32)).object_fit(ObjectFit::Fill);
            let inside = div().absolute().left(px(x as f32)).top(px(y as f32)).w(px(w as f32)).h(px(h as f32));
            let shown = handles::shown(p.window, (0.0, 0.0, w, h));
            card = card.child(picture).child(inside.children(marks(shown, (w, h), false)));
        }
        card.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, _cx| this.grab_window(e.position)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    this.drag_window(e.position, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _e, _w, cx| this.release_window(cx)))
            .into_any_element()
    }

    /// The slider through the roll's frames, one notch a frame, the knob on the frame the card shows.
    fn frames_slider(&self, cx: &Context<Self>) -> impl IntoElement {
        let (count, shown) = (self.paths.len(), self.prepare.placing.map_or(0, |p| p.shown));
        let at = |i: usize| if count > 1 { i as f32 / (count - 1) as f32 } else { 0.5 };
        let (height, track, knob) = (theme::SLIDER_HEIGHT, theme::TRACK_HEIGHT, theme::KNOB);
        let top = (height - track) / 2.0;
        let mut area = div().id("window-frames").relative().h(px(height)).cursor_pointer().child(geom::probe("window-frames"));
        area = area.child(div().absolute().left_0().right_0().top(px(top)).h(px(track)).rounded(theme::radius_track()).bg(c(theme::TRACK)));
        for i in 0..count {
            area = area.child(div().absolute().top(px(top + track + 3.0)).h(px(4.0)).w(px(1.0)).left(relative(at(i))).bg(c(theme::TEXT_TERTIARY)));
        }
        let knob = div().ml(px(-knob / 2.0)).size(px(knob)).rounded_full().bg(c(theme::SELECTED)).border_2().border_color(c(theme::PANEL));
        area = area.child(div().absolute().top(px((height - theme::KNOB) / 2.0)).left(relative(at(shown))).child(knob));
        area.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.slide_frames(e.position, cx)))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    this.slide_frames(e.position, cx);
                }
            }))
    }

    /// The frame nearest the hand on the slider shown.
    fn slide_frames(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(b), Some(p)) = (geom::get("window-frames"), self.prepare.placing) else { return };
        let t = f64::from((at.x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        let wanted = (t * self.paths.len().saturating_sub(1) as f64).round() as isize;
        self.show_frame(wanted - p.shown as isize, cx);
    }

    /// The column on the window step: what to do, the frame shown and its neighbours, Back and PREPARE ROLL.
    pub fn window_column(&self, key: impl Fn(&'static str, String) -> gpui::Stateful<gpui::Div>, cx: &Context<Self>) -> Vec<AnyElement> {
        let shown = self.prepare.placing.map_or(0, |p| p.shown);
        let count = self.paths.len();
        let frames = div()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_XS))
            .child(self.frames_slider(cx))
            .child(div().text_center().text_color(c(theme::TEXT_SECONDARY)).child(oni_i18n::tr!("{done} of {total}", done = shown + 1, total = count)));
        let back = key("window-back", tr("Back").to_string()).flex_1().on_click(cx.listener(|this, _e, _w, cx| {
            this.prepare.drawn = this.prepare.placing.take().map(|p| p.window);
            this.save_draft(cx);
            cx.notify();
        }));
        let go = key("prepare-roll", tr("PREPARE ROLL").to_string()).flex_1().text_color(c(theme::ACCENT)).on_click(cx.listener(|this, _e, _w, cx| this.prepare_roll(cx)));
        vec![
            div().text_size(px(theme::LABEL_SIZE)).font_weight(gpui::FontWeight::SEMIBOLD).child(SharedString::from(Step::Window.title())).into_any_element(),
            div().text_color(c(theme::TEXT_SECONDARY)).child(SharedString::from(Step::Window.detail(self.prepare.film))).into_any_element(),
            frames.into_any_element(),
            div().flex().gap(px(theme::SPACE_SM)).child(back).child(go).into_any_element(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::fitted;

    #[test]
    fn a_frame_is_laid_whole_and_centred_in_the_card() {
        assert_eq!(fitted(1.5, (600.0, 600.0)), (0.0, 100.0, 600.0, 400.0));
        assert_eq!(fitted(0.5, (600.0, 600.0)), (150.0, 0.0, 300.0, 600.0));
        // Twin: laid by its width alone, a portrait frame would spill past the card's foot.
        let (_, y, _, h) = fitted(0.5, (600.0, 600.0));
        assert!(y + h <= 600.0 && (600.0 / 0.5) > 600.0);
    }
}
