//! What a card's menu does on the preset it names, the editor's keys doing the same on the one picked: each write is
//! the preset's one file in the presets folder, a copy a new file, a deletion its file to the Trash, then the shelf read back.

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::Context;
use oni_core::presets::{self, Preset};
use oni_i18n::tr;
use oni_settings::Id;
use std::path::{Path, PathBuf};

impl Studio {
    fn held_preset(&self, id: Id) -> Option<Preset> {
        self.shelf.held.iter().find(|p| p.id == id).cloned()
    }

    /// Edit Presets… open on the preset named, the first where none is.
    pub fn open_presets_editor_on(&mut self, id: Option<Id>, cx: &mut Context<Self>) {
        self.open_presets_editor(cx);
        let at = id.and_then(|id| self.shelf.held.iter().position(|p| p.id == id));
        if let (Some(e), Some(at)) = (self.shelf.editor.as_mut(), at) {
            e.selected = Some(at);
        }
    }

    /// A copy under a fresh identifier, written as a file of its own; its identifier, for the editor to pick it.
    pub fn duplicate_preset_of(&mut self, id: Id, cx: &mut Context<Self>) -> Option<Id> {
        let copy = self.held_preset(id).as_ref().map(Preset::duplicated)?;
        if let Err(e) = presets::save(&copy, &presets::directory(&self.support)) {
            self.say_in_status(e.to_string(), cx);
            cx.notify();
            return None;
        }
        self.reload_presets();
        cx.notify();
        Some(copy.id)
    }

    /// Share…: the preset's own file, wherever the save panel says.
    pub fn share_preset_of(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(p) = self.held_preset(id) else { return };
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let asked = cx.prompt_for_new_path(&home, Some(&presets::file_name(&p)));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let written = presets::shareable(&p).and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string()));
            if let Err(e) = written {
                let _ = this.update(cx, |s, cx| {
                    s.say_in_status(e, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Copy Preset Code: the general clipboard on purpose, the code being for another person.
    pub fn copy_preset_code_of(&mut self, id: Id, cx: &mut Context<Self>) {
        match self.held_preset(id).as_ref().map(presets::share_code) {
            Some(Ok(code)) => oni_engine::system::set_text(&code),
            Some(Err(e)) => {
                self.say_in_status(e, cx);
                cx.notify();
            }
            None => {}
        }
    }

    /// Update with Current Settings, asked first: the stored settings replaced by the open photo's, the rest kept.
    pub fn ask_update_preset(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(p) = self.held_preset(id).filter(|_| self.editing) else { return };
        let title = oni_i18n::tr!("Replace \u{201c}{name}\u{201d} with This Photo\u{2019}s Settings?", name = p.name);
        let message = tr("The settings it stored are replaced. Its name, colour, description and the rows it carries stay as they are.");
        let asked = Ask::confirm(title, message, tr("Replace"), Role::Destructive);
        self.ask(
            asked,
            move |this, at, cx| {
                if at.is_some() {
                    this.update_preset(id, cx);
                }
            },
            cx,
        );
    }

    fn update_preset(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.editing {
            let settings = self.settings().clone();
            self.edit_preset(id, |p| p.settings = settings, cx);
        }
    }

    /// Delete from a card's menu, asked first.
    pub fn ask_delete_preset_of(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(p) = self.held_preset(id) else { return };
        let title = oni_i18n::tr!("Delete the Preset \u{201c}{name}\u{201d}?", name = p.name);
        let message = tr("Its file goes to the Trash, where it can be put back. Photos it was applied to keep their settings.");
        let asked = Ask::confirm(title, message, tr("Delete"), Role::Destructive);
        self.ask(
            asked,
            move |this, at, cx| {
                if at.is_some() {
                    this.delete_preset_of(id, cx);
                }
            },
            cx,
        );
    }

    /// Every file of the preset to the Trash, the shelf read back.
    pub fn delete_preset_of(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(p) = self.held_preset(id) else { return };
        presets::delete(&p, &presets::directory(&self.support), &mut |f: &Path| oni_engine::system::trash(f));
        self.reload_presets();
        cx.notify();
    }
}
