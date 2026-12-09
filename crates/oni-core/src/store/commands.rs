//! The commands a hand or a key lands on the open frame, and their steps.

use super::*;

impl EditorStore {
    /// A hand on a control: its notches land at once and the step is recorded on release.
    pub fn hold(&mut self) {
        self.held = true;
    }

    /// The hand lifts and the step is recorded at once, with any step still waiting; every gesture and
    /// undo starts here, so the one history keeps the steps in the order they were taken.
    pub fn release(&mut self) {
        let now = self.now();
        self.release_at(now);
    }

    pub fn release_at(&mut self, now: f64) {
        if std::mem::take(&mut self.held) || self.deferred.is_some() {
            self.settle(now);
        }
    }

    /// The step under way recorded as it stands, a hand still down holding on: what comes next, frames
    /// regrouped, is never part of it.
    pub fn settle_under_way(&mut self) {
        if self.held || self.deferred.is_some() {
            let now = self.now();
            self.settle(now);
        }
    }

    /// The hand lifts and the step waits `SETTLE_DELAY` past the last change, so a press landing
    /// sooner, a double click's second, joins it.
    pub fn release_deferred(&mut self) {
        let now = self.now();
        self.release_deferred_at(now);
    }

    pub fn release_deferred_at(&mut self, now: f64) {
        if std::mem::take(&mut self.held) {
            self.deferred = Some(now + SETTLE_DELAY);
        }
    }

    /// The next unheld change waits `SETTLE_DELAY` like a lifted hand's; a hand on a control
    /// records it at its own release.
    pub fn defer(&mut self) {
        let now = self.now();
        self.defer_at(now);
    }

    pub fn defer_at(&mut self, now: f64) {
        if !self.held && self.deferred.is_none() {
            self.deferred = Some(now + SETTLE_DELAY);
        }
    }

    /// Records the waiting step once due; how long it still waits, `None` when nothing waits
    /// unheld, a hand back on a control recording it at its own release.
    pub fn settle_if_due(&mut self) -> Option<std::time::Duration> {
        let now = self.now();
        self.settle_if_due_at(now).map(std::time::Duration::from_secs_f64)
    }

    pub fn settle_if_due_at(&mut self, now: f64) -> Option<f64> {
        let due = self.deferred.filter(|_| !self.held)?;
        if now < due {
            return Some(due - now);
        }
        self.settle(now);
        None
    }

    pub fn apply(&mut self, command: Command) -> Applied {
        let now = self.now();
        self.apply_at(command, now)
    }

    /// Applies a command as at `now`, seconds on the store's own clock.
    pub fn apply_at(&mut self, command: Command, now: f64) -> Applied {
        // While a gesture's frames are rewritten off the host's thread, no step is taken or walked back and no other
        // photo opens: a step would land out of its order, and a frame opened before its rewrite would miss it.
        if self.rewriting() {
            return Applied::default();
        }
        match command {
            Command::Undo => return Applied { changed: self.undo(), walk: None },
            Command::Redo => return Applied { changed: self.redo(), walk: None },
            _ => {}
        }
        if self.open.is_none() {
            return Applied::default();
        }
        if let Command::Walk { by } = command {
            return Applied { changed: FieldSet::EMPTY, walk: Some(by) };
        }
        if self.inert() {
            return Applied::default();
        }
        let by_hand = !matches!(command, Command::Reset);
        // The frames together take what the command did, read once the open frame has taken it, even
        // where the open frame stood already.
        let taking = (!self.together().is_empty()).then(|| (command.clone(), self.settings.clone()));
        let next = self.commanded(command);
        let changed = self.replace(next);
        match taking {
            Some((command, was)) => self.take_together(&command, &was),
            None if changed.is_empty() => return Applied::default(),
            None => {}
        }
        if by_hand && changed.intersects(FieldSet::of_family(Family::Roll)) {
            self.roll_touched = true;
        }
        if !self.held {
            match self.deferred {
                Some(_) => self.deferred = Some(now + SETTLE_DELAY),
                None => self.settle(now),
            }
        }
        Applied { changed, walk: None }
    }

    pub(super) fn commanded(&self, command: Command) -> PipelineSettings {
        let s = &self.settings;
        match command {
            Command::Set { knob, value } => knob.set(s, value),
            Command::Step { knob, by } => knob.set(s, knob.get(s) + by),
            Command::Write(next) => *next,
            Command::Each(each) => each.on(s),
            Command::Mode(mode) => s.carried(mode),
            Command::Reset => parameters::reset_blank(s),
            // Taken before: a walk handed on, an undo or a redo laid, never commanded.
            Command::Walk { .. } | Command::Undo | Command::Redo => s.clone(),
        }
    }

    /// Records the open frame's step, with the step on the frames together and a Roll Settings gesture on
    /// the roll, as that one step.
    pub(super) fn settle(&mut self, now: f64) {
        self.deferred = None;
        let touched = std::mem::take(&mut self.roll_touched);
        let took = self.step_taken();
        let Some(path) = self.path().map(str::to_string) else { return };
        let (before, after) = (self.recorded.clone(), self.settings.clone());
        let mut step = Written::default();
        if before != after {
            step.0.insert(path.clone(), before.clone());
            step.1.insert(path.clone(), after.clone());
        }
        let planned = self.step_planned(&before, &after, &took, touched, &[]);
        let roll = match planned {
            // The frames together written now, as they show; the roll's other frames off the host's thread after.
            Some((reached, transform)) if self.defers_rolls => {
                let (here, later): (Vec<String>, Vec<String>) = reached.into_iter().partition(|p| self.together.paths.contains(p));
                let transform = std::sync::Arc::new(transform);
                let laid = transform.clone();
                gather(&mut step, self.modify(&here, |p, s| laid(p, s)));
                Some((later, transform))
            }
            Some((reached, transform)) => {
                gather(&mut step, self.modify(&reached, |p, s| transform(p, s)));
                None
            }
            None => None,
        };
        self.recorded = after;
        let mark = self.history.record_edit(&path, step.0, step.1, now);
        if let Some((later, transform)) = roll.filter(|(later, _)| !later.is_empty()) {
            let step: deferred::Steps = vec![(mark, transform.clone())];
            let roll = Deferred { steps: step, ..self.planned(&later, Box::new(move |p, s| transform(p, s))) };
            // A pass not begun takes the next, so a run of notches is one pass of the roll.
            let roll = match self.rolls.pop_back() {
                Some((_, waiting)) => waiting.absorbed(roll),
                None => roll,
            };
            self.rolls.push_back((mark, roll));
        }
    }

    /// The open frame laid as part of a gesture's own step, after the gesture's `release`; the frames
    /// together take it too, but those of `handled`, which the gesture writes itself.
    pub(super) fn lay_open(&mut self, next: PipelineSettings, handled: &[String]) -> Written {
        let Some(path) = self.path().map(str::to_string) else { return Written::default() };
        let before = self.settings.clone();
        if next == before {
            return Written::default();
        }
        self.replace(next.clone());
        let mut step = (Settings::from([(path.clone(), before.clone())]), Settings::from([(path, next.clone())]));
        let took = [together::Took::Wrote(Box::new(before.clone()), Box::new(next.clone()))];
        gather(&mut step, self.lay_step(&before, &next, &took, false, handled));
        self.recorded = next;
        step
    }

    /// The roll the open frame stands on, as its settings in memory say.
    pub fn roll_key(&self) -> Option<RollKey> {
        RollKey::of(self.path()?, &self.settings)
    }

    /// The frames already found on roll `key`, never scanning: what a menu title may read.
    pub fn measured_group(&self, key: impl Into<RollKey>) -> Option<&BTreeSet<String>> {
        self.measured.get(&key.into())
    }

    /// Whether Copy Settings and the framing's Copy have filled the board.
    pub fn has_copied_settings(&self) -> bool {
        self.board.settings.is_some()
    }

    pub fn has_copied_framing(&self) -> bool {
        self.board.framing.is_some()
    }

    /// The frames on roll `key` beside the open frame, scanned once per roll: a copy of the roll
    /// elsewhere is not reached. The open frame counts by its settings in memory.
    pub fn measured_with(&mut self, key: impl Into<RollKey>) -> BTreeSet<String> {
        let key = key.into();
        let mut found = match self.measured.get(&key) {
            Some(known) => known.clone(),
            None => {
                let scanned: BTreeSet<String> = self.archive.members(&key).into_iter().collect();
                self.measured.insert(key.clone(), scanned.clone());
                scanned
            }
        };
        if let Some(open) = &self.open {
            let folder = oni_library::paths::parent(&open.path);
            found.retain(|p| oni_library::paths::parent(p) == folder);
            if RollKey::of(&open.path, &self.settings).as_ref() == Some(&key) {
                found.insert(open.path.clone());
            } else {
                found.remove(&open.path);
            }
        }
        found
    }

    /// The archive's photos in the open photo's folder but itself, read from no file.
    pub(super) fn beside_open(&self) -> Vec<String> {
        let Some(open) = self.path() else { return Vec::new() };
        let folder = oni_library::paths::parent(open);
        self.archive.paths.iter().filter(|p| p.as_str() != open && oni_library::paths::parent(p) == folder).cloned().collect()
    }

    pub(super) fn others_on_roll(&mut self, key: &RollKey) -> Vec<String> {
        let open = self.path().map(str::to_string);
        self.measured_with(key.clone()).into_iter().filter(|p| Some(p) != open.as_ref()).collect()
    }
}
