//! The person's own export presets, as the app's picker keeps them: each a name and every setting it writes, after the
//! built-in ones; the settings as they stand saved under a name typed, and the saved one lit renamed or removed.

use crate::field::Field;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use oni_app::app::export_card::kept::{self, KEPT, Kept};
use oni_engine::preferences::Preferences;
use oni_export::presets::Preset;
use oni_export::settings::Settings;
use oni_i18n::tr;

impl Studio {
    /// The presets the person saved, in the order saved.
    pub fn kept_presets(&self) -> Vec<Kept> {
        kept::from_value(Preferences::load(&self.support).value(KEPT))
    }

    fn keep_presets(&self, kept: &[Kept]) {
        let _ = Preferences::load(&self.support).set(KEPT, kept::to_value(kept));
    }

    /// The preset `s` equals, as the app lights it: a saved one first, its name the hand's own, else a built-in one.
    pub fn lit_preset(kept: &[Kept], s: &Settings) -> Option<usize> {
        let built_in = || Preset::matching(s).and_then(|p| Preset::ALL.iter().position(|q| *q == p));
        kept.iter().position(|k| k.settings == *s).map(|i| Preset::ALL.len() + i).or_else(built_in)
    }

    /// The name field, made once a window holds the sheet; it writes nothing of its own.
    pub fn lay_preset_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export_sheet.name.is_none() {
            self.export_sheet.name = Some(cx.new(|cx| Field::new("", SharedString::from(tr("Save as Preset…").to_string()), window, cx)));
        }
    }

    /// The name typed, none while it is blank.
    fn preset_name(&self, cx: &Context<Self>) -> Option<String> {
        let name = self.export_sheet.name.as_ref()?.read(cx).text().trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    /// The presets written back, the name field cleared.
    fn presets_kept(&mut self, kept: &[Kept], cx: &mut Context<Self>) {
        self.keep_presets(kept);
        if let Some(f) = self.export_sheet.name.clone() {
            f.update(cx, |f, cx| f.typed("", cx));
        }
        cx.notify();
    }

    /// The settings as they stand saved under the name typed, unless they equal a preset already.
    pub fn save_export_preset(&mut self, _: usize, cx: &mut Context<Self>) {
        let (s, mut kept) = (self.export_kept(), self.kept_presets());
        let Some(name) = self.preset_name(cx).filter(|_| Self::lit_preset(&kept, &s).is_none()) else { return };
        kept.push(Kept { name, settings: s });
        self.presets_kept(&kept, cx);
    }

    /// The saved preset lit renamed as typed.
    pub fn rename_export_preset(&mut self, _: usize, cx: &mut Context<Self>) {
        let (s, mut kept) = (self.export_kept(), self.kept_presets());
        let (Some(i), Some(name)) = (kept.iter().position(|k| k.settings == s), self.preset_name(cx)) else { return };
        kept[i].name = name;
        self.presets_kept(&kept, cx);
    }

    /// The saved preset lit taken away, the settings left as they stand.
    pub fn remove_export_preset(&mut self, _: usize, cx: &mut Context<Self>) {
        let (s, mut kept) = (self.export_kept(), self.kept_presets());
        let Some(i) = kept.iter().position(|k| k.settings == s) else { return };
        kept.remove(i);
        self.presets_kept(&kept, cx);
    }

    /// Under the presets: the name field, then Save while no preset is lit, or Rename and Remove for the saved one lit.
    pub fn kept_row(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let name: Entity<Field> = self.export_sheet.name.clone()?;
        let (s, kept) = (self.export_kept(), self.kept_presets());
        let saved = kept.iter().position(|k| k.settings == s);
        let typed = self.preset_name(cx).is_some();
        let key = |id: &'static str, label: String, on: bool, act: fn(&mut Studio, usize, &mut Context<Studio>)| {
            let d = div().id(id).h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
            let d = d.font_weight(FontWeight::SEMIBOLD).text_color(c(if on { theme::TEXT } else { theme::TEXT_TERTIARY })).child(label);
            d.when(on, |d| d.cursor_pointer().on_click(cx.listener(move |this, _e, _w, cx| act(this, 0, cx))))
        };
        let keys = match saved.map(|i| kept[i].name.clone()) {
            Some(lit) => vec![
                key("rename-preset", tr("Rename").to_string(), typed, Studio::rename_export_preset),
                key("remove-preset", oni_i18n::tr!("Remove “{name}”", name = lit), true, Studio::remove_export_preset),
            ],
            None => vec![key("save-preset", tr("Save").to_string(), typed && Self::lit_preset(&kept, &s).is_none(), Studio::save_export_preset)],
        };
        Some(div().flex().gap(px(theme::SPACE_SM)).child(div().flex_1().child(name)).children(keys).into_any_element())
    }
}
