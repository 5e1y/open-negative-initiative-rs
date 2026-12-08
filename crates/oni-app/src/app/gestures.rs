//! Gestures on several photos: targets, pastes, the ONI Trash, the confirm sheet's answer.

use super::*;

mod asked;
mod back;
mod versions;
mod busy;
pub use busy::landing_awaited_here;
pub use flight::disk_turn;
mod disk;
mod flight;
mod reread;
mod told;
mod waiting;

pub(in crate::app) use busy::lay_due;
pub(in crate::app) use flight::{Flight, disk_answering, silent_flights};
pub(in crate::app) use waiting::{Aloft, Waiting};

impl Ctl {
    /// `propagationTargets`: the selection, else beside it the open photo; in the gallery the
    /// selection alone, as the photo opened last may not even be on screen. The ONI Trash's never are.
    pub(super) fn targets(&self) -> Vec<String> {
        let gallery = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        self.state.borrow().targets_in(gallery)
    }
}

impl State {
    pub(in crate::app) fn targets_in(&self, gallery: bool) -> Vec<String> {
        if self.picks.selection.is_empty() {
            return self.open_path().map(str::to_string).filter(|_| !gallery).into_iter().collect();
        }
        self.selected()
    }

    /// How many photos a gesture reaches now, the bar's and the menus' count alike.
    pub(in crate::app) fn target_count(&self, gallery: bool) -> usize {
        match self.picks.selection.len() {
            0 => usize::from(self.frame.is_some() && !gallery),
            n => n,
        }
    }
}

impl Ctl {

    /// A gesture on several photos through the core, then what it wrote read back: the rows, the
    /// open frame's sliders, the others' thumbnails.
    pub(super) fn gesture(self: &Rc<Self>, touched: &[String], run: impl FnOnce(&mut oni_core::EditorStore) -> usize) {
        self.gesture_as(tr("Something Went Wrong"), touched, run);
    }

    /// `gesture`, a failure told under the gesture's own name, as Swift's `reportFailure(_:as:)`.
    pub(super) fn gesture_as(self: &Rc<Self>, title: &str, touched: &[String], run: impl FnOnce(&mut oni_core::EditorStore) -> usize) {
        self.gesture_then(title, touched, run, |_, _| {});
    }

    pub(super) fn landed(self: &Rc<Self>, touched: &[String]) {
        self.landed_with(touched, None);
    }

    /// `landed`, its rows read again where the writes ran when `reread` holds them, else off this thread.
    pub(super) fn landed_with(self: &Rc<Self>, touched: &[String], reread: Option<library::Reread>) {
        self.closed_if_trashed();
        self.publish(false);
        match reread {
            Some(reread) => self.reread_landed(touched, reread),
            None => self.reread(touched),
        }
        let open = self.state.borrow().open_path().map(str::to_string);
        for path in touched.iter().filter(|p| Some(*p) != open.as_ref()) {
            self.redraw(path);
        }
    }

    /// `took(_:at:)`: a trashed open frame leaves the editor, which falls back on the gallery.
    pub(super) fn closed_if_trashed(self: &Rc<Self>) {
        let closed = {
            let s = self.state.borrow();
            s.store.path().is_none() && s.frame.is_some()
        };
        if closed {
            self.close_frame();
            self.leave_editor();
            self.blank_canvas();
        }
    }

    /// `undo()`/`redo()`, from the gallery or the editor alike: the one history's step, whichever
    /// photos it touched; a roll's moves walk off this thread, and one walked back in part says how
    /// many items stayed.
    pub(super) fn history_step(self: &Rc<Self>, undo: bool) {
        let _flow = oni_settings::waits::flow("undo");
        let title = if undo { tr("Undo") } else { tr("Redo") };
        if self.busy_said(title) {
            return;
        }
        let parked = {
            let store = &mut self.state.borrow_mut().store;
            store.defer_rewrites(true);
            if undo { store.undo() } else { store.redo() };
            store.defer_rewrites(false);
            store.parked()
        };
        match parked {
            Some(deferred) => {
                self.publish(false);
                let touched: Vec<String> = {
                    let s = self.state.borrow();
                    let history = s.store.history();
                    if undo { history.redo_paths() } else { history.undo_paths() }.into_iter().collect()
                };
                self.rewrite_off(title, deferred, touched, move |c, _, _, reread| c.stepped_with(undo, Some(reread)));
            }
            None => self.stepped(undo),
        }
    }

    /// An undo or a redo the store has taken, from the keys or the phone: its walk run off this
    /// thread, its failure said, and the photos its step touched read again.
    pub(super) fn stepped(self: &Rc<Self>, undo: bool) {
        self.stepped_with(undo, None);
    }

    /// `stepped`, the rows its rewrite read again off this thread when `reread` holds them.
    fn stepped_with(self: &Rc<Self>, undo: bool, reread: Option<library::Reread>) {
        let title = if undo { tr("Undo") } else { tr("Redo") };
        let (touched, failure, walk, marked, regrouped) = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            // The step just taken stands at the other end of the history now.
            let history = store.history();
            let touched: Vec<String> = if undo { history.redo_paths() } else { history.undo_paths() }.into_iter().collect();
            (touched, store.failure.take(), store.walking.take(), store.marked.take(), store.regrouped.take())
        };
        if let Some((from, to)) = regrouped {
            self.regrouped(&from, &to, undo);
        }
        if let Some(walk) = walk {
            return self.walk_off_thread(title, walk, touched);
        }
        if let Some(message) = failure {
            self.told(title, &message);
        }
        if let Some((folder, film)) = marked {
            self.marker_landed(&folder, film);
        }
        self.landed_with(&touched, reread);
    }

    /// `resetAll()`: every target back to its imported state, one gallery step.
    pub(super) fn reset_all(self: &Rc<Self>) {
        let targets = self.targets();
        self.gesture(&targets, |store| store.reset_frames_read(&targets, crate::measuring::kept, crate::measuring::white::kept));
    }

    /// The one way out of the editor, whatever leads there: its modes left, then its full resolution
    /// and copies let go, up to 1.6 GB on a 24 MP frame; the view builds them again once it asks.
    pub(in crate::app) fn leave_editor(self: &Rc<Self>) {
        let _flow = oni_settings::waits::flow("leave the editor");
        let Some(w) = self.window() else { return };
        if w.global::<App>().get_gallery() {
            return;
        }
        // Leaving the editor takes the deck away with no exit event: the preview goes with it.
        self.clear_hover();
        self.leave_modes();
        let open = self.state.borrow().open_path().map(str::to_string);
        if let Some(open) = open {
            self.fly_into_gallery(&open);
        }
        w.global::<App>().set_gallery(true);
        self.leave_together();
        {
            // A full resolution under way keeps its mark: a quick return waits on it, another photo opened calls it off.
            let mut s = self.state.borrow_mut();
            if let Some(f) = s.frame.as_mut() {
                f.release_full();
            }
            s.gpu.current = None;
        }
        // Let go off this thread: a render may hold the engine at the door a resize keeps this thread holding.
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            if let Ok(mut e) = engine.lock() {
                e.trim();
            }
        });
        self.publish_tiles();
    }

    /// `toggleMode()`: the editor on the photo the gallery stands on, or back to the gallery.
    pub(super) fn toggle_mode(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        if !w.global::<App>().get_gallery() {
            return self.leave_editor();
        }
        self.clear_hover();
        self.commit_info_drafts();
        let Some(path) = self.state.borrow().editor_subject() else { return };
        self.open_in_editor(&path);
    }

    /// nil, bronze, silver, gold, then nil again: exactly one medal, never a tier above.
    pub(super) fn cycle_filter(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            s.filter.medal = match s.filter.medal {
                None => Some(Medal::Bronze),
                Some(Medal::Bronze) => Some(Medal::Silver),
                Some(Medal::Silver) => Some(Medal::Gold),
                _ => None,
            };
        }
        self.lay_archive();
    }

    /// `centreSelected()`: the open photo, else the first selected, scrolled into view.
    pub(super) fn show_selected(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            let at = s.open_path().and_then(|p| s.order.iter().position(|o| o == p)).or_else(|| s.order.iter().position(|o| s.picks.selection.contains(o)));
            let Some(at) = at else { return };
            if let Some(top) = s.layout.reveal(at, s.scroll, s.grid.1) {
                s.scroll = top;
            }
        }
        self.publish_tiles();
    }

    /// `pasteSettings(to:)`: one roll's look laid on another asks first.
    pub(super) fn paste(self: &Rc<Self>) {
        self.board_in();
        let targets = self.targets();
        let check = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            store.paste_check(&targets)
        };
        match check {
            PasteCheck::Nothing => {}
            PasteCheck::Ready => self.lay_paste(targets),
            PasteCheck::AnotherRoll => self.confirm(tr("Paste Settings"), Pending::Paste(targets)),
        }
    }

    /// The journal counts the photos the paste changed, as Swift's `before.count`.
    pub(super) fn lay_paste(self: &Rc<Self>, targets: Vec<String>) {
        let laid = targets.clone();
        self.gesture_then(tr("Something Went Wrong"), &targets, |store| store.paste_settings(&laid), |c, changed| {
            c.journal_count(oni_library::journal::Kind::Pasted, changed);
        });
    }

    /// `pasteToRoll()`: a frame on no roll takes the paste alone; another roll's look asks first.
    pub(super) fn paste_to_roll(self: &Rc<Self>) {
        self.board_in();
        let check = {
            let mut s = self.state.borrow_mut();
            let Some(open) = s.open_path().map(str::to_string) else { return };
            let roll = s.store.settings().roll_reference.is_some();
            let store = &mut s.store;
            if !store.has_copied_settings() {
                return;
            }
            if roll { store.paste_check(&[open]) } else { PasteCheck::Ready }
        };
        match check {
            PasteCheck::AnotherRoll => self.confirm(tr("Paste to Roll"), Pending::PasteToRoll),
            _ => self.lay_paste_to_roll(),
        }
    }

    /// The paste laid on the open photo at once, and on the roll's other frames off this thread, the load bar
    /// counting them: a roll of eight hundred on a slow disk never stalls the window.
    pub(super) fn lay_paste_to_roll(self: &Rc<Self>) {
        if self.busy_said(tr("Paste to Roll")) {
            return;
        }
        let (begun, open, alone) = {
            let mut s = self.state.borrow_mut();
            let open = s.open_path().map(str::to_string);
            let store = &mut s.store;
            let mark = store.history().undo_mark();
            let begun = store.paste_to_roll_begun();
            let laid = store.failure.is_none() && store.history().undo_mark() != mark;
            (begun, open, if laid { store.history().undo_paths().len() } else { 0 })
        };
        use oni_core::store::RollPaste;
        let deferred = match begun {
            RollPaste::Off(deferred) => deferred,
            // Only what the store laid is counted and read again.
            RollPaste::Laid if alone > 0 => return self.pasted_to_roll(Vec::new(), open, alone, None),
            RollPaste::Laid => return,
            RollPaste::Refused => return self.told(tr("Paste to Roll"), &self.no_hand_why()),
        };
        let rows: Vec<String> = open.iter().cloned().collect();
        self.rewrite_off(tr("Paste to Roll"), deferred, rows, move |c, count, reached, reread| {
            // The photos the paste reached and wrote are said, beside a refusal or a photo left out.
            c.pasted_to_roll(reached, open, count, Some(reread));
        });
    }

    /// Paste to Roll landed: the frames it reached and the open one read again, `rewritten` said.
    fn pasted_to_roll(self: &Rc<Self>, mut touched: Vec<String>, open: Option<String>, rewritten: usize, reread: Option<library::Reread>) {
        // `rollReach + 1`: the open frame counted once, whether or not its roll lists it.
        touched.retain(|p| Some(p) != open.as_ref());
        touched.extend(open);
        self.journal_count(oni_library::journal::Kind::Pasted, touched.len());
        if let Some(message) = self.state.borrow_mut().store.failure.take() {
            self.told(tr("Something Went Wrong"), &message);
        }
        self.landed_with(&touched, reread);
        if rewritten > 0 {
            self.told_step(tr("Paste to Roll"), &trn("Settings pasted on one photo.", "Settings pasted on {n} photos of the roll.", rewritten as u64));
        }
    }

    /// `pasteFramingToRoll()`: the open frame first, then every frame measured with its roll.
    pub(super) fn paste_framing_to_roll(self: &Rc<Self>) {
        let targets: Vec<String> = {
            let mut s = self.state.borrow_mut();
            let Some(open) = s.open_path().map(str::to_string) else { return };
            let store = &mut s.store;
            let members = store.roll_key().map(|k| store.measured_with(k)).unwrap_or_default();
            std::iter::once(open.clone()).chain(members.into_iter().filter(|m| *m != open)).collect()
        };
        let size = self.image_size();
        let laid = targets.clone();
        self.gesture_then(tr("Something Went Wrong"), &targets, |store| store.paste_framing(&laid, size), |c, rewritten| {
            if rewritten > 0 {
                c.told_step(tr("Paste to Roll"), &trn("Crop pasted on one photo.", "Crop pasted on {n} photos of the roll.", rewritten as u64));
            }
        });
    }

    /// `moveToOniTrash()`: each target's sidecar marked, its files untouched, one gallery step. The
    /// editor stays, on the roll's next frame, else the one before (owner's call).
    pub(super) fn move_to_trash(self: &Rc<Self>) {
        let targets = self.targets();
        let beside = self.window().is_some_and(|w| !w.global::<App>().get_gallery());
        let next = if beside { self.state.borrow().after_trash(&targets) } else { None };
        self.move_paths_to_trash(&targets);
        if let Some(next) = next.filter(|_| self.state.borrow().frame.is_none()) {
            self.state.borrow_mut().designate(&next);
            self.open_photo_then(&next, |c| {
                if let Some(w) = c.window() {
                    w.global::<App>().set_gallery(false);
                }
                c.publish_tiles();
                c.publish_bar();
            });
        }
    }

    /// The marks written off this thread: a roll of three hundred on a slow disk never stalls the window.
    pub(super) fn move_paths_to_trash(self: &Rc<Self>, targets: &[String]) {
        self.mark_off_thread(tr("Move to ONI Trash"), targets.to_vec(), Some(oni_settings::Date::now()));
    }

    /// The film type's tabs: `applyMode` on the selection, else the open photo.
    pub(super) fn film_type(self: &Rc<Self>, index: i32) {
        let Some(mode) = usize::try_from(index).ok().and_then(|i| ConversionMode::ALL.get(i).copied()) else { return };
        let targets = self.targets();
        self.gesture(&targets, |store| store.apply_mode(mode, &targets));
    }

    /// The sheet over the window until a key answers it.
    pub(super) fn confirm(&self, key: &str, pending: Pending) {
        self.ask(tr(ANOTHER_ROLL.0), tr(ANOTHER_ROLL.1), key, false, pending);
    }

    pub(super) fn answered(self: &Rc<Self>, go: bool) {
        if let Some(w) = self.window() {
            w.global::<Confirm>().set_shown(false);
        }
        let pending = self.state.borrow_mut().pending.take();
        if let Some(Pending::Quit(asked)) = pending {
            self.close_answered(asked, go);
        }
        match pending.filter(|_| go) {
            Some(Pending::Paste(targets)) => self.lay_paste(targets),
            Some(Pending::PasteToRoll) => self.lay_paste_to_roll(),
            Some(Pending::DeleteProject(id)) => self.delete_project(id),
            Some(Pending::RestoreAll) => self.restore_all(),
            Some(Pending::DeletePreset(id)) => self.delete_preset(id),
            Some(Pending::UpdatePreset(id)) => self.update_preset(id),
            Some(Pending::ResetToDefault(reach)) => self.reset_to_default(reach),
            Some(Pending::NewRoll(plan, named)) => self.lay_new_roll(*plan, named),
            Some(Pending::Quit(_)) => {}
            Some(Pending::DownloadUpdate) => self.download_update(),
            Some(Pending::Locate(asked)) => self.locate_answered(asked),
            Some(Pending::Run(then)) => then(self),
            None => {}
        }
        self.publish_bar();
    }
}
