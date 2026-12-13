//! An automation's keys in the panel: a block head's mini key, or a row of tabs under its parameter's label, lit while
//! the photo stands on what each laid, and out of reach, their words kept, while a reading is under way.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told};
use crate::editor::reader::{self, Reader};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, Stateful, div, prelude::*};
use oni_core::{Command, Each};
use oni_i18n::tr;
use oni_params::{Automation, Finding, Param, shown};
use oni_settings::PipelineSettings;
use std::collections::HashMap;

impl Studio {
    /// An automation's key at its block's head, lit where every photo shown stands on what it laid; none where it
    /// serves none and none stands on it.
    pub(super) fn head_key(&self, a: &'static dyn Automation, cx: &Context<Self>) -> Option<AnyElement> {
        let photos = self.store.lives();
        if !shown::offered(a, &photos) {
            return None;
        }
        let on = shown::lit(a, &photos);
        let key = ds::mini(format!("auto-{}", a.id()), None, Some(tr(a.label()).into()), self.editor.reading.is_none());
        Some(self.pressed_by(key.when(on, |d| d.bg(c(theme::ON_FACE))), a, cx).into_any_element())
    }

    /// `key` told by its automation's tip and laying it once pressed, the selection's photos asked first.
    fn pressed_by(&self, key: Stateful<Div>, a: &'static dyn Automation, cx: &Context<Self>) -> Stateful<Div> {
        let key = key.when(!a.tip().is_empty(), |k| k.told(tr(a.tip())));
        key.on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            if this.editor.reading.is_none() && !this.balance_several(a.id(), cx) {
                this.automate(a, cx);
            }
        }))
    }

    /// A row of keys, one per automation the parameter carries, as tabs under its label, what a press reaches under them.
    pub(super) fn keys(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let photos = self.store.lives();
        let keys = p.automations.iter().map(|a| self.pressed_by(ds::segment(format!("auto-{}", a.id()), tr(a.label()), shown::lit(&**a, &photos)), &**a, cx));
        // While a reading is under way the keys keep their words, faded and deaf to the hand.
        let busy = self.editor.reading.is_some();
        let veil = busy.then(|| div().absolute().inset_0().block_mouse_except_scroll());
        let (live, taken) = (vec![!busy; p.automations.len()], p.automations.iter().position(|a| shown::lit(&**a, &photos)));
        let pick = move |this: &mut Studio, i: usize, _w: &mut gpui::Window, cx: &mut Context<Studio>| {
            let a: &'static dyn Automation = &*p.automations[i];
            if this.editor.reading.is_none() && !this.balance_several(a.id(), cx) {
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
        let whole = |s: &&PipelineSettings| !s.mode.is_digital() && s.geometry.crop == oni_settings::cg::Rect::UNIT && s.geometry.measure_window.is_none();
        let crop_first = balance && photos.iter().any(whole);
        let caution = crop_first.then(|| ds::note(tr("Crop before using the automatic balance"), true));
        let reach = balance.then(|| self.balance_reach()).flatten().map(|words| ds::note(words, false).relative().child(ds::geom::probe("balance-reach")));
        div().flex().flex_col().gap(px(theme::SPACE_XS)).children(caution).child(head).child(row).children(reach).into_any_element()
    }
}

impl Studio {
    /// An automation pressed: each photo open read off the interface thread, what it found on each laid on that photo
    /// alone, unless another photo opened since.
    pub fn automate(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        let frames: Vec<(String, PipelineSettings)> = self.store.frames_live().into_iter().filter(|(_, s)| a.serves(s)).collect();
        if self.editor.reading.is_some() || frames.is_empty() {
            return;
        }
        if a.id().starts_with("balance.") {
            self.journal_note(oni_library::journal::Kind::Balanced, None, 0, 0);
        }
        // The readings kept for every photo as it reads now lay within the press.
        if let Some(found) = frames.iter().map(|(p, s)| a.read(&reader::Held, p, s).map(|f| (p.clone(), f))).collect::<Option<HashMap<_, _>>>() {
            return self.lay_found(a, found, cx);
        }
        self.editor.reading = Some(a.id());
        cx.notify();
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("automation".into())
            .spawn(move || {
                let found: HashMap<String, Finding> = frames.iter().filter_map(|(p, s)| a.read(&Reader, p, s).map(|f| (p.clone(), f))).collect();
                let _ = tx.send(found);
            })
            .expect("automation thread");
        let path = self.path().to_string();
        cx.spawn(async move |this, cx| {
            let found = rx.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.editor.reading = None;
                match found.is_empty() {
                    _ if this.path() != path => cx.notify(),
                    true => {
                        this.say_in_status(tr("Auto found nothing to read on this photo."), cx);
                        cx.notify()
                    }
                    false => this.lay_found(a, found, cx),
                }
            });
        })
        .detach();
    }

    /// What `a` read on each photo laid on that photo, one step; a photo it read nothing on keeps its own.
    fn lay_found(&mut self, a: &'static dyn Automation, found: HashMap<String, Finding>, cx: &mut Context<Self>) {
        let each = Each::new(move |path, s| found.get(path).map_or_else(|| s.clone(), |f| a.lay(f, s)));
        self.command(Command::Each(each), cx);
    }
}
