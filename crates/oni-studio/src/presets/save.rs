//! Save a Preset: a sheet naming the open photo's look, its colour, the balance it carries and its rows, the next free
//! name proposed and selected. Save writes the new preset's one file in the presets folder; Cancel and Escape write nothing.

use crate::ds::text_field::{Commit, Field, Revert};
use crate::ds::theme::{self, c, px};
use crate::ds;
use crate::studio::Studio;
use gpui::{AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div};
use oni_core::preset_parameters as carries;
use oni_core::presets::{self, Preset, Tint};
use oni_i18n::tr;

/// What the sheet says when no box is ticked.
const CARRIES_NOTHING: &str = oni_i18n::marked("Carries nothing \u{2014} applying it would change no setting.");

/// The sheet's draft, the open photo's look under the next free name, and its name's field once a frame lays it.
pub struct Saving {
    pub draft: Preset,
    pub name: Option<Entity<Field>>,
}

impl Saving {
    /// The name the sheet holds, trimmed: the field's once laid, the one proposed before.
    pub fn named(&self, cx: &App) -> String {
        self.name.as_ref().map_or(self.draft.name.as_str(), |f| f.read(cx).text()).trim().to_string()
    }
}

impl Studio {
    /// Save as Preset: the sheet on a draft of the open photo's look, the hover and the deck put away; nothing while
    /// no photo is open or another sheet stands.
    pub fn save_preset(&mut self, cx: &mut Context<Self>) {
        if !self.editing || self.sheet_up() || self.shelf.saving.is_some() {
            return;
        }
        self.shelf.deck = false;
        self.hover_preset(None, cx);
        let names: Vec<&str> = self.shelf.held.iter().map(|p| p.name.as_str()).collect();
        let settings = self.settings().clone();
        let draft = Preset::new(&presets::default_name(&names), carries::proposed(&settings), Tint::default(), settings);
        self.shelf.saving = Some(Saving { draft, name: None });
        cx.notify();
    }

    /// Save: the draft under the name typed, on the open photo's settings, written as one new file, the shelf read back;
    /// a blank name writes nothing and leaves the sheet up.
    pub fn confirm_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.shelf.saving.as_ref() else { return };
        let name = s.named(cx);
        if name.is_empty() {
            return;
        }
        let preset = Preset::new(&name, s.draft.parameters.clone(), s.draft.tint, self.settings().clone());
        self.cancel_save(window, cx);
        if let Err(e) = presets::save(&preset, &presets::directory(&self.support)) {
            self.say_in_status(e.to_string(), cx);
        }
        self.reload_presets();
    }

    /// The sheet put away, nothing written; the keys back to the window.
    pub fn cancel_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shelf.saving = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The name's field, laid once a frame holds the window: the name proposed, selected whole under the keys.
    fn lay_save_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(proposed) = self.shelf.saving.as_ref().filter(|s| s.name.is_none()).map(|s| s.draft.name.clone()) else { return };
        let field = cx.new(|cx| {
            let mut f = Field::new(&proposed, SharedString::from(tr("Preset name").to_string()), window, cx);
            f.selected = 0..proposed.len();
            f
        });
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        if let Some(s) = self.shelf.saving.as_mut() {
            s.name = Some(field);
        }
    }

    /// The sheet: its title, the form on the draft, then Cancel and Save, Save out of reach while the name is blank;
    /// Return in the name saves and Escape cancels.
    pub fn save_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.lay_save_field(window, cx);
        let s = self.shelf.saving.as_ref()?;
        let name = s.name.clone()?;
        let blank = s.named(cx).is_empty();
        // The form scrolls once the window leaves the sheet short of room.
        let form = ds::scrolled("preset-save-fields", self.preset_form(&s.draft, name, None, cx)).min_h_0();
        let empty = s.draft.parameters.is_empty().then(|| ds::note(tr(CARRIES_NOTHING), false));
        let cancel = ds::cap("preset-save-cancel", None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, w, cx| this.cancel_save(w, cx)));
        let commit = ds::cap("preset-save-commit", None, tr("Save"), theme::ACCENT, !blank);
        let commit = commit.on_click(cx.listener(|this, _e, w, cx| this.confirm_save(w, cx)));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).child(cancel).child(commit);
        let rule = div().h(px(theme::RULE)).bg(c(theme::SEPARATOR));
        let card = ds::sheet().id("preset-save-card").gap(px(theme::SPACE_MD)).on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let card = card.capture_action(cx.listener(|this, _: &Commit, w, cx| {
            cx.stop_propagation();
            this.confirm_save(w, cx);
        }));
        let card = card.capture_action(cx.listener(|this, _: &Revert, w, cx| {
            cx.stop_propagation();
            this.cancel_save(w, cx);
        }));
        let card = card.child(ds::title(tr("Save a Preset"))).child(form).children(empty).child(rule).child(foot);
        Some(ds::veil("preset-save-veil", card).into_any_element())
    }
}
