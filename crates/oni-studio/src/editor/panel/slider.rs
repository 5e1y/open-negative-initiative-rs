//! A parameter's slider in the panel: its label, its readout naming the notch it stands on, the rail between `−` and
//! `+`, its hues out while the hand is on its block, and out of reach, its value kept, where the render leaves it out.

use crate::ds::keycap::touch;
use crate::ds::theme;
use crate::ds::{Told, rail};
use crate::studio::Studio;
use gpui::{AnyElement, Context, KeyDownEvent, MouseButton, MouseDownEvent, SharedString, div, prelude::*};
use oni_core::auto::Modes;
use oni_i18n::{marked, tr};
use oni_params::typed::{PRESS, pressed};
use oni_params::{Param, Slider};

/// ⇧'s step with an arrow, in units of the readout's last digit.
const BIG: i32 = 10;

impl Studio {
    /// The parameter's slider: its rest and levels ticked, a double click on the rail laying the rest.
    pub(super) fn slider(&self, p: &'static Param, k: &'static Slider, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let (id, idle) = (p.id, (p.idle)(s));
        let v = k.knob.get(s);
        let shown = match self.editor.sheet.spans.get(id) {
            Some(&(lo, hi)) => k.span_readout(v + lo, v + hi, None),
            None => k.readout(v, None),
        };
        let readout = named(shown.clone(), k.level_name(s, v).map(tr));
        let rest = p.rest(s, Modes::current()).into_iter().chain(Self::paper_mark(k, s)).map(|r| k.position(s, r)).collect();
        let r = rail::Rail { at: k.position(s, v), rest, levels: Vec::new(), ground: None };
        let levels = k.levels(s).unwrap_or_default().into_iter().map(|l| k.position(s, l)).collect();
        let area = match id == crate::editor::tools::crop::dial::ANGLE {
            true => {
                let (low, high) = oni_settings::frame::Geometry::ANGLE_RANGE;
                let ring = crate::editor::tools::crop::dial::dial(id, v, (low.round() as i32, high.round() as i32), self.editor.panel.drag == Some(id));
                ring.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.grab_dial(e, cx)))
            }
            false => {
                // A block's hue rails come out together under a hand anywhere on it, each hue under the end its label names.
                let near = !idle && touch(&format!("block:{}", p.block), true).over;
                let look = rail::Look { near, fill: rail::fill(p.lit_on(s)), ..rail::look(k, self.editor.panel.drag == Some(id)) };
                // Tab alone gives the track the keyboard, its arrows stepping it; its `−` and `+` are the hand's.
                let walked = SharedString::from(format!("track-{id}"));
                rail::lit(id, rail::Rail { levels, ..r }, look).when(!idle, |track| {
                    let track = track
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)))
                        .on_scroll(cx.listener(move |this, e: &gpui::ScrollEvent, _w, cx| this.scroll_track(id, e, cx)))
                        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _w, cx| this.arrowed(id, e, cx)));
                    crate::ds::keycap::focus::control(track, &walked, theme::px(theme::SLIDER_HEIGHT / 2.0))
                })
            }
        };
        let (name, notched, step) = (tr(p.label_on(s)), k.levels(s).is_some(), pressed(&shown, PRESS));
        let key = |up: bool| {
            let words = match (notched, step.is_empty(), up) {
                (true, _, false) => marked("{} −: one level lower"),
                (true, _, true) => marked("{} +: one level higher"),
                (false, true, false) => marked("{} −: lower"),
                (false, true, true) => marked("{} +: higher"),
                (false, false, false) => marked("{} −: lower by {}"),
                (false, false, true) => marked("{} +: higher by {}"),
            };
            let key = rail::nudge(id, up).told(tr(words).replacen("{}", name, 1).replacen("{}", &step, 1));
            match idle {
                true => key.opacity(theme::DISABLED),
                false => key.on_click(cx.listener(move |this, _e, _w, cx| this.nudge(id, up, cx))),
            }
        };
        let label = div().id(SharedString::from(format!("label-{id}"))).child(super::text(p.label_on(s)));
        let (label, value) = match idle {
            true => (label.opacity(theme::DISABLED), rail::value(id, readout.into()).opacity(theme::DISABLED).into_any_element()),
            false => {
                let label = label.told(tr("Double-click to bring it back to rest"));
                let label = label.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                    this.rest_on_double(id, e, cx);
                }));
                (label, self.value_zone(id, readout, cx))
            }
        };
        // Out of reach, the hand neither lights nor sinks it, and the panel still scrolls under it.
        let veil = idle.then(|| div().absolute().inset_0().block_mouse_except_scroll());
        rail::row(id, label, value, key(false), area, key(true)).children(veil).into_any_element()
    }

    /// An arrow on the slider holding the keyboard: a unit of its readout's last digit its way, `BIG` with ⇧, a notch
    /// on a notched one; any other key, or one under ⌘, ⌃ or ⌥, left to the window.
    fn arrowed(&mut self, id: &'static str, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = e.keystroke.modifiers;
        let by = match e.keystroke.key.as_str() {
            "right" | "up" => 1,
            "left" | "down" => -1,
            _ => 0,
        };
        if by == 0 || m.control || m.platform || m.alt {
            return;
        }
        cx.stop_propagation();
        self.step_slider(id, if m.shift { by * BIG } else { by }, cx);
    }
}

/// A readout on a notched track: its number, then the name of the notch it stands on.
fn named(readout: String, notch: Option<&str>) -> String {
    match notch {
        Some(name) => format!("{readout} · {name}"),
        None => readout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notched_readout_names_its_notch_after_its_number() {
        assert_eq!(named("25%".into(), Some("Medium")), "25% · Medium");
        // Twin: off a notch the number stands alone.
        assert_eq!(named("25%".into(), None), "25%");
    }
}
