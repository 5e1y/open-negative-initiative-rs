//! The panel's controls under the hand: a slider pressed, dragged, released or nudged, and a choice taken from its list.

use crate::ds::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, Pixels, ScrollDelta, ScrollEvent};
use oni_core::Command;
use oni_core::auto::Modes;
use oni_settings::PipelineSettings;

/// The hand's travel a drag holds at rest or on a paper's mark, in points: felt under a slow hand, a third of the knob.
const DETENT: f32 = 6.0;

/// Where a hand took a slider's knob: the knob's place on the track then and its value, the point its travel counts
/// from, and whether ⌥ asked the finest move; and the scroll events along a slider so far, one step once they stop.
#[derive(Clone, Copy, Default)]
pub struct Grip {
    start: f32,
    from: f32,
    origin: f32,
    fine: bool,
    scrolls: u32,
    scrolling: bool,
}

impl Grip {
    /// Whether a scroll runs along a slider: its knobs stand where it lays them, never springing there.
    pub fn scrolling(&self) -> bool {
        self.scrolling
    }
}

/// A drag from `from` to `to` held at `at` for `width` of the track once it reaches it, then going on less that
/// width, so leaving never jumps; a drag that stays on one side passes freely.
fn held(from: f32, to: f32, at: Option<f32>, width: f32) -> f32 {
    let Some(at) = at else { return to };
    let before = if (from - at).abs() < 1e-4 { 0.0 } else { from - at };
    let after = to - at;
    if before * after > 0.0 {
        to
    } else if after.abs() <= width {
        at
    } else {
        to - width.copysign(after)
    }
}

impl Studio {
    /// The value its paper marks on slider `k`'s track, its own black or white, which a drag holds on as on rest.
    pub(crate) fn paper_mark(k: &oni_params::Slider, s: &PipelineSettings) -> Option<f32> {
        let own = s.paper().and_then(|p| p.rests()).map(|r| r.lifts())?;
        // A paper resting on none, as ONI's tones, marks nothing beside the rail's own rest.
        match k.knob {
            oni_core::knob::Knob::BlackLift => Some(own.0),
            oni_core::knob::Knob::WhiteLift => Some(own.1),
            _ => None,
        }
        .filter(|v| v.abs() > 1e-6)
    }

    pub(crate) fn slider_of(id: &str) -> Option<&'static oni_params::Slider> {
        oni_params::get(id).and_then(|p| p.slider())
    }

    /// The hand's value on the photos shown, as a move from the lowest of their own: each moves as far, keeping its
    /// own offset.
    pub fn set(&mut self, id: &str, value: f32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        let Some(by) = k.anchor(&self.store.lives()).map(|s| value - k.knob.get(s)) else { return };
        if by.abs() > 1e-7 {
            self.command(Command::Step { knob: k.knob, by }, cx);
        }
    }

    /// A slider's rest laid on every photo shown, each on its own rest, where one stands off it.
    fn lay_rest(&mut self, p: &'static oni_params::Param, cx: &mut Context<Self>) {
        if p.moved_over(&self.store.lives(), Modes::current()) {
            p.resting(Modes::current()).into_iter().for_each(|rest| self.command(rest, cx));
        }
    }

    /// A pane's own slider dragged to `at` of its rail: Sensitivity, Per-Channel Levels, the export's quality, a disc.
    fn slide_pane(&mut self, id: &str, at: f32, cx: &mut Context<Self>) {
        match id {
            crate::editor::tools::dedust::auto::SENSITIVITY => self.sense(at, cx),
            crate::export::sheet::QUALITY_TRACK => self.quality_slide(at, cx),
            id => {
                if let Some(disc) = crate::editor::disc::Disc::of(id) {
                    self.slide_disc(disc, at, cx);
                }
            }
        }
    }

    /// A press on a track: a double click lays the rest, a single one takes the knob where it lands.
    pub fn press_track(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if self.rest_on_double(id, e, cx) {
            return;
        }
        if oni_params::get(id).is_none() {
            self.editor.panel.drag = Some(id);
            return self.drag_to(e.position.x, cx);
        }
        self.store.hold();
        self.editor.panel.drag = Some(id);
        let Grip { scrolls, scrolling, .. } = self.editor.panel.grip;
        self.editor.panel.grip = Grip { scrolls, scrolling, ..self.grip_at(id, e) };
        self.drag_to(e.position.x, cx);
    }

    /// A scroll along slider `id` moves it, a trackpad's points a quarter each and a wheel's lines ten points, ⌥ a fifth
    /// as far; a scroll across it is the panel's. Its events are one step, recorded once they stop.
    pub fn scroll_track(&mut self, id: &'static str, e: &ScrollEvent, cx: &mut Context<Self>) {
        let (dx, dy, precise) = match e.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y), true),
            ScrollDelta::Lines(l) => (l.x, l.y, false),
        };
        let (Some(k), Some(b)) = (Self::slider_of(id), geom::get(&format!("track:{id}"))) else { return };
        if dx == 0.0 || dx.abs() <= dy.abs() {
            return;
        }
        cx.stop_propagation();
        let photos = self.store.lives();
        let Some(s) = k.anchor(&photos) else { return };
        let from = k.position(s, k.knob.get(s));
        let at = super::track::asked(from, super::track::scroll_travel(dx, precise), f32::from(b.size.width), e.modifiers.alt);
        let value = k.at(s, super::track::clamped(at));
        self.scroll_held(cx);
        crate::ds::rail::stir(id, true);
        self.set(id, value, cx);
    }

    /// A scroll's event along a track: the hand held from its first, and one step recorded once `SCROLL_IDLE` passes
    /// with no other, unless a press has taken the hand since.
    pub(super) fn scroll_held(&mut self, cx: &mut Context<Self>) {
        self.store.hold();
        let grip = &mut self.editor.panel.grip;
        (grip.scrolls, grip.scrolling) = (grip.scrolls.wrapping_add(1), true);
        let mine = grip.scrolls;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(super::track::SCROLL_IDLE).await;
            let _ = this.update(cx, |this, cx| {
                if this.editor.panel.grip.scrolls != mine {
                    return;
                }
                this.editor.panel.grip.scrolling = false;
                if this.editor.panel.drag.is_none() {
                    this.store.release();
                    this.write_at_rest(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// AppKit's press: the knob taken where it stands, the rail landing it under the pointer, ⌥ keeping it put; photos
    /// apart show no knob, so the hand moves them from where it pressed, counted from the lowest.
    fn grip_at(&self, id: &str, e: &MouseDownEvent) -> Grip {
        let (Some(p), Some(b)) = (oni_params::get(id), geom::get(&format!("track:{id}"))) else { return Grip::default() };
        let photos = self.store.lives();
        let (Some(k), Some(value)) = (p.slider(), p.value_over(&photos)) else { return Grip::default() };
        let Some(s) = k.anchor(&photos) else { return Grip::default() };
        let (from, start) = (value.base(), k.position(s, value.base()));
        let (x, knob) = (f32::from(e.position.x), f32::from(b.origin.x + b.size.width * start));
        let (fine, over) = (e.modifiers.alt, value.same().is_none() || (x - knob).abs() <= crate::ds::theme::KNOB_WIDTH / 2.0);
        Grip { start, from, origin: if fine || over { x } else { knob }, fine, ..Grip::default() }
    }

    /// A double click on a slider's track or label lays its rest, a pane's own slider's too; whether it was one.
    pub fn rest_on_double(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        if e.click_count < 2 {
            return false;
        }
        if let Some(own) = super::own::Own::of(id) {
            self.editor.panel.drag = None;
            self.own_rest(own, cx);
            return true;
        }
        let Some(p) = oni_params::get(id) else { return false };
        self.editor.panel.drag = None;
        self.lay_rest(p, cx);
        true
    }

    pub fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if self.turn_dial(x, cx) {
            return;
        }
        let Some(id) = self.editor.panel.drag else { return };
        if id == super::levels::TRACK {
            return self.levels_slide(f32::from(x), cx);
        }
        let Some(b) = geom::get(&format!("track:{id}")) else { return };
        let Some(k) = Self::slider_of(id) else { return self.slide_pane(id, ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0), cx) };
        let photos = self.store.lives();
        let Some(s) = k.anchor(&photos) else { return };
        let (g, reach) = (self.editor.panel.grip, f32::from(b.size.width).max(1.0));
        let to = g.start + (f32::from(x) - g.origin) / reach * if g.fine { super::track::FINE } else { 1.0 };
        // A drag landing on rest or the mark lays that value itself, never the track's round trip near it.
        let mark = oni_params::shown::shared(photos.iter().map(|s| Self::paper_mark(k, s))).flatten();
        let ends: Vec<f32> = oni_params::get(id).and_then(|p| p.rest_over(&photos, Modes::current())).into_iter().chain(mark).collect();
        let at = match g.fine {
            true => to,
            false => ends.iter().fold(to, |to, &v| held(g.start, to, Some(k.position(s, v)), DETENT / reach)),
        }
        .clamp(0.0, 1.0);
        let landed = ends.iter().copied().find(|&v| (k.position(s, v) - at).abs() < 1e-5);
        let value = landed.unwrap_or_else(|| k.at(s, at));
        // A notched slider moves each photo by the notches the hand crosses, so each lands on one of its own.
        match k.levels(s).is_some() {
            true => {
                let notched = k.dragged(id, s, g.from, value);
                self.command(notched, cx);
            }
            false => self.set(id, value, cx),
        }
    }

    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.editor.crop.dial = None;
        if self.editor.panel.drag.take().is_some_and(|id| oni_params::get(id).is_none()) {
            if self.levels_release() | self.editors_release() {
                self.write_at_rest(cx);
            }
            return cx.notify();
        }
        self.store.release();
        self.write_at_rest(cx);
        cx.notify();
    }

    /// `−` and `+`: a notch on a notched slider, three units of the readout's last digit on the others.
    pub fn nudge(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        self.step_slider(id, if up { oni_params::typed::PRESS } else { -oni_params::typed::PRESS }, cx);
    }

    /// Slider `id` moved `by` units of its readout's last digit, or a notch its way on a notched one, on each photo
    /// shown from its own value, its hues stirred.
    pub fn step_slider(&mut self, id: &str, by: i32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        crate::ds::rail::stir(id, false);
        self.command(k.stepped_on(by), cx);
    }

    /// The option keyed `key` taken on every photo shown, each keeping its own other values.
    pub fn choose(&mut self, id: &str, key: Option<&str>, cx: &mut Context<Self>) {
        self.listing = None;
        let Some(c) = oni_params::get(id).and_then(|p| p.choice()) else { return };
        self.command(c.taken(key), cx);
    }
}

/// Where a hand takes slider `id`: its knob, or the band of photos apart, which shows none.
fn grip(id: &str) -> Option<gpui::Bounds<Pixels>> {
    geom::get(&format!("knob:{id}")).or_else(|| geom::get(&format!("band:{id}")))
}

/// `lines` of a wheel, or a trackpad's points when `precise`, scrolled along over slider `id`'s knob, one event.
pub fn scroll_on(id: &str, along: f32, precise: bool, cx: &mut gpui::AsyncApp) {
    let Some(b) = grip(id) else { return };
    let delta = match precise {
        true => ScrollDelta::Pixels(gpui::point(gpui::px(along), gpui::px(0.0))),
        false => ScrollDelta::Lines(gpui::point(along, 0.0)),
    };
    let e = gpui::PlatformInput::Scroll(ScrollEvent { position: b.center(), delta, ..Default::default() });
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| window.dispatch_event(e, cx));
    });
}

/// A hand pressing slider `id`'s knob, moving it `by` points a point at a time, ⌥ held when `alt`, and letting go,
/// through the window's own events, a frame apart as a hand's are, so the drag's listeners are laid.
pub async fn slide(id: &str, by: f32, alt: bool, cx: &mut gpui::AsyncApp) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
    let Some(b) = grip(id) else { return };
    let (button, modifiers, from) = (MouseButton::Left, Modifiers { alt, ..Modifiers::default() }, b.center());
    let at = |d: f32| gpui::point(from.x + gpui::px(d), from.y);
    let steps = by.abs().ceil().max(1.0) as usize;
    let moves = (1..=steps).map(|i| PlatformInput::MouseMove(MouseMoveEvent { position: at(by * i as f32 / steps as f32), pressed_button: Some(button), modifiers }));
    let down = PlatformInput::MouseDown(MouseDownEvent { button, position: from, modifiers, click_count: 1, first_mouse: false });
    let events: Vec<_> = std::iter::once(down).chain(moves).chain([PlatformInput::MouseUp(MouseUpEvent { button, position: at(by), modifiers, click_count: 1 })]).collect();
    for e in events {
        cx.update(|cx| {
            let Some(w) = cx.windows().first().copied() else { return };
            let _ = w.update(cx, |_, window, cx| window.dispatch_event(e, cx));
        });
        cx.background_executor().timer(std::time::Duration::from_millis(17)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::held;

    #[test]
    fn a_drag_holds_at_rest_then_goes_on_less_the_detent() {
        let width = 0.03;
        assert_eq!(held(0.5, 0.52, Some(0.5), width), 0.5);
        assert!((held(0.5, 0.6, Some(0.5), width) - 0.57).abs() < 1e-6);
        assert!((held(0.7, 0.4, Some(0.5), width) - 0.43).abs() < 1e-6, "a drag crossing rest holds there too");
        // Twin: a drag staying on one side of rest passes freely.
        assert_eq!(held(0.7, 0.6, Some(0.5), width), 0.6);
    }
}
