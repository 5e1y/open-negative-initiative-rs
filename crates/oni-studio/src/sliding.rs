//! The panel's controls under the hand: a slider pressed, dragged, released or nudged, and a choice taken from its list.

use crate::geom;
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, Pixels};
use oni_core::Command;
use oni_core::auto::Modes;

impl Studio {
    fn slider_of(id: &str) -> Option<&'static oni_params::Slider> {
        oni_params::get(id).and_then(|p| p.slider())
    }

    pub fn set(&mut self, id: &str, value: f32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        if (k.knob.get(self.settings()) - value).abs() > 1e-7 {
            self.command(Command::Set { knob: k.knob, value }, cx);
        }
    }

    /// A press on a track: a double click lays the rest, a single one takes the knob where it lands.
    pub fn press_track(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(p) = oni_params::get(id) else { return };
        if e.click_count >= 2 {
            self.drag = None;
            if let Some(rest) = p.rest(self.settings(), Modes::current()) {
                self.set(id, rest, cx);
            }
            return;
        }
        self.store.hold();
        self.drag = Some(id);
        self.drag_to(e.position.x, cx);
    }

    pub fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(id) = self.drag else { return };
        let (Some(k), Some(b)) = (Self::slider_of(id), geom::get(&format!("track:{id}"))) else { return };
        let at = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        let v = k.at(self.settings(), at);
        self.set(id, v, cx);
    }

    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        self.store.release();
        self.write_at_rest(cx);
        cx.notify();
    }

    /// `−` and `+`: a notch on a notched slider, three steps on the others.
    pub fn nudge(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        let s = self.settings();
        let steps = if k.levels(s).is_some() { 1 } else { 3 };
        let mut v = k.knob.get(s);
        for _ in 0..steps {
            v = k.stepped(s, v, up);
        }
        self.set(id, v, cx);
    }

    pub fn choose(&mut self, id: &str, key: Option<&str>, cx: &mut Context<Self>) {
        self.listing = None;
        let Some(c) = oni_params::get(id).and_then(|p| p.choice()) else { return };
        let next = (c.choose)(self.settings(), key);
        self.command(Command::Write(Box::new(next)), cx);
    }
}
