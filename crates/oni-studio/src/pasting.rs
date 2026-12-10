//! Copy and Paste of settings, the store's own: the rows the person last chose carried, one roll's look laid on
//! another asked first in the app's words.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_engine::preferences::{COPY_CARRIES, Preferences};
use oni_core::store::{PasteCheck, RollPaste};
use oni_i18n::{tr, trn};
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
            PasteCheck::AnotherRoll => another_roll(tr("Paste Settings"), window, cx, move |this, cx| this.lay_paste(&targets, cx)),
        }
    }

    /// ⌥⌘V: the copy on the open photo and on every photo of its roll as one step, the others rewritten off this
    /// thread; another roll's look asked first.
    pub fn paste_to_roll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing || !self.store.has_copied_settings() {
            return;
        }
        let on_roll = self.settings().roll_reference.is_some();
        match if on_roll { self.store.paste_check(&[self.path().to_string()]) } else { PasteCheck::Ready } {
            PasteCheck::Nothing => {}
            PasteCheck::Ready => self.lay_paste_to_roll(cx),
            PasteCheck::AnotherRoll => another_roll(tr("Paste to Roll"), window, cx, |this, cx| this.lay_paste_to_roll(cx)),
        }
    }

    fn lay_paste_to_roll(&mut self, cx: &mut Context<Self>) {
        let mark = self.store.history().undo_mark();
        let begun = self.store.paste_to_roll_begun();
        let laid = self.store.failure.is_none() && self.store.history().undo_mark() != mark;
        let alone = if laid { self.store.history().undo_paths().len() } else { 0 };
        let deferred = match begun {
            RollPaste::Off(deferred) => deferred,
            RollPaste::Laid => return self.pasted_on_roll(alone, cx),
            RollPaste::Refused => {
                self.notice = Some(tr(self.store.no_hand_why()).to_string());
                return cx.notify();
            }
        };
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("paste to roll".into()).spawn(move || drop(tx.send(deferred.run())));
        cx.spawn(async move |this, cx| {
            let Ok(done) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                let (count, _) = this.store.land_rewrite(done);
                this.pasted_on_roll(count, cx);
            });
        })
        .detach();
    }

    /// A paste on the roll landed, the photos it rewrote counted once any failure is said.
    fn pasted_on_roll(&mut self, rewritten: usize, cx: &mut Context<Self>) {
        self.pasted(cx);
        if rewritten > 0 && self.notice.is_none() {
            self.notice = Some(trn("Settings pasted on one photo.", "Settings pasted on {n} photos of the roll.", rewritten as u64).to_string());
        }
    }

    /// A paste landed: the open photo rendered and written at rest, each photo its step reached drawn again.
    pub(crate) fn pasted(&mut self, cx: &mut Context<Self>) {
        self.notice = self.store.failure.take().map(|f| crate::eyes::said(&f));
        self.store.history().undo_paths().iter().for_each(|p| self.drawer.ask(p));
        self.offer();
        self.write_at_rest(cx);
        cx.notify();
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

/// One roll's look about to be laid on another, asked first in the app's words; `then` once the key is pressed.
fn another_roll(key: &str, window: &mut Window, cx: &mut Context<Studio>, then: impl FnOnce(&mut Studio, &mut Context<Studio>) + 'static) {
    let (title, message) = oni_engine::sheets::ANOTHER_ROLL;
    let answers = [key, tr("Cancel")];
    let answer = window.prompt(PromptLevel::Warning, tr(title), Some(tr(message)), &answers, cx);
    cx.spawn(async move |this, cx| {
        if answer.await == Ok(0) {
            let _ = this.update(cx, then);
        }
    })
    .detach();
}
