//! A pane's own slider, a value the studio keeps rather than a parameter: a disc's size, Auto De-dust's Sensitivity, a
//! Mixer band's field. Each answers the hand as a parameter's does: `−` and `+` telling their step, a scroll along it,
//! the keyboard on Tab with its arrows, and a value typed over its readout.

use super::plots::TRACKS;
use super::slider::{arrow, key_tip};
use crate::ds::{Told, rail};
use crate::editor::disc::Disc;
use crate::editor::tools::dedust::auto::SENSITIVITY;
use crate::studio::Studio;
use gpui::{Context, Div, KeyDownEvent, ScrollDelta, ScrollEvent, SharedString, Stateful, prelude::*};
use oni_i18n::tr;
use oni_params::mixer;
use oni_params::typed::PRESS;
use oni_settings::spectrogram::Band;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    Disc(Disc),
    Sensitivity,
    /// The chosen band's field: hue, saturation or luminance.
    Band(usize),
}

impl Own {
    pub fn of(id: &str) -> Option<Own> {
        let band = || TRACKS.iter().position(|t| *t == id).map(Own::Band);
        Disc::of(id).map(Own::Disc).or_else(|| (id == SENSITIVITY).then_some(Own::Sensitivity)).or_else(band)
    }

    pub fn id(self) -> &'static str {
        match self {
            Own::Disc(d) => d.id(),
            Own::Sensitivity => SENSITIVITY,
            Own::Band(field) => TRACKS[field],
        }
    }
}

impl Studio {
    fn band_chosen(&self) -> Band {
        Band::ALL[self.editor.panel.plots.band.min(7)]
    }

    /// Its readout, whose last digit is its unit: a disc's pixel, Sensitivity's percent, a band's degree or percent.
    pub fn own_readout(&self, own: Own) -> String {
        match own {
            Own::Disc(d) => format!("{:.0} px", d.size(&self.prefs)),
            Own::Sensitivity => format!("{:.0}%", self.editor.finder.sensitivity * 100.0),
            Own::Band(field) => mixer::readout(field, mixer::value(self.settings(), self.band_chosen(), field)),
        }
    }

    /// Its knob's place along its rail.
    fn own_place(&self, own: Own) -> f32 {
        match own {
            Own::Disc(d) => d.place(&self.prefs),
            Own::Sensitivity => self.editor.finder.sensitivity,
            Own::Band(field) => mixer::place(self.settings(), self.band_chosen(), field),
        }
    }

    /// It laid at `at` of its rail.
    pub(super) fn own_slide(&mut self, own: Own, at: f32, cx: &mut Context<Self>) {
        match own {
            Own::Disc(d) => self.slide_disc(d, at, cx),
            Own::Sensitivity => self.sense(at, cx),
            Own::Band(field) => self.editor_write(mixer::slid(self.settings(), self.band_chosen(), field, at), cx),
        }
    }

    /// It moved `by` units of its readout's last digit from where the readout shows it, its hues stirred.
    pub fn own_step(&mut self, own: Own, by: i32, cx: &mut Context<Self>) {
        rail::stir(own.id(), false);
        match own {
            Own::Disc(d) => {
                let size = d.size(&self.prefs);
                self.resize_disc(d, size.round() + f64::from(by) - size, cx);
            }
            Own::Sensitivity => self.sense(((self.editor.finder.sensitivity * 100.0).round() + by as f32) / 100.0, cx),
            Own::Band(field) => self.editor_write(mixer::stepped(self.settings(), self.band_chosen(), field, by), cx),
        }
    }

    /// It laid at its rest, as a double click on its rail asks: a disc's first size, no Sensitivity, a band's field at none.
    pub fn own_rest(&mut self, own: Own, cx: &mut Context<Self>) {
        match own {
            Own::Disc(d) => self.resize_disc(d, d.rest() - d.size(&self.prefs), cx),
            Own::Sensitivity => self.sense(0.0, cx),
            Own::Band(field) => self.editor_write(mixer::with_value(self.settings(), self.band_chosen(), field, 0.0), cx),
        }
    }

    /// A number typed over its readout, laid where the readout would write it.
    pub(super) fn own_typed(&mut self, own: Own, text: &str, cx: &mut Context<Self>) {
        let by = oni_params::typed::steps(&self.own_readout(own), text);
        if by != 0 {
            self.own_step(own, by, cx);
        }
    }

    /// A scroll along it moves it as along a parameter's; a band's events are one step of the history.
    fn own_scroll(&mut self, own: Own, e: &ScrollEvent, cx: &mut Context<Self>) {
        let (dx, dy, precise) = match e.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y), true),
            ScrollDelta::Lines(l) => (l.x, l.y, false),
        };
        let Some(b) = crate::ds::geom::get(&format!("track:{}", own.id())) else { return };
        if dx == 0.0 || dx.abs() <= dy.abs() {
            return;
        }
        cx.stop_propagation();
        let at = super::track::asked(self.own_place(own), super::track::scroll_travel(dx, precise), f32::from(b.size.width), e.modifiers.alt);
        if matches!(own, Own::Band(_)) {
            self.scroll_held(cx);
        }
        rail::stir(own.id(), true);
        self.own_slide(own, super::track::clamped(at), cx);
    }

    /// Each own slider's readout under its id, for a check.
    pub fn own_state(&self) -> serde_json::Value {
        let all = [Own::Disc(Disc::Brush), Own::Disc(Disc::Picker), Own::Sensitivity, Own::Band(0), Own::Band(1), Own::Band(2)];
        all.into_iter().map(|o| (o.id().to_string(), serde_json::Value::from(self.own_readout(o)))).collect::<serde_json::Map<_, _>>().into()
    }

    /// Its row under `label`: the value's face, the `track` the caller presses between `−` and `+`, which tell their
    /// step; the track takes a scroll along it, and the keyboard on Tab, its arrows stepping it.
    pub fn own_row(&self, own: Own, label: &'static str, track: Stateful<Div>, cx: &Context<Self>) -> Div {
        let (id, readout) = (own.id(), self.own_readout(own));
        let key = |up: bool| {
            let tip = key_tip(tr(label), &readout, false, up);
            let by = if up { PRESS } else { -PRESS };
            rail::nudge(id, up).told(tip).on_click(cx.listener(move |this, _e, _w, cx| this.own_step(own, by, cx)))
        };
        let track = track.on_scroll(cx.listener(move |this, e: &ScrollEvent, _w, cx| this.own_scroll(own, e, cx))).on_key_down(cx.listener(
            move |this, e: &KeyDownEvent, _w, cx| {
                if let Some(by) = arrow(e) {
                    cx.stop_propagation();
                    this.own_step(own, by, cx);
                }
            },
        ));
        let walked = SharedString::from(format!("track-{id}"));
        let track = crate::ds::keycap::focus::control(track, &walked, crate::ds::theme::px(crate::ds::theme::SLIDER_HEIGHT / 2.0));
        let (minus, plus) = (key(false), key(true));
        rail::row(id, SharedString::from(tr(label)), self.value_zone(id, readout, cx), minus, track, plus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_own_slider_is_found_by_its_id() {
        for own in [Own::Disc(Disc::Brush), Own::Disc(Disc::Picker), Own::Sensitivity, Own::Band(0), Own::Band(1), Own::Band(2)] {
            assert_eq!(Own::of(own.id()), Some(own));
        }
        // Twin: a parameter's id is no own slider.
        assert_eq!(Own::of("print.exposure"), None);
    }
}
