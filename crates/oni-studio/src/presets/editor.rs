//! Edit Presets…, Import Presets…, Paste Preset Code and Show Presets Folder: the editor lists the shelf
//! and writes the preset picked as each change lands; the others take presets in, or show where they lie.

use crate::ds::text_field::{Committed, Field};
use crate::studio::Studio;
use gpui::{AppContext, Context, Entity, PathPromptOptions, SharedString, Window};
use oni_core::preset_parameters::{self as carries, WhiteBalance};
use oni_core::presets::{self, Preset, Tint};
use oni_i18n::{tr, trn};
use oni_settings::Id;
use std::path::PathBuf;

#[derive(Default)]
pub struct Editor {
    pub selected: Option<usize>,
    /// The picked preset's name and description, made by the next frame that holds a window.
    pub fields: Option<(Entity<Field>, Entity<Field>)>,
}

impl Studio {
    fn presets_folder(&self) -> PathBuf {
        presets::directory(&self.support)
    }

    pub fn open_presets_editor(&mut self, cx: &mut Context<Self>) {
        self.shelf.hovered = None;
        self.shelf.held = presets::load_shelf(&self.support);
        let selected = (!self.shelf.held.is_empty()).then_some(0);
        self.shelf.editor = Some(Editor { selected, fields: None });
        self.offer();
        cx.notify();
    }

    /// Done: what the fields hold written, the editor closed.
    pub fn close_presets_editor(&mut self, cx: &mut Context<Self>) {
        self.settle_preset(cx);
        self.shelf.editor = None;
        cx.notify();
    }

    pub fn picked_preset(&self) -> Option<&Preset> {
        self.shelf.held.get(self.shelf.editor.as_ref()?.selected?)
    }

    /// Another preset picked, the one left written at once.
    pub fn pick_shelf_preset(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.shelf.editor.as_ref().is_none_or(|e| e.selected == Some(i)) {
            return;
        }
        self.settle_preset(cx);
        if let Some(e) = self.shelf.editor.as_mut() {
            (e.selected, e.fields) = (Some(i), None);
        }
        cx.notify();
    }

    /// The fields' texts laid on the preset they edit, as a commit would.
    fn settle_preset(&mut self, cx: &mut Context<Self>) {
        let (Some(id), Some((name, note))) = (self.picked_preset().map(|p| p.id), self.shelf.editor.as_ref().and_then(|e| e.fields.clone())) else { return };
        let (name, note) = (name.read(cx).text().trim().to_string(), note.read(cx).text().to_string());
        self.edit_preset(
            id,
            |p| {
                if !name.is_empty() {
                    p.name = name;
                }
                p.note = note;
            },
            cx,
        );
    }

    /// The preset `id` changed by `change` and written in place; the shelf read again, the same preset kept picked.
    pub fn edit_preset(&mut self, id: Id, change: impl FnOnce(&mut Preset), cx: &mut Context<Self>) {
        let Some(before) = self.shelf.held.iter().find(|p| p.id == id).cloned() else { return };
        let mut p = before.clone();
        change(&mut p);
        if p == before {
            return;
        }
        if let Err(e) = presets::save(&p, &self.presets_folder()) {
            self.say_in_status(e.to_string(), cx);
        }
        self.repick(id);
        cx.notify();
    }

    fn repick(&mut self, id: Id) {
        self.shelf.held = presets::load_shelf(&self.support);
        let at = self.shelf.held.iter().position(|p| p.id == id);
        if let Some(e) = self.shelf.editor.as_mut() {
            e.selected = at.or(e.selected.filter(|&i| i < self.shelf.held.len()));
        }
    }

    /// The form's preset changed by `change`: the draft while Save a Preset stands, which writes nothing, else the
    /// picked preset, written.
    fn edit_picked(&mut self, change: impl FnOnce(&mut Preset), cx: &mut Context<Self>) {
        if let Some(s) = self.shelf.saving.as_mut() {
            change(&mut s.draft);
            return cx.notify();
        }
        if let Some(id) = self.picked_preset().map(|p| p.id) {
            self.edit_preset(id, change, cx);
        }
    }

    pub fn pick_tint(&mut self, tint: Tint, cx: &mut Context<Self>) {
        self.edit_picked(|p| p.tint = tint, cx);
    }

    pub fn pick_preset_balance(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(choice) = WhiteBalance::ALL.get(i).copied() else { return };
        self.edit_picked(|p| p.parameters = carries::with_white_balance(choice, &p.parameters), cx);
    }

    pub fn flip_carried(&mut self, entry: &'static carries::Entry, cx: &mut Context<Self>) {
        self.edit_picked(|p| p.parameters = carries::with_entry(entry, !carries::is_on(entry, &p.parameters), &p.parameters), cx);
    }

    /// The fields of the preset picked, made once a frame holds a window; each commit writes the preset it was made for.
    pub fn lay_presets_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.picked_preset().cloned().filter(|_| self.shelf.editor.as_ref().is_some_and(|e| e.fields.is_none())) else { return };
        let id = p.id;
        let name = cx.new(|cx| Field::new(&p.name, SharedString::from(tr("Preset name").to_string()), window, cx));
        let note = cx.new(|cx| Field::new(&p.note, SharedString::from(tr("What this look is for").to_string()), window, cx));
        cx.subscribe(&name, move |this, _f, Committed(t), cx| {
            let t = t.trim().to_string();
            if !t.is_empty() {
                this.edit_preset(id, |p| p.name = t, cx);
            }
        })
        .detach();
        cx.subscribe(&note, move |this, _f, Committed(t), cx| this.edit_preset(id, |p| p.note = t.clone(), cx)).detach();
        if let Some(e) = self.shelf.editor.as_mut() {
            e.fields = Some((name, note));
        }
    }

    /// The name a script types in the form's field, the save sheet's or the editor's, committed as Return commits it.
    pub fn type_preset_name(&mut self, text: &str, cx: &mut Context<Self>) {
        let saving = self.shelf.saving.as_ref().and_then(|s| s.name.clone());
        if let Some(name) = saving.or_else(|| self.shelf.editor.as_ref().and_then(|e| e.fields.clone()).map(|(name, _)| name)) {
            name.update(cx, |f, cx| f.typed(text, cx));
        }
    }

    pub fn duplicate_preset(&mut self, cx: &mut Context<Self>) {
        self.settle_preset(cx);
        let Some(copy) = self.picked_preset().map(|p| p.id).and_then(|id| self.duplicate_preset_of(id, cx)) else { return };
        self.repick(copy);
        if let Some(e) = self.shelf.editor.as_mut() {
            e.fields = None;
        }
        cx.notify();
    }

    pub fn share_preset(&mut self, cx: &mut Context<Self>) {
        self.settle_preset(cx);
        if let Some(id) = self.picked_preset().map(|p| p.id) {
            self.share_preset_of(id, cx);
        }
    }

    pub fn copy_preset_code(&mut self, cx: &mut Context<Self>) {
        self.settle_preset(cx);
        if let Some(id) = self.picked_preset().map(|p| p.id) {
            self.copy_preset_code_of(id, cx);
        }
    }

    /// Delete on the preset picked, asked on ONI's sheet with its key destructive; Cancel leaves it as it was.
    pub fn ask_delete_preset(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.picked_preset() else { return };
        let (id, title) = (p.id, oni_i18n::tr!("Delete the Preset \u{201c}{name}\u{201d}?", name = p.name));
        let message = tr("Its file goes to the Trash, where it can be put back. Photos it was applied to keep their settings.");
        let asked = crate::app::asking::Ask::confirm(title, message, tr("Delete"), crate::ds::ask::Role::Destructive);
        let answer = move |this: &mut Studio, at: Option<usize>, cx: &mut Context<Studio>| {
            if at.is_some() {
                this.delete_preset(id, cx);
            }
        };
        self.ask(asked, answer, cx);
    }

    /// Delete confirmed: every file of the preset to the trash, the one now at its place picked.
    fn delete_preset(&mut self, id: Id, cx: &mut Context<Self>) {
        let Some(at) = self.shelf.held.iter().position(|p| p.id == id) else { return };
        self.delete_preset_of(id, cx);
        let left = self.shelf.held.len();
        if let Some(e) = self.shelf.editor.as_mut() {
            (e.selected, e.fields) = ((left > 0).then(|| at.min(left - 1)), None);
        }
        cx.notify();
    }

    /// Paste Preset Code: a code adopted as an import is, or advice saying why not.
    pub fn paste_preset_code(&mut self, cx: &mut Context<Self>) {
        let text = oni_engine::system::get_text().unwrap_or_default();
        let Some(incoming) = presets::from_share_code(&text) else {
            let message = if text.contains(presets::SHARE_CODE_PREFIX) || text.contains(presets::EARLIER_PREFIX) {
                tr("The code is incomplete or was changed on the way. Ask for it to be copied again.").to_string()
            } else {
                oni_i18n::tr!("Copy a code starting with {prefix}, then paste it here.", prefix = presets::SHARE_CODE_PREFIX)
            };
            return self.advise(tr("No Preset Code on the Clipboard"), &message, cx);
        };
        let name = incoming.name.clone();
        let taken = presets::adopting(vec![incoming], &self.presets_folder());
        self.shelf.held = presets::load_shelf(&self.support);
        if taken.is_empty() {
            self.advise(&oni_i18n::tr!("\u{201c}{name}\u{201d} Is Already in Your Presets", name = name), "", cx);
        }
        cx.notify();
    }

    /// Import Presets…: files from the open panel, never overwriting, and advice counting those left out.
    pub fn import_presets(&mut self, cx: &mut Context<Self>) {
        let prompt = Some(tr("Import Presets").into());
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                let _ = this.update(cx, |s, cx| s.import_preset_files(&paths, cx));
            }
        })
        .detach();
    }

    pub fn import_preset_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let taken = presets::importing(paths, &self.presets_folder());
        self.shelf.held = presets::load_shelf(&self.support);
        let skipped = paths.len() - taken.len();
        if skipped > 0 {
            let title = if taken.is_empty() {
                tr("No Preset Imported").to_string()
            } else {
                oni_i18n::tr!("{taken} of {total} Presets Imported", taken = taken.len(), total = paths.len())
            };
            let message = trn(
                "One file was left out: it is already in your presets, or it is not a preset.",
                "{n} files were left out: they are already in your presets, or they are not presets.",
                skipped as u64,
            );
            self.advise(&title, &message, cx);
        }
        cx.notify();
    }

    pub fn show_presets_folder(&self) {
        let folder = self.presets_folder();
        let _ = std::fs::create_dir_all(&folder);
        oni_engine::system::reveal(&folder);
    }

    /// A title and what it means, on a sheet its OK closes.
    pub(crate) fn advise(&mut self, title: &str, message: &str, cx: &mut Context<Self>) {
        self.ask(crate::app::asking::Ask::advice(title, message), |_, _, _| {}, cx);
    }
}
