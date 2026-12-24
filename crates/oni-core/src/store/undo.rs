//! Undo and redo on the session's one history, whichever frames its step wrote and wherever the
//! hand stands, the gallery or the editor on any frame.

use super::*;
use oni_library::roll_folder::Walk;

impl EditorStore {
    /// No step takes a photo back from where `stands` holds to where it did not, as from its roll's first Prepare.
    pub fn never_undone_past(&mut self, stands: fn(&PipelineSettings) -> bool) {
        self.floor = Some(stands);
    }

    /// The history begun again: what came before is out of the hand's sight, so no undo may reach it.
    pub fn forget_history(&mut self) {
        self.history = History::default();
    }

    pub fn undo(&mut self) -> FieldSet {
        // A step still waiting is recorded first, so the undo takes it back and not the one before; none while a
        // gesture's frames or a roll's, that step's own included, are rewritten, their step yet to land.
        self.release();
        if self.deferring() {
            return FieldSet::EMPTY;
        }
        match self.history.undo_step() {
            Some(step) => self.take_back(step, true),
            None => FieldSet::EMPTY,
        }
    }

    pub fn redo(&mut self) -> FieldSet {
        self.release();
        if self.deferring() {
            return FieldSet::EMPTY;
        }
        match self.history.redo_step() {
            Some(step) => self.take_back(step, false),
            None => FieldSet::EMPTY,
        }
    }

    /// Every photo step `mark` wrote laid back on the settings it left it with, one step named `label` that the photos'
    /// lists read as standing there (`History::shown`); the photos it changed, none where the history no longer holds it.
    pub fn back_to(&mut self, mark: u64, label: String) -> usize {
        let Some(after) = self.history.step(mark).map(|step| step.after.clone()) else { return 0 };
        let targets: Vec<String> = after.keys().cloned().collect();
        let finish = Finish { back_to: Some(mark), ..Finish::named(move |_| label.clone(), targets.clone()) };
        self.lay_finished(&targets, move |p, s| after.get(p).cloned().unwrap_or_else(|| s.clone()), finish)
    }

    /// A version the photo kept laid on it as `parameters::version_on` lays it: one step named `label` the keys take back;
    /// the photos it changed, none where the photo already stands on it.
    pub fn lay_version(&mut self, path: &str, kept: PipelineSettings, label: String) -> usize {
        self.lay_on(&[path.to_string()], move |_, live| crate::parameters::version_on(&kept, live), move |_| label.clone())
    }

    /// A step that moved files is handed to the host as a walk, which runs it off its interface's
    /// thread, the open frames written first; the rest is laid here.
    pub(super) fn take_back(&mut self, step: Step, undoing: bool) -> FieldSet {
        if let Some(disk) = step.disk {
            // A write refused here keeps the files where they are, or an open frame's edits would stay behind; one posted
            // lands before the move, which waits for it, or follows the photo kept in memory.
            let open = self.paths();
            let moved = |p: &String| disk.moves.iter().any(|m| oni_library::paths::holds(&m.from, p) || oni_library::paths::holds(&m.to, p));
            if let Some(error) = self.flush()
                && open.iter().any(moved)
            {
                self.history.give_back(undoing);
                self.failure = Some(oni_i18n::tr!("Nothing was moved, as the open photo's settings could not be saved: {error}", error = error));
                return FieldSet::EMPTY;
            }
            self.walking = Some(Walk { disk, undoing });
            return FieldSet::EMPTY;
        }
        // The ONI Trash's marks and the medals land with the settings, off the host's thread where it runs them.
        let marks = step.trash.as_ref().map(|marks| self.trash_back(marks, undoing));
        let labels = step.medals.as_ref().map(|medals| self.medals_back(medals, undoing)).unwrap_or_default();
        if let Some(members) = step.members.as_ref() {
            let (from, to) = if undoing { (&members.after, &members.before) } else { (&members.before, &members.after) };
            self.regrouped = Some((from.clone(), to.clone()));
        }
        if let Some(m) = &step.marker {
            let film = if undoing { &m.before } else { &m.after };
            match oni_library::folders::set_roll(film.as_ref(), &m.folder) {
                Ok(()) => self.marked = Some((m.folder.clone(), film.clone())),
                Err(e) => self.failure = Some(oni_i18n::tr!("The roll could not be written in its folder: {error}", error = refusal::cause(&e))),
            }
        }
        let (changed, deferred) = self.written_back(if undoing { &step.before } else { &step.after });
        let deferred = match marks {
            Some((files, date)) => deferred.marking(files, date),
            None => deferred,
        };
        self.launched(deferred.labelling(labels));
        changed
    }

    /// A walk that moved nothing gives its step back, so the same key offers it again.
    pub fn walk_refused(&mut self, undoing: bool) {
        self.history.give_back(undoing);
    }

    /// Lays restored settings back: the open frames in memory, so the panel never lags, each one's next step
    /// starting there, one that takes no write left and said; the others through their sidecars, by the rewrite it returns.
    pub(super) fn written_back(&mut self, restored: &Settings) -> (FieldSet, Deferred) {
        for id in restored.values().filter_map(|s| s.roll_reference.as_ref().map(|r| r.id)) {
            self.measured.remove(&RollKey::Measured(id));
        }
        let mut changed = FieldSet::EMPTY;
        let mut passed = 0;
        for f in self.frames.iter_mut() {
            let Some(wanted) = restored.get(&f.path).filter(|wanted| **wanted != f.live) else { continue };
            if !f.takes() {
                passed += 1;
                continue;
            }
            changed = changed.union(FieldSet::between(&f.live, wanted));
            (f.live, f.recorded) = (wanted.clone(), wanted.clone());
        }
        self.passed_said(passed);
        self.moved(changed);
        let others: Vec<String> = self.not_open(&restored.keys().cloned().collect::<Vec<_>>());
        let restored = restored.clone();
        let deferred = self.deferred(Written::default(), &others, Finish::silent(), move |path, _| restored.get(path).cloned());
        (changed, deferred)
    }
}
