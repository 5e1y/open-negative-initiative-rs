//! Copy and Paste of settings, the store's own: the rows the person last chose carried, one roll's look laid on
//! another asked first in the app's words.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_app::preferences::{COPY_CARRIES, Preferences};
use oni_core::store::PasteCheck;
use oni_i18n::tr;
use serde_json::Value;
use std::collections::BTreeSet;

impl Studio {
    /// ⌘C: the open photo's settings, or the one photo the gallery selects, carrying the rows the last copy chose.
    pub fn copy_settings(&mut self) {
        let from = match (self.editing, self.selected.len()) {
            (true, _) => None,
            (false, 1) => Some(self.path().to_string()),
            _ => return,
        };
        let whole = oni_core::preset_parameters::pasted_rows();
        let prefs = Preferences::load(&self.support);
        let kept = prefs.value(COPY_CARRIES).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
        let remembered: BTreeSet<String> = kept.filter(|r| whole.contains(*r)).map(str::to_string).collect();
        self.store.copy_settings(from.as_deref(), if remembered.is_empty() { &whole } else { &remembered });
    }

    /// ⌘V: the copy laid on the open photo or the gallery's selection, one step; another roll's look asked first.
    pub fn paste_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let targets = self.targets();
        match self.store.paste_check(&targets) {
            PasteCheck::Nothing => {}
            PasteCheck::Ready => self.lay_paste(&targets, cx),
            PasteCheck::AnotherRoll => {
                let (title, message) = oni_app::app::ANOTHER_ROLL;
                let answers = [tr("Paste Settings"), tr("Cancel")];
                let answer = window.prompt(PromptLevel::Warning, tr(title), Some(tr(message)), &answers, cx);
                cx.spawn(async move |this, cx| {
                    if answer.await == Ok(0) {
                        let _ = this.update(cx, |this, cx| this.lay_paste(&targets, cx));
                    }
                })
                .detach();
            }
        }
    }

    /// The photos a paste reaches: the open one, or the gallery's selection.
    pub fn targets(&self) -> Vec<String> {
        match self.editing {
            true => vec![self.path().to_string()],
            false => self.selected.iter().map(|&i| self.paths[i].clone()).collect(),
        }
    }

    /// The copy laid on `targets`, the open photo rendered again and each tile in the gallery drawn again.
    pub fn lay_paste(&mut self, targets: &[String], cx: &mut Context<Self>) {
        let changed = self.store.paste_settings(targets);
        self.journal_note(oni_library::journal::Kind::Pasted, None, 0, changed as u32);
        if self.editing {
            self.offer();
            self.write_at_rest(cx);
        } else {
            targets.iter().for_each(|t| self.drawer.ask_first(t));
        }
        cx.notify();
    }
}
