//! The ONI Trash: ⌘⌫ marks the selection, or the open photo, in its sidecar and
//! hides it, its file never touched; the trash's view lists the library's photos marked, ⇧⌘⌫ putting them back.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_i18n::{tr, trn};
use oni_settings::Date;
use std::collections::BTreeSet;

impl Studio {
    /// ⌘⌫: the targets marked off this thread as one step; in the editor the next photo shown opens.
    pub fn move_to_trash(&mut self, cx: &mut Context<Self>) {
        if !self.gallery.trash_open {
            self.mark(self.targets(), Some(Date::now()), cx);
        }
    }

    /// ⇧⌘⌫: the photos the trash's view selects back in their folder, one step.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        if self.gallery.trash_open {
            let picked = self.targets().into_iter().filter(|p| self.gallery.trashed.contains(p)).collect();
            self.mark(picked, None, cx);
        }
    }

    /// Every photo the ONI Trash holds, this folder's and the others' the library index knows.
    pub fn trash_held(&self) -> BTreeSet<String> {
        self.gallery.trashed.iter().cloned().chain(self.trashed_elsewhere()).collect()
    }

    /// Restore All…: every photo the ONI Trash holds back in its folder, once a key confirms.
    pub fn ask_restore_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.trash_held().len() as u64;
        if n == 0 {
            return;
        }
        let (title, key) = (trn("Restore This Photo?", "Restore {n} Photos?", n), trn("Restore Photo", "Restore {n} Photos", n));
        let said = tr("Every photo in the ONI Trash goes back to its folder, roll and project.");
        let answer = window.prompt(PromptLevel::Info, &title, Some(said), &[key.as_str(), tr("Cancel")], cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.restore_all(cx));
            }
        })
        .detach();
    }

    /// Every photo the ONI Trash holds back in its folder, one step.
    pub fn restore_all(&mut self, cx: &mut Context<Self>) {
        self.mark(self.trash_held().into_iter().collect(), None, cx);
    }

    /// The trash's view, the photos other folders hold in it laid after the folder's, or the folder's photos again.
    pub fn toggle_trash(&mut self, cx: &mut Context<Self>) {
        self.back(cx);
        self.gallery.trash_open = !self.gallery.trash_open;
        self.relist();
        self.marks_read();
        let undrawn: Vec<String> = self.paths.iter().filter(|p| !self.gallery.tiles.contains_key(*p)).cloned().collect();
        undrawn.iter().for_each(|p| self.gallery.drawer.ask(p));
        if self.gallery.trash_open && self.shown().is_empty() {
            self.notice = Some(tr("ONI Trash Is Empty").to_string());
        }
        cx.notify();
    }

    /// The marks written or cleared off this thread, the open photo left first when it goes, then landed as one step.
    fn mark(&mut self, targets: Vec<String>, date: Option<Date>, cx: &mut Context<Self>) {
        if targets.is_empty() || self.disk_busy.is_some() || self.prepare.progress.is_some() || self.export.running.is_some() {
            return;
        }
        let editing = self.editing;
        self.back(cx);
        self.store.mark_begun(&targets, date);
        // A rename or a move asked meanwhile waits: these writes land under the folder they would move.
        self.disk_busy = Some(if date.is_some() { tr("Move to ONI Trash") } else { tr("Restore") }.to_string());
        let (run, mosaic) = (targets.clone(), self.store.mosaic_rule());
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new()
            .name(oni_i18n::marked("ONI Trash").into())
            .spawn(move || drop(tx.send(oni_core::store::mark_run(&run, date, &|p: &std::path::Path| mosaic(p)))));
        cx.spawn(async move |this, cx| {
            let Ok(outcome) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.disk_busy = None;
                let frames = this.store.mark_landed(&targets, &outcome, date);
                this.notice = this.store.failure.take().or_else(|| {
                    (date.is_some() && frames > 0).then(|| trn("One photo moved to the ONI Trash.", "{n} photos moved to the ONI Trash.", frames as u64))
                });
                this.marks_read();
                // The index learns the marks, so the trash of another folder lists them.
                this.index_shown(cx);
                if editing && !this.gallery.trash_open && this.shown().contains(&this.index) {
                    this.edit(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The photos the library index holds in the ONI Trash, in folders the gallery does not show.
    pub fn trashed_elsewhere(&self) -> Vec<String> {
        let here: std::collections::HashSet<&str> = self.paths.iter().map(String::as_str).collect();
        self.projects.trashed.iter().filter(|p| !here.contains(p.as_str())).cloned().collect()
    }

    /// The medals and the trash's marks read again, the photo shown and the selection kept among those shown.
    pub fn marks_read(&mut self) {
        (self.gallery.medals, self.gallery.trashed, self.gallery.gear) = crate::gallery::medals::read(&self.paths);
        self.info_stale();
        self.keep_on_shown();
    }

    /// The photo shown moved to the next one shown, else the one before, when it is no longer shown.
    pub fn keep_on_shown(&mut self) {
        let shown = self.shown();
        if !shown.contains(&self.index) {
            let after = shown.iter().find(|&&i| i > self.index).or(shown.last());
            self.index = after.copied().unwrap_or(0);
        }
        self.selected.retain(|i| shown.contains(i));
        if self.selected.is_empty() && shown.contains(&self.index) {
            self.selected = BTreeSet::from([self.index]);
        }
    }
}
