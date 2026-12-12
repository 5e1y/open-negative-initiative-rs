//! The person's own export presets: each a name and every setting it writes, after the
//! built-in ones; the picker's last lines save the settings under a name a sheet asks, or rename or remove the one lit.

use crate::ds::text_field::{Commit, Field, Revert};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use crate::ds;
use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::export_card::kept::{self, KEPT, Kept};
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

    /// The preset `s` equals: a saved one first, its name the hand's own, else a built-in one.
    pub fn lit_preset(kept: &[Kept], s: &Settings) -> Option<usize> {
        let built_in = || Preset::matching(s).and_then(|p| Preset::ALL.iter().position(|q| *q == p));
        kept.iter().position(|k| k.settings == *s).map(|i| Preset::ALL.len() + i).or_else(built_in)
    }

    /// The name field, made once a window holds the sheet.
    pub fn lay_preset_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export.sheet.name.is_none() {
            let field = cx.new(|cx| Field::new("", SharedString::from(tr("e.g. Client TIFF").to_string()), window, cx));
            self.export.sheet.name = Some(field);
        }
    }

    /// The name typed, none while it is blank.
    fn preset_name(&self, cx: &Context<Self>) -> Option<String> {
        let name = self.export.sheet.name.as_ref()?.read(cx).text().trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    /// The picker's actions after its presets: Save as Preset… while none is lit, else the saved one's rename and removal.
    pub fn preset_actions(&self) -> Vec<(String, Option<usize>, bool)> {
        let (s, kept) = (self.export_kept(), self.kept_presets());
        match kept.iter().position(|k| k.settings == s) {
            Some(i) => vec![
                (oni_i18n::tr!("Rename “{name}”…", name = kept[i].name), Some(i), false),
                (oni_i18n::tr!("Remove “{name}”", name = kept[i].name), Some(i), true),
            ],
            None if Self::lit_preset(&kept, &s).is_none() => vec![(tr("Save as Preset…").to_string(), None, false)],
            None => Vec::new(),
        }
    }

    /// The name sheet opened: blank to save the settings, the preset's name to rename it.
    pub fn name_preset(&mut self, rename: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.lay_preset_name(window, cx);
        let name = rename.and_then(|i| self.kept_presets().get(i).map(|k| k.name.clone())).unwrap_or_default();
        self.export.sheet.naming = Some(rename);
        if let Some(field) = self.export.sheet.name.clone() {
            field.update(cx, |f, cx| f.hold(&name, window, cx));
            field.update(cx, |f, cx| f.typed(&name, cx));
            window.focus(&gpui::Focusable::focus_handle(field.read(cx), cx), cx);
        }
        cx.notify();
    }

    /// The sheet's commit: the settings kept under the name typed, or the saved preset renamed; a blank name keeps it open.
    pub fn preset_named(&mut self, cx: &mut Context<Self>) {
        let (Some(naming), Some(name)) = (self.export.sheet.naming, self.preset_name(cx)) else { return };
        let (s, mut kept) = (self.export_kept(), self.kept_presets());
        match naming {
            Some(i) if i < kept.len() => kept[i].name = name,
            None if Self::lit_preset(&kept, &s).is_none() => kept.push(Kept { name, settings: s }),
            _ => return,
        }
        self.keep_presets(&kept);
        self.close_naming(cx);
    }

    pub fn close_naming(&mut self, cx: &mut Context<Self>) {
        self.export.sheet.naming = None;
        cx.notify();
    }

    /// The hand's commit or leave; once the sheet is gone its field's keys go back to the window, as no frame lays it.
    fn naming_left(&mut self, commit: bool, window: &mut Window, cx: &mut Context<Self>) {
        if commit { self.preset_named(cx) } else { self.close_naming(cx) }
        if self.export.sheet.naming.is_none() {
            window.focus(&self.focus, cx);
        }
    }

    /// The saved preset `i` taken out of the picker; the settings it wrote stay as they are.
    pub fn remove_export_preset(&mut self, i: usize, cx: &mut Context<Self>) {
        let mut kept = self.kept_presets();
        if i < kept.len() {
            kept.remove(i);
            self.keep_presets(&kept);
        }
        cx.notify();
    }

    /// The name sheet over the window: its title, what it keeps, the name, then Cancel and its commit.
    pub fn naming_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let rename = self.export.sheet.naming?;
        let field = self.export.sheet.name.clone()?;
        let (s, kept) = (self.export_kept(), self.kept_presets());
        let (title, commit, note) = match rename.and_then(|i| kept.get(i)) {
            Some(k) => (tr("Rename Preset"), tr("Rename"), kept::summary(&k.settings)),
            None => (tr("Save as Preset"), tr("Save"), oni_i18n::tr!("Keeps every export setting as it stands: {summary}.", summary = kept::summary(&s))),
        };
        let typed = self.preset_name(cx).is_some();
        let cancel = ds::cap("naming-cancel", None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, w, cx| this.naming_left(false, w, cx)));
        let commit = ds::cap("naming-commit", None, commit, theme::ACCENT, typed).on_click(cx.listener(|this, _e, w, cx| this.naming_left(true, w, cx)));
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(title);
        let name = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ds::caption(tr("Preset name"))).child(field);
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).child(cancel).child(commit);
        let card = ds::sheet().id("naming-card").on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        // Return alone saves and Escape alone leaves: a field left by Tab or a press on Cancel commits nothing.
        let card = card.capture_action(cx.listener(|this, _: &Commit, w, cx| {
            cx.stop_propagation();
            this.naming_left(true, w, cx);
        }));
        let card = card.capture_action(cx.listener(|this, _: &Revert, w, cx| {
            cx.stop_propagation();
            this.naming_left(false, w, cx);
        }));
        let card = card.child(head).child(ds::caption(note)).child(name).child(foot);
        let veil = crate::ds::veil("naming-veil", card);
        Some(veil.on_mouse_down(MouseButton::Left, cx.listener(|this, _e, w, cx| this.naming_left(false, w, cx))).into_any_element())
    }
}
