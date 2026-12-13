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
use oni_params::shown::shared;
use oni_params::{Param, Shown, Slider};

/// ⇧'s step with an arrow, in units of the readout's last digit.
const BIG: i32 = 10;

impl Studio {
    /// The parameter's slider over the photos shown: their value, or Mixed and the band their own values span, its rest
    /// and levels ticked where they share them, a double click on the rail laying each photo's rest.
    pub(super) fn slider(&self, p: &'static Param, k: &'static Slider, cx: &Context<Self>) -> AnyElement {
        let photos = self.store.lives();
        let Some(s) = k.anchor(&photos) else { return div().into_any_element() };
        let (id, idle, value) = (p.id, p.idle_over(&photos), p.value_over(&photos).unwrap_or(Shown::Same(k.knob.get(s))));
        let v = value.base();
        let (shown, readout) = match value {
            Shown::Same(v) => (k.readout(v, None), named(k.readout(v, None), k.level_name(s, v).map(tr))),
            Shown::Mixed { .. } => (tr("Mixed").to_string(), tr("Mixed").to_string()),
        };
        let mark = shared(photos.iter().map(|s| Self::paper_mark(k, s))).flatten();
        let rest = p.rest_over(&photos, Modes::current()).into_iter().chain(mark).map(|r| k.position(s, r)).collect();
        let r = rail::Rail { at: value.map(|v| k.position(s, v)), rest, levels: Vec::new(), ground: None };
        let levels = k.levels_over(&photos).unwrap_or_default().into_iter().map(|l| k.position(s, l)).collect();
        let area = match id == crate::editor::tools::crop::dial::ANGLE {
            true => {
                let (low, high) = oni_settings::frame::Geometry::ANGLE_RANGE;
                let ring = crate::editor::tools::crop::dial::dial(id, v, (low.round() as i32, high.round() as i32), self.editor.panel.drag == Some(id));
                ring.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.grab_dial(e, cx)))
            }
            false => {
                // A block's hue rails come out together under a hand anywhere on it, each hue under the end its label names.
                let near = !idle && touch(&format!("block:{}", p.block), true).over;
                let look = rail::Look { near, fill: rail::fill(p.lit_over(&photos)), ..rail::look(k, self.editor.panel.drag == Some(id)) };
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
        let (name, notched) = (tr(p.label_over(&photos)), k.levels(s).is_some());
        let key = |up: bool| {
            let key = rail::nudge(id, up).told(key_tip(name, &shown, notched, up));
            match idle {
                true => key.opacity(theme::DISABLED),
                false => key.on_click(cx.listener(move |this, _e, _w, cx| this.nudge(id, up, cx))),
            }
        };
        let label = div().id(SharedString::from(format!("label-{id}"))).child(super::text(p.label_over(&photos)));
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
        if let Some(by) = arrow(e) {
            cx.stop_propagation();
            self.step_slider(id, by, cx);
        }
    }
}

/// The steps an arrow asks of the slider holding the keyboard, a unit its way and `BIG` with ⇧; none for any other key,
/// or for one under ⌘, ⌃ or ⌥, which the window keeps.
pub(super) fn arrow(e: &KeyDownEvent) -> Option<i32> {
    let m = e.keystroke.modifiers;
    let by = match e.keystroke.key.as_str() {
        "right" | "up" => 1,
        "left" | "down" => -1,
        _ => return None,
    };
    (!(m.control || m.platform || m.alt)).then_some(if m.shift { by * BIG } else { by })
}

/// The tip of a slider's `−` or `+`, `up` for `+`: the slider `name`d, the way, and what a press moves read off its
/// `readout`, a level where it is `notched`.
pub(super) fn key_tip(name: &str, readout: &str, notched: bool, up: bool) -> String {
    let step = pressed(readout, PRESS);
    let words = match (notched, step.is_empty(), up) {
        (true, _, false) => marked("{} −: one level lower"),
        (true, _, true) => marked("{} +: one level higher"),
        (false, true, false) => marked("{} −: lower"),
        (false, true, true) => marked("{} +: higher"),
        (false, false, false) => marked("{} −: lower by {}"),
        (false, false, true) => marked("{} +: higher by {}"),
    };
    tr(words).replacen("{}", name, 1).replacen("{}", &step, 1)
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
    fn a_key_s_tip_names_the_slider_the_way_and_three_units_of_its_readout() {
        assert_eq!(key_tip("Brush size", "40 px", false, true), "Brush size +: higher by 3 px");
        assert_eq!(key_tip("Sensitivity", "12%", false, false), "Sensitivity −: lower by 3%");
        assert_eq!(key_tip("Grain", "25%", true, true), "Grain +: one level higher");
        // Twin: a press is never read as a whole unit of the readout's last digit.
        assert_ne!(key_tip("Brush size", "40 px", false, true), "Brush size +: higher by 1 px");
    }

    #[test]
    fn a_notched_readout_names_its_notch_after_its_number() {
        assert_eq!(named("25%".into(), Some("Medium")), "25% · Medium");
        // Twin: off a notch the number stands alone.
        assert_eq!(named("25%".into(), None), "25%");
    }
}
