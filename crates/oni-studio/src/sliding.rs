//! The panel's controls under the hand: a slider pressed, dragged, released or nudged, and a choice taken from its list.

use crate::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, Pixels};
use oni_core::Command;
use oni_core::auto::Modes;

impl Studio {
    pub(crate) fn slider_of(id: &str) -> Option<&'static oni_params::Slider> {
        oni_params::get(id).and_then(|p| p.slider())
    }

    /// The hand's value on the open frame, as a move from where it stands: frames together move as far, each keeping
    /// its own offset, as `oni_engine::store::moved` says.
    pub fn set(&mut self, id: &str, value: f32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        let by = value - k.knob.get(self.settings());
        if by.abs() > 1e-7 {
            self.command(Command::Step { knob: k.knob, by }, cx);
        }
    }

    /// A slider's rest laid on every frame shown, the value itself rather than a move.
    fn lay_rest(&mut self, id: &str, rest: f32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        if self.together() || (k.knob.get(self.settings()) - rest).abs() > 1e-7 {
            self.command(Command::Set { knob: k.knob, value: rest }, cx);
        }
    }

    /// A press on a track: a double click lays the rest, a single one takes the knob where it lands.
    pub fn press_track(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if oni_params::get(id).is_none() {
            self.drag = Some(id);
            return self.drag_to(e.position.x, cx);
        }
        if self.rest_on_double(id, e, cx) {
            return;
        }
        self.store.hold();
        self.drag = Some(id);
        self.drag_to(e.position.x, cx);
    }

    /// A double click on a slider's track or label lays its rest; whether it was one.
    pub fn rest_on_double(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(p) = oni_params::get(id).filter(|_| e.click_count >= 2) else { return false };
        self.drag = None;
        if let Some(rest) = p.rest(self.settings(), Modes::current()) {
            self.lay_rest(id, rest, cx);
        }
        true
    }

    pub fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if self.turn_dial(x, cx) {
            return;
        }
        let Some(id) = self.drag else { return };
        let Some(b) = geom::get(&format!("track:{id}")) else { return };
        let at = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        match Self::slider_of(id) {
            Some(k) => self.set(id, k.at(self.settings(), at), cx),
            None => self.slide_pane(id, at, cx),
        }
    }

    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.dial = None;
        if self.drag.take().is_some_and(|id| oni_params::get(id).is_none()) {
            self.levels_release();
            return cx.notify();
        }
        self.store.release();
        self.write_at_rest(cx);
        cx.notify();
    }

    /// `−` and `+`: a notch on a notched slider, three units of the readout's last digit on the others.
    pub fn nudge(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        let s = self.settings();
        let v = k.shown_steps(s, k.knob.get(s), if up { 3 } else { -3 });
        self.set(id, v, cx);
    }

    pub fn choose(&mut self, id: &str, key: Option<&str>, cx: &mut Context<Self>) {
        self.listing = None;
        let Some(c) = oni_params::get(id).and_then(|p| p.choice()) else { return };
        let next = (c.choose)(self.settings(), key);
        self.command(Command::Write(Box::new(next)), cx);
    }
}
