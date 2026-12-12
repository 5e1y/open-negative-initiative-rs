//! An automation's keys in the panel: a block head's mini key, or a row of tabs under its parameter's label, lit while
//! the photo stands on what each laid, and out of reach, their words kept, while a reading is under way.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, Stateful, div, prelude::*};
use oni_i18n::tr;
use oni_params::{Automation, Param};

impl Studio {
    /// An automation's key at its block's head; none on a photo it serves not and stands not on.
    pub(super) fn head_key(&self, a: &'static dyn Automation, cx: &Context<Self>) -> Option<AnyElement> {
        let s = self.settings();
        let on = a.shown(s);
        if !a.serves(s) && !on {
            return None;
        }
        let key = ds::mini(format!("auto-{}", a.id()), None, Some(tr(a.label()).into()), self.editor.reading.is_none());
        Some(self.pressed_by(key.when(on, |d| d.bg(c(theme::ON_FACE))), a, cx).into_any_element())
    }

    /// `key` told by its automation's tip and laying it once pressed, the selection's photos asked first.
    fn pressed_by(&self, key: Stateful<Div>, a: &'static dyn Automation, cx: &Context<Self>) -> Stateful<Div> {
        let key = key.when(!a.tip().is_empty(), |k| k.told(tr(a.tip())));
        key.on_click(cx.listener(move |this, _e, window, cx| {
            cx.stop_propagation();
            if this.editor.reading.is_none() && !this.balance_several(a.id(), window, cx) {
                this.automate(a, cx);
            }
        }))
    }

    /// A row of keys, one per automation the parameter carries, as tabs under its label, what a press reaches under them.
    pub(super) fn keys(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let keys = p.automations.iter().map(|a| self.pressed_by(ds::segment(format!("auto-{}", a.id()), tr(a.label()), a.shown(s)), &**a, cx));
        // While a reading is under way the keys keep their words, faded and deaf to the hand.
        let busy = self.editor.reading.is_some();
        let veil = busy.then(|| div().absolute().inset_0().block_mouse_except_scroll());
        let (live, taken) = (vec![!busy; p.automations.len()], p.automations.iter().position(|a| a.shown(s)));
        let pick = move |this: &mut Studio, i: usize, window: &mut gpui::Window, cx: &mut Context<Studio>| {
            let a: &'static dyn Automation = &*p.automations[i];
            if this.editor.reading.is_none() && !this.balance_several(a.id(), window, cx) {
                this.automate(a, cx);
            }
        };
        let row = self.keyed(ds::segmented().children(keys), format!("auto-{}-tabs", p.id), live, taken, pick, cx);
        let row = row.when(busy, |r| r.opacity(theme::DISABLED)).children(veil);
        let label = div().flex_1().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(super::text(p.label));
        let balance = p.id == "colour.auto-balance";
        let default = balance.then(|| {
            let key = ds::mini("default-balance", None, Some(tr("Change default balance").into()), true)
                .told(tr("Choose in Settings the balance a photo opens on before any choice of its own"));
            key.on_click(cx.listener(|this, _e, _w, cx| {
                this.settings_sheet.page = crate::app::settings::AUTOMATIC_MODES;
                this.toggle_settings(cx);
            }))
        });
        let head = div().flex().items_center().child(label).children(default);
        // A scan read whole takes its holder and border into the balance.
        let g = s.geometry;
        let crop_first = balance && !s.mode.is_digital() && g.crop == oni_settings::cg::Rect::UNIT && g.measure_window.is_none();
        let caution = crop_first.then(|| ds::note(tr("Crop before using the automatic balance"), true));
        let reach = balance.then(|| self.balance_reach()).flatten().map(|words| ds::note(words, false).relative().child(ds::geom::probe("balance-reach")));
        div().flex().flex_col().gap(px(theme::SPACE_XS)).children(caution).child(head).child(row).children(reach).into_any_element()
    }
}
