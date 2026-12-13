//! The ONI Trash: ⌘⌫ marks the selection, or the open photo, in its sidecar and
//! hides it, its file never touched; the trash's view lists the library's photos marked, ⇧⌘⌫ putting them back.

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::Context;
use oni_i18n::{tr, trn};
use oni_settings::Date;
use std::collections::BTreeSet;

impl Studio {
    /// ⌘⌫: the targets marked off this thread as one step; in the editor the next photo shown opens.
    pub fn move_to_trash(&mut self, cx: &mut Context<Self>) {
        if !self.gallery.trash_open {
            self.mark(self.reach(), Some(Date::now()), None, cx);
        }
    }

    /// ⇧⌘⌫: the photos the trash's view selects back in their folder, one step.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        if self.gallery.trash_open {
            let picked = self.reach().into_iter().filter(|p| self.gallery.trashed.contains(p)).collect();
            self.mark(picked, None, None, cx);
        }
    }

    /// Every photo the ONI Trash holds, this folder's and the others' the library index knows.
    pub fn trash_held(&self) -> BTreeSet<String> {
        self.gallery.trashed.iter().cloned().chain(self.trashed_elsewhere()).collect()
    }

    /// Restore All…: every photo the ONI Trash holds back in its folder, once a key confirms.
    pub fn ask_restore_all(&mut self, cx: &mut Context<Self>) {
        let n = self.trash_held().len() as u64;
        if n == 0 {
            return;
        }
        let (title, key) = (trn("Restore This Photo?", "Restore {n} Photos?", n), trn("Restore Photo", "Restore {n} Photos", n));
        let said = tr("Every photo in the ONI Trash goes back to its folder, roll and project.");
        let asked = Ask::confirm(title, said, &key, Role::Confirm);
        self.ask(asked, |this, at, cx| if at == Some(0) { this.restore_all(cx) }, cx);
    }

    /// Every photo the ONI Trash holds back in its folder, one step.
    pub fn restore_all(&mut self, cx: &mut Context<Self>) {
        self.mark(self.trash_held().into_iter().collect(), None, None, cx);
    }

    /// The photos a trash's folder row holds back in `folder`, one step, said with its Undo as the row goes.
    pub fn restore_paths(&mut self, folder: String, paths: Vec<String>, cx: &mut Context<Self>) {
        self.mark(paths, None, Some(folder), cx);
    }

    /// The trash's view, the photos other folders hold in it laid after the folder's, none picked, or the folder's
    /// photos again; the ONI Trash is the archive's, so the Projects tab gives way to it.
    pub fn toggle_trash(&mut self, cx: &mut Context<Self>) {
        self.back(cx);
        if !self.gallery.trash_open && self.projects.showing.is_some() {
            self.show_projects(false, cx);
        }
        (self.gallery.trash_open, self.gallery.trash_picked) = (!self.gallery.trash_open, None);
        self.relist();
        self.marks_read();
        if self.gallery.trash_open {
            self.select(BTreeSet::new(), None, self.index, crate::gallery::Moves::NONE);
        }
        let undrawn: Vec<String> = self.paths.iter().filter(|p| !self.gallery.tiles.made(p)).cloned().collect();
        undrawn.iter().for_each(|p| self.gallery.drawer.ask(p));
        cx.notify();
    }

    /// The marks written or cleared off this thread, the open photo left first when it goes, then landed as one step:
    /// photos leaving the view, or a folder's coming back, said with the Undo that brings them back.
    fn mark(&mut self, targets: Vec<String>, date: Option<Date>, folder: Option<String>, cx: &mut Context<Self>) {
        let title = if date.is_some() { tr("Move to ONI Trash") } else { tr("Restore") };
        if targets.is_empty() || self.busy_said(title) {
            return cx.notify();
        }
        // The editor is left only when its photo goes; a tree row's photo marked leaves it open.
        let leaving = self.editing && targets.iter().any(|t| t == self.path());
        if leaving {
            self.back(cx);
        }
        self.store.mark_begun(&targets, date);
        // A rename or a move asked meanwhile waits: these writes land under the folder they would move.
        let busy = if date.is_some() { tr("Moving to the ONI Trash") } else { tr("Restoring from the ONI Trash") };
        let (run, mosaic) = (targets.clone(), self.store.mosaic_rule());
        let marked = move || oni_core::store::mark_run(&run, date, &|p: &std::path::Path| mosaic(p));
        self.on_disk((busy.to_string(), targets.clone()), marked, move |this, outcome, cx| {
            let frames = this.store.mark_landed(&targets, &outcome, date);
            match (this.store.failure.take(), folder.filter(|_| frames > 0)) {
                (Some(failure), _) => this.notice.tell(title, failure),
                (None, _) if date.is_some() && frames > 0 => {
                    this.told_step(title, trn("One photo moved to the ONI Trash.", "{n} photos moved to the ONI Trash.", frames as u64).to_string());
                }
                (None, Some(folder)) => {
                    let said = trn("One photo of “{folder}” is back in its folder.", "{n} photos of “{folder}” are back in their folder.", frames as u64);
                    this.told_step(title, said.replace("{folder}", &oni_i18n::named(&oni_library::paths::name(&folder))));
                }
                (None, None) => {}
            }
            this.marks_read();
            // The index learns the marks, so the trash of another folder lists them.
            this.index_shown(cx);
            if leaving && !this.gallery.trash_open && this.shown().contains(&this.index) {
                this.edit(cx);
            }
        }, cx);
    }

    /// The photos the library index holds in the ONI Trash, in folders the gallery does not show.
    pub fn trashed_elsewhere(&self) -> Vec<String> {
        let here: std::collections::HashSet<&str> = self.paths.iter().map(String::as_str).collect();
        // A folder of rolls lists its own as their rolls land, a read under way included.
        let rolls = self.gallery.sides.bands.as_ref().filter(|_| self.projects.showing.is_none()).map(|b| b.folder.as_str());
        let elsewhere = |p: &&String| !here.contains(p.as_str()) && !rolls.is_some_and(|f| oni_library::paths::holds(f, p));
        self.projects.trashed.iter().map(|e| &e.path).filter(elsewhere).cloned().collect()
    }

    /// The medals and the trash's marks read again, the photo shown and the selection kept among those shown.
    pub fn marks_read(&mut self) {
        (self.gallery.medals, self.gallery.trashed, self.gallery.gear) = crate::gallery::medals::read(&self.paths);
        self.info_stale();
        self.keep_on_shown(crate::gallery::Moves::NONE);
    }

    /// The selection kept to the photos shown, the photo shown moved to the next one shown, else the one before, when it
    /// is no longer shown, with `moves`; the editor's own stays, as no filter takes the photo from under it.
    pub fn keep_on_shown(&mut self, moves: crate::gallery::Moves) {
        let shown = self.shown();
        let mut at = self.index;
        if shown.binary_search(&at).is_err() && !self.editing {
            at = shown.iter().copied().find(|&i| i > at).or(shown.last().copied()).unwrap_or(0);
        }
        let kept: BTreeSet<usize> = self.selected.iter().copied().filter(|i| shown.binary_search(i).is_ok()).collect();
        // In the ONI Trash none picked is a state of its own, its key restoring every photo.
        match kept.is_empty() && shown.binary_search(&at).is_ok() && !self.gallery.trash_open {
            true => self.select_alone(at, moves),
            false => self.select(kept, self.anchor(), at, moves),
        }
    }
}
