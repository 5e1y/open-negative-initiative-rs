//! The roll's flat-field sliders in Prepare's column, Amount, Temperature and Tint, on the editor's own parameters: a
//! press takes the knob where it lands and a drag follows the hand anywhere in the window until it lets go.

use crate::ds::rail::{self, Rail};
use crate::ds::theme;
use crate::studio::Studio;
use gpui::{AnyElement, Context, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, SharedString, canvas, prelude::*};
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use oni_settings::frame::FlatField;

/// The hand anywhere on the Flat-field section, which brings its rails' hues out as on a panel block.
pub const NEAR: &str = "block:prepare-flat";

/// Each slider's parameter and its rail's own id, Temperature and Tint laid on a colour roll alone.
const SLIDERS: [(&str, &str); 3] = [("flat.amount", "prepare.flat.amount"), ("flat.temperature", "prepare.flat.temperature"), ("flat.tint", "prepare.flat.tint")];

/// The settings a slider reads the roll's flat-field on.
fn on(flat: &FlatField) -> PipelineSettings {
    PipelineSettings { flat_field: flat.clone(), ..PipelineSettings::default() }
}

fn slider_of(rail: &str) -> Option<&'static oni_params::Slider> {
    let (param, _) = SLIDERS.iter().find(|(_, r)| *r == rail)?;
    oni_params::get(param)?.slider()
}

impl Studio {
    /// Amount, then Temperature and Tint on a colour roll; out of reach until a mask is chosen.
    pub(crate) fn roll_flat_sliders(&self, flat: &FlatField, masked: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let colour = self.prepare.film != oni_settings::ConversionMode::Monochrome;
        let shown = SLIDERS.iter().filter(|(param, _)| colour || *param == "flat.amount");
        let rows = shown.filter_map(|&(_, id)| self.roll_flat_slider(id, flat, masked, cx));
        rows.chain(self.prepare_follow(cx)).collect()
    }

    /// While a hand drags one of the column's rails, the window's moves and its release, wherever the pointer goes.
    pub(crate) fn prepare_follow(&self, cx: &Context<Self>) -> Option<AnyElement> {
        self.prepare.digitised.sliding?;
        let entity = cx.entity();
        let follow = canvas(|_, _, _| (), move |_, (), window, _| {
            let e = entity.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                if phase == DispatchPhase::Bubble {
                    e.update(cx, |this, cx| match ev.pressed_button {
                        Some(MouseButton::Left) => this.slide_prepare(ev.position.x, cx),
                        _ => this.release_prepare(cx),
                    });
                }
            });
            let e = entity.clone();
            window.on_mouse_event(move |_ev: &MouseUpEvent, phase, _w, cx| {
                if phase == DispatchPhase::Bubble {
                    e.update(cx, |this, cx| this.release_prepare(cx));
                }
            });
        });
        Some(follow.size_0().into_any_element())
    }

    fn slide_prepare(&mut self, x: Pixels, cx: &mut Context<Self>) {
        match self.prepare.digitised.sliding {
            Some(crate::prepare::panel::FRAMES) => self.slide_frames(x, cx),
            Some(_) => self.slide_roll_flat(x, cx),
            None => {}
        }
    }

    fn roll_flat_slider(&self, id: &'static str, flat: &FlatField, masked: bool, cx: &Context<Self>) -> Option<AnyElement> {
        let (k, s) = (slider_of(id)?, on(flat));
        let v = k.knob.get(&s);
        let rest = k.position(&s, k.knob.get(&on(&FlatField::default())));
        let r = Rail { at: oni_params::Shown::Same(k.position(&s, v)), rest: vec![rest], levels: Vec::new(), ground: None };
        let near = masked && crate::ds::keycap::touch(NEAR, true).over;
        let track = rail::lit(id, r, rail::Look { near, ..rail::look(k, self.prepare.digitised.sliding == Some(id)) });
        let track = track.when(masked, |t| t.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_roll_flat(id, e, cx))));
        let key = |up: bool| rail::nudge(id, up).when(masked, |k| k.on_click(cx.listener(move |this, _e, _w, cx| this.nudge_roll_flat(id, up, cx))));
        let label = SharedString::from(tr(oni_params::get(SLIDERS.iter().find(|(_, r)| *r == id)?.0)?.label));
        let row = rail::row(id, label, rail::value(id, k.readout(v, None).into()), key(false), track, key(true));
        Some(row.when(!masked, |r| r.opacity(theme::DISABLED)).into_any_element())
    }

    fn set_roll_flat(&mut self, id: &str, value: f32, cx: &mut Context<Self>) {
        let Some(k) = slider_of(id) else { return };
        let flat = k.knob.set(&on(&self.flat()), value).flat_field;
        self.prepare.digitised.flat = Some(flat);
        cx.notify();
    }

    fn press_roll_flat(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if !self.prepare.busy() {
            self.prepare.digitised.sliding = Some(id);
            self.slide_roll_flat(e.position.x, cx);
        }
    }

    /// The slider held, its knob under the hand along its rail.
    fn slide_roll_flat(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(id) = self.prepare.digitised.sliding else { return };
        let (Some(k), Some(b)) = (slider_of(id), crate::ds::geom::get(&format!("track:{id}"))) else { return };
        let at = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        self.set_roll_flat(id, k.at(&on(&self.flat()), at), cx);
    }

    /// The hand let go: a flat-field's value kept in the draft.
    fn release_prepare(&mut self, cx: &mut Context<Self>) {
        if self.prepare.digitised.sliding.take().is_some() {
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// `−` and `+`: three units of the readout's last digit.
    fn nudge_roll_flat(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let Some(k) = slider_of(id) else { return };
        let s = on(&self.flat());
        self.set_roll_flat(id, k.shown_steps(&s, k.knob.get(&s), if up { 3 } else { -3 }), cx);
        self.save_draft(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rail's position reads back the flat-field value it lays, on each of the three; twin: Temperature's rail does not
    /// move the Amount.
    #[test]
    fn a_roll_flat_slider_lays_its_own_value_and_no_other() {
        let flat = FlatField { amount: 0.5, temperature: 0.2, tint: -0.4, ..FlatField::default() };
        for (_, id) in SLIDERS {
            let k = slider_of(id).unwrap();
            let s = on(&flat);
            let at = k.position(&s, k.knob.get(&s));
            assert!((k.at(&s, at) - k.knob.get(&s)).abs() < 1e-4, "{id}");
        }
        let k = slider_of("prepare.flat.temperature").unwrap();
        let laid = k.knob.set(&on(&flat), 0.6).flat_field;
        assert!((laid.temperature - 0.6).abs() < 1e-6 && (laid.amount - 0.5).abs() < 1e-6, "twin: Temperature moves only itself");
        assert_ne!(laid.temperature, flat.temperature);
    }
}
