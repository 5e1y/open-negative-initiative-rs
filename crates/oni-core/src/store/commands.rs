//! The commands a hand or a key lands on the open frames, and their steps.

use super::*;

impl EditorStore {
    /// A hand on a control: its notches land at once and the step is recorded on release.
    pub fn hold(&mut self) {
        self.held = true;
    }

    /// Whether a hand holds the step under way: every command until it lifts joins that step.
    pub fn holding(&self) -> bool {
        self.held
    }

    /// The hand lifts and the step is recorded at once, with any step still waiting; every gesture and
    /// undo starts here, so the one history keeps the steps in the order they were taken.
    pub fn release(&mut self) {
        let now = self.now();
        self.release_at(now);
    }

    /// `release`, and the step on top closed: a tap or a stroke is a step of its own however soon it follows another,
    /// where notches of one setting close in time are one.
    pub fn part(&mut self) {
        self.release();
        self.history.close();
    }

    pub fn release_at(&mut self, now: f64) {
        if std::mem::take(&mut self.held) {
            self.settle(now);
        }
    }

    /// The step under way recorded as it stands, a hand still down holding on: what comes next, frames
    /// regrouped, is never part of it.
    pub fn settle_under_way(&mut self) {
        if self.held {
            let now = self.now();
            self.settle(now);
        }
    }

    pub fn apply(&mut self, command: Command) -> Applied {
        let now = self.now();
        self.apply_at(command, now)
    }

    /// Applies a command on every open frame that takes a hand, as at `now`, seconds on the store's own clock.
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
        if self.frames.is_empty() {
            return Applied::default();
        }
        if let Command::Walk { by } = command {
            return Applied { changed: FieldSet::EMPTY, walk: Some(by) };
        }
        if !self.frames.iter().any(Frame::takes) {
            self.failure = Some(tr(self.no_hand_why()).to_string());
            return Applied::default();
        }
        let by_hand = !matches!(command, Command::Reset);
        let changed = match self.took_of(command) {
            Some(took) => self.lay_took(took, by_hand),
            None => FieldSet::EMPTY,
        };
        // A hand's step may move what a roll shares on any frame, each carried to its roll.
        if by_hand && changed.intersects(FieldSet::of_family(Family::Roll)) {
            self.roll_touched = true;
        }
        if !self.held {
            self.settle(now);
        }
        Applied { changed, walk: None }
    }

    /// What `command` asks of each frame open; a structured edit is the panel's frame's, which takes writes.
    fn took_of(&self, command: Command) -> Option<step::Took> {
        use step::Took;
        Some(match command {
            Command::Set { knob, value } => Took::Set(knob, value),
            Command::Step { knob, by } => Took::Moved(knob, by),
            Command::Write(now) => {
                let from = self.reference().filter(|f| f.takes())?;
                Took::Laid { from: from.path.clone(), was: Box::new(from.live.clone()), now }
            }
            Command::Each(each) => Took::Each(each),
            Command::Mode(mode) => Took::Mode(mode),
            Command::Reset => Took::Each(crate::command::Each::new(|_, s| parameters::reset_blank(s))),
            // Taken before: a walk handed on, an undo or a redo laid, never commanded.
            Command::Walk { .. } | Command::Undo | Command::Redo => return None,
        })
    }

    /// Records the step every open frame took, with what their rolls share on the frames of those rolls not open, as that
    /// one step; a frame that takes no hand left as it was, and said.
    pub(super) fn settle(&mut self, now: f64) {
        let touched = std::mem::take(&mut self.roll_touched);
        let took = std::mem::take(&mut self.took);
        let mut step = Written::default();
        for f in self.frames.iter().filter(|f| f.recorded != f.live) {
            step.0.insert(f.path.clone(), f.recorded.clone());
            step.1.insert(f.path.clone(), f.live.clone());
        }
        if touched && let Some((reached, transform)) = self.roll_planned() {
            gather(&mut step, self.modify(&reached, |p, s| transform(p, s)));
        }
        for f in &mut self.frames {
            f.recorded = f.live.clone();
        }
        if !took.is_empty() && !step.0.is_empty() {
            self.passed_said(self.frames.iter().filter(|f| !f.takes()).count());
        }
        let selection = self.paths();
        self.history.record_edit(&selection, step.0, step.1, now);
    }

    /// `passed` frames open that take no write, left as they were by a step the others took, said.
    pub(super) fn passed_said(&mut self, passed: usize) {
        if passed > 0 {
            self.failure = Some(trn("{n} read-only photo was left as it is.", "{n} read-only photos were left as they are.", passed as u64));
        }
    }

    /// The open frames among `targets` laid by `transform` in memory as part of a gesture's own step, after its
    /// `release`, each its sidecar written at rest; a frame that takes no hand left; what they were and became.
    pub(super) fn lay_open(&mut self, targets: &[String], transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings>) -> Written {
        let mut step = Written::default();
        let mut changed = FieldSet::EMPTY;
        for f in self.frames.iter_mut().filter(|f| f.takes() && targets.contains(&f.path)) {
            let Some(next) = transform(&f.path, &f.live).filter(|next| *next != f.live) else { continue };
            changed = changed.union(FieldSet::between(&f.live, &next));
            step.0.insert(f.path.clone(), f.live.clone());
            step.1.insert(f.path.clone(), next.clone());
            (f.live, f.recorded) = (next.clone(), next);
        }
        self.moved(changed);
        step
    }

    /// `targets` but the frames open, which a gesture lays in memory.
    pub(super) fn not_open(&self, targets: &[String]) -> Vec<String> {
        targets.iter().filter(|p| !self.is_open(p)).cloned().collect()
    }

    /// Shim: the roll the first open frame stands on, as its settings in memory say.
    pub fn roll_key(&self) -> Option<RollKey> {
        RollKey::of(self.path()?, self.settings())
    }

    /// Whether Copy Settings and the framing's Copy have filled the board.
    pub fn has_copied_settings(&self) -> bool {
        self.board.settings.is_some()
    }

    pub fn has_copied_framing(&self) -> bool {
        self.board.framing.is_some()
    }

    /// The frames on roll `key` beside the first open frame, scanned once per roll: a copy of the roll elsewhere is not
    /// reached. The open frames count by their settings in memory.
    pub fn measured_with(&mut self, key: impl Into<RollKey>) -> BTreeSet<String> {
        let key = key.into();
        match self.path().map(str::to_string) {
            Some(open) => self.members_beside(&key, &open),
            None => self.scanned(&key),
        }
    }

    /// The rolls the open frames stand on, each once.
    pub fn roll_keys(&self) -> Vec<RollKey> {
        let mut keys: Vec<RollKey> = Vec::new();
        for key in self.frames.iter().filter_map(|f| RollKey::of(&f.path, &f.live)) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    /// What Paste to Roll reaches: every open frame, and every frame of each one's roll in its folder.
    pub fn roll_reach(&mut self) -> BTreeSet<String> {
        let open: Vec<(String, Option<RollKey>)> = self.frames.iter().map(|f| (f.path.clone(), RollKey::of(&f.path, &f.live))).collect();
        let mut reach = BTreeSet::new();
        for (path, key) in open {
            if let Some(key) = key {
                reach.extend(self.members_beside(&key, &path));
            }
            reach.insert(path);
        }
        reach
    }

    /// The frames on roll `key` in `beside`'s folder, the open frames counted by their settings in memory.
    pub(super) fn members_beside(&mut self, key: &RollKey, beside: &str) -> BTreeSet<String> {
        let folder = oni_library::paths::parent(beside);
        let mut found = self.scanned(key);
        found.retain(|p| oni_library::paths::parent(p) == folder);
        for f in &self.frames {
            match RollKey::of(&f.path, &f.live).as_ref() == Some(key) && oni_library::paths::parent(&f.path) == folder {
                true => found.insert(f.path.clone()),
                false => found.remove(&f.path),
            };
        }
        found
    }

    /// The frames whose sidecars name roll `key`, scanned once per roll.
    fn scanned(&mut self, key: &RollKey) -> BTreeSet<String> {
        if let Some(known) = self.measured.get(key) {
            return known.clone();
        }
        let scanned: BTreeSet<String> = self.archive.members(key).into_iter().collect();
        self.measured.insert(key.clone(), scanned.clone());
        scanned
    }

    /// The archive's photos in the first open photo's folder but those open, read from no file.
    pub(super) fn beside_open(&self) -> Vec<String> {
        let folders: BTreeSet<String> = self.frames.iter().map(|f| oni_library::paths::parent(&f.path)).collect();
        self.archive.paths.iter().filter(|p| !self.is_open(p) && folders.contains(&oni_library::paths::parent(p))).cloned().collect()
    }
}
