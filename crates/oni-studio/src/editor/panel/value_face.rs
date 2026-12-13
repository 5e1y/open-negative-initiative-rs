//! A slider's value under the hand: its figure on one face between `−` and `+`, each a step of the
//! readout's last shown digit, a click on the figure typing over it, Return or a press elsewhere laying the number.

use crate::ds::text_field::{Committed, Field, Reverted};
use crate::ds::text_field::lines::Look;
use crate::ds::icons::icon;
use crate::ds::Told;
use crate::ds::rail;
use super::own::Own;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, AppContext, Context, Focusable, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*};
use crate::ds::theme::px;

/// The face's width: a key either side of room for the widest figure, as −100.0.
const FACE: f32 = 2.0 * theme::MINI_KEY + 52.0;

impl Studio {
    /// The value of slider `id`, reading `readout`, which opens on its face while the hand rests on it.
    pub fn value_zone(&self, id: &'static str, readout: String, cx: &Context<Self>) -> AnyElement {
        let zone = SharedString::from(format!("value-{id}"));
        let typing = self.editor.panel.typing.as_ref().filter(|(t, _)| *t == id).map(|(_, f)| f.clone());
        let open = typing.is_some();
        let plain = rail::value(id, readout.clone().into()).group_hover(zone.clone(), |s| s.opacity(0.)).when(open, |d| d.opacity(0.));
        let key = |up: bool| {
            let by = if up { 1 } else { -1 };
            let k = div().id(SharedString::from(format!("value-{id}-{by}"))).size(px(theme::MINI_KEY)).flex_none().flex().items_center().justify_center();
            let k = k.rounded(theme::radius_badge()).cursor_pointer().hover(|s| s.bg(c(theme::HAND)));
            let help = if up { oni_i18n::marked("One step higher") } else { oni_i18n::marked("One step lower") };
            let k = k.child(icon(if up { "plus" } else { "minus" }, 10.0, theme::TEXT_SECONDARY)).told(oni_i18n::tr(help));
            k.on_click(cx.listener(move |this, _e, _w, cx| this.step_value(id, by, cx)))
        };
        let middle = div().flex_1().h_full().overflow_hidden().flex().items_center().justify_center();
        let middle = match typing {
            Some(field) => middle.child(field),
            None => {
                let figure = div().id(SharedString::from(format!("value-{id}-figure"))).cursor_text().text_color(c(theme::TEXT)).told(oni_i18n::tr("Click to type a value"));
                let figure = figure.child(oni_params::typed::figure(&readout).to_string());
                middle.child(figure.on_click(cx.listener(move |this, _e, window, cx| this.type_value(id, window, cx))))
            }
        };
        let face = div().absolute().right_0().top(px((theme::LABEL_LINE - theme::MINI_KEY) / 2.0)).w(px(FACE)).h(px(theme::MINI_KEY));
        let face = face.flex().items_center().rounded(theme::radius_badge()).bg(c(theme::CANVAS)).border_1().border_color(c(theme::SEPARATOR));
        let face = face.text_size(px(theme::CAPTION_SIZE)).opacity(0.).group_hover(zone.clone(), |s| s.opacity(1.)).when(open, |d| d.opacity(1.));
        let face = face.child(key(false)).child(middle).child(key(true));
        let zone = div().id(zone.clone()).group(zone).relative().flex_none().min_w(px(FACE)).h(px(theme::LABEL_LINE));
        let zone = zone.flex().items_center().justify_end().child(plain).child(face);
        zone.child(crate::ds::geom::probe(format!("value:{id}"))).into_any_element()
    }

    /// One unit of the readout's last shown digit up or down, a notch on a notched slider.
    fn step_value(&mut self, id: &'static str, by: i32, cx: &mut Context<Self>) {
        if let Some(own) = Own::of(id) {
            return self.own_step(own, by, cx);
        }
        self.step_slider(id, by, cx);
    }

    /// The figure open to type over, empty over photos apart: Return or a press elsewhere lays it, Escape leaves it.
    fn type_value(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let readout = match (Own::of(id), oni_params::get(id).filter(|p| p.slider().is_some())) {
            (Some(own), _) => self.own_readout(own),
            (None, Some(p)) => {
                let shared = p.value_over(&self.store.lives()).and_then(oni_params::Shown::same);
                shared.zip(p.slider()).map_or_else(String::new, |(v, k)| k.readout(v, None))
            }
            (None, None) => return,
        };
        let field = cx.new(|cx| Field::new(oni_params::typed::figure(&readout), SharedString::default(), window, cx));
        field.update(cx, |f, _| f.look = Look::Bare);
        cx.subscribe(&field, move |this, _f, Committed(text), cx| this.value_typed(id, text, cx)).detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| {
            this.editor.panel.typing = None;
            cx.notify();
        })
        .detach();
        let focus = field.read(cx).focus_handle(cx);
        cx.on_focus_out(&focus, window, |this, _e, _w, cx| {
            this.editor.panel.typing = None;
            cx.notify();
        })
        .detach();
        window.focus(&focus, cx);
        self.editor.panel.typing = Some((id, field));
        cx.notify();
    }

    /// `text` typed over slider `id`'s value and laid, as a script's hand does.
    pub fn value_step(&mut self, id: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = Own::of(id).map(Own::id).or_else(|| oni_params::get(id).map(|p| p.id)) else { return };
        self.type_value(id, window, cx);
        if let Some((_, field)) = self.editor.panel.typing.clone() {
            field.update(cx, |f, cx| f.typed(text, cx));
        }
    }

    fn value_typed(&mut self, id: &'static str, text: &str, cx: &mut Context<Self>) {
        self.editor.panel.typing = None;
        if let Some(own) = Own::of(id) {
            self.own_typed(own, text, cx);
            return cx.notify();
        }
        let Some(k) = Self::slider_of(id) else { return };
        // A number that moves a value lights the rail's hues a settle long, as every step but a drag's.
        let moves = |s: &&oni_settings::PipelineSettings| {
            let stored = k.knob.get(s);
            k.typed(s, stored, &k.readout(stored, None), text) != stored
        };
        if self.store.lives().iter().any(moves) {
            rail::stir(id, false);
        }
        self.command(k.typed_on(text), cx);
        cx.notify();
    }
}
