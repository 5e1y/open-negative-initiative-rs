//! Copy and Paste of settings, the store's own: the rows the person last chose carried, one roll's look laid on
//! another asked first in the app's words.

use crate::studio::Studio;
use crate::app::asking::Ask;
use crate::ds::ask::Role;
use gpui::{Context, Window};
use oni_core::store::{PasteCheck, RollPaste};
use oni_i18n::{tr, trn};

impl Studio {
    /// ⌘V: the copy laid on every photo the gestures reach, one step; another roll's look asked first.
    pub fn paste_settings(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.board_in();
        let targets = self.reach();
        match self.store.paste_check(&targets) {
            PasteCheck::Nothing => {}
            PasteCheck::Ready => self.lay_paste(&targets, cx),
            PasteCheck::AnotherRoll => self.another_roll(tr("Paste Settings"), move |this, cx| this.lay_paste(&targets, cx), cx),
        }
    }

    /// ⌥⌘V: the copy on every photo open and on every photo of each one's roll as one step, the others rewritten off
    /// this thread; another roll's look asked first.
    pub fn paste_to_roll(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.board_in();
        if !self.editing || !self.store.has_copied_settings() {
            return;
        }
        // The photos open on a roll ask first when the copy is another roll's; those on none take it as it is.
        let on_rolls: Vec<String> = self.store.frames_live().into_iter().filter(|(_, s)| s.roll_reference.is_some()).map(|(p, _)| p).collect();
        match if on_rolls.is_empty() { PasteCheck::Ready } else { self.store.paste_check(&on_rolls) } {
            PasteCheck::Nothing => {}
            PasteCheck::Ready => self.lay_paste_to_roll(cx),
            PasteCheck::AnotherRoll => self.another_roll(tr("Paste to Roll"), |this, cx| this.lay_paste_to_roll(cx), cx),
        }
    }

    fn lay_paste_to_roll(&mut self, cx: &mut Context<Self>) {
        if self.moving_said(tr("Paste to Roll")) {
            return cx.notify();
        }
        let mark = self.store.history().undo_mark();
        let begun = self.store.paste_to_roll_begun();
        let laid = self.store.failure.is_none() && self.store.history().undo_mark() != mark;
        let alone = if laid { self.store.history().undo_paths().len() } else { 0 };
        let deferred = match begun {
            RollPaste::Off(deferred) => deferred,
            RollPaste::Laid => return self.pasted_on_roll(alone, cx),
            RollPaste::Refused => {
                self.notice.tell(tr("Paste to Roll"), tr(self.store.no_hand_why()));
                return cx.notify();
            }
        };
        // The rolls' other frames lie in the open photos' folders, each read where the rewrite runs.
        let folders: std::collections::HashSet<String> = self.store.paths().iter().map(|p| oni_library::paths::parent(p)).collect();
        let photos = self.paths.iter().filter(|p| folders.contains(&oni_library::paths::parent(p))).cloned().collect();
        let landed = |this: &mut Studio, done, cx: &mut Context<Studio>| {
            let (count, _) = this.store.land_rewrite(done);
            this.pasted_on_roll(count, cx);
        };
        self.on_disk((tr("Paste to Roll").to_string(), photos), move || deferred.run(), landed, cx);
    }

    /// A paste on the roll landed, the photos it rewrote counted unless it failed, its failure said instead.
    fn pasted_on_roll(&mut self, rewritten: usize, cx: &mut Context<Self>) {
        let failed = self.store.failure.is_some();
        self.pasted(cx);
        if rewritten > 0 && !failed {
            self.told_step(tr("Paste to Roll"), trn("Settings pasted on one photo.", "Settings pasted on {n} photos of the roll.", rewritten as u64).to_string());
        }
    }

    /// A paste landed: the open photo rendered and written at rest, each photo its step reached drawn again.
    pub(crate) fn pasted(&mut self, cx: &mut Context<Self>) {
        self.landed(cx);
        self.offer();
        self.write_at_rest(cx);
    }

    /// A step on photos besides the open one landed: its refusal said, each photo it reached drawn again.
    pub(crate) fn landed(&mut self, cx: &mut Context<Self>) {
        self.failure_told(tr("Something Went Wrong"));
        self.store.history().undo_paths().iter().for_each(|p| self.gallery.drawer.ask(p));
        cx.notify();
    }

    /// The photos a gesture reaches, every one alike: a menu's own, else the editor's, the photos open in the folder's
    /// order, else the gallery's selection.
    pub fn reach(&self) -> Vec<String> {
        if let Some(scope) = &self.scope {
            return scope.clone();
        }
        if !self.editing {
            return self.selected.iter().map(|&i| self.paths[i].clone()).collect();
        }
        self.store.paths()
    }

    /// The copy laid on `targets`, the open photo among them rendered and written again, each other's tile drawn again; a
    /// photo whose original is away left out, said under the gesture's name.
    pub fn lay_paste(&mut self, targets: &[String], cx: &mut Context<Self>) {
        if self.moving_said(tr("Paste Settings")) {
            return cx.notify();
        }
        let changed = self.store.paste_settings(targets);
        self.failure_told(tr("Paste Settings"));
        self.journal_note(oni_library::journal::Kind::Pasted, None, 0, changed as u32);
        let open = self.editing.then(|| self.path().to_string());
        if open.as_ref().is_some_and(|o| targets.contains(o)) {
            self.offer();
            self.write_at_rest(cx);
        }
        targets.iter().filter(|t| open.as_ref() != Some(*t)).for_each(|t| self.gallery.drawer.ask_first(t));
        cx.notify();
    }
}

impl Studio {
    /// One roll's look about to be laid on another, asked first in the app's words; `then` once the key is pressed.
    fn another_roll(&mut self, key: &str, then: impl FnOnce(&mut Studio, &mut Context<Studio>) + 'static, cx: &mut Context<Self>) {
        let (title, message) = oni_engine::sheets::ANOTHER_ROLL;
        let asked = Ask::confirm(tr(title), tr(message), key, Role::Confirm);
        self.ask(asked, move |this, at, cx| if at == Some(0) { then(this, cx) }, cx);
    }
}
