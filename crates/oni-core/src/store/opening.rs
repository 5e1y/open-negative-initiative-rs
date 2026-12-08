//! Opening a frame on its sidecar and writing it back.

use super::*;

/// What a photo whose original cannot be found says as it opens read-only.
pub const UNREACHABLE: &str = oni_i18n::marked("The original cannot be found; its disk may be disconnected. The photo opens read-only, and nothing is saved.");

/// What a retry says while the original of edits kept in memory is still out of sight.
pub const UNSEEN: &str = oni_i18n::marked("The original cannot be found; its disk may be disconnected.");

/// What a retry says when another file stands where the original was, as a disk of the same name.
pub const ANOTHER: &str = oni_i18n::marked("Another file now stands where the original was; the edits are kept for it.");

/// A frame whose edits a write refused: the edits it held, kept in memory until a write takes them or the hand drops them.
#[derive(Debug, Clone)]
pub struct Unsaved {
    pub path: String,
    pub settings: PipelineSettings,
    /// What the disk held when the frame opened, so a retry of the same settings writes nothing.
    pub(super) persisted: Option<PipelineSettings>,
    /// The original the edits were made over: another file at its path never takes them.
    pub(super) stamp: Option<Stamp>,
    /// The refusal, in the disk's words.
    pub message: String,
}

/// What an opening reads of a photo before the store lays it, made on any thread: its original's stamp, whether it
/// decodes through the mosaic, and its sidecar.
#[derive(Debug)]
pub struct Read {
    pub stamp: Option<Stamp>,
    pub mosaic: bool,
    pub loaded: Result<sidecar::Loaded, sidecar::Error>,
    /// The writes of the photo's sidecar since its opening was asked, which a read made on another thread may miss.
    posted: Option<sidecar::pending::Watch>,
}

impl Read {
    /// `path` read for its opening: a sidecar is absent for a new photo, or when its disk is gone, and the original's
    /// absence says which, so an unplugged roll never opens as a new one that a reconnection would overwrite.
    pub fn of(path: &str, mosaic: bool) -> Read {
        let stamp = stamp(Path::new(path));
        let loaded = match stamp {
            None => Err(sidecar::Error::Io(std::io::Error::new(std::io::ErrorKind::NotFound, tr(UNREACHABLE)))),
            Some(_) => sidecar::read(Path::new(path), mosaic),
        };
        Read { stamp, mosaic, loaded, posted: None }
    }

    /// `of`, made off the interface thread: the writes `posted` watched since the opening was asked are laid as it opens,
    /// as one landed before then has left its slot.
    pub fn watched(path: &str, mosaic: bool, posted: sidecar::pending::Watch) -> Read {
        Read { posted: Some(posted), ..Read::of(path, mosaic) }
    }
}

impl EditorStore {
    /// Opens a frame on its sidecar, writing the previous one first; the one history goes on, so an
    /// edit of the frame left stays within reach of undo.
    pub fn open(&mut self, path: &str) -> Result<(), sidecar::Error> {
        self.open_adjusted(path, |_| {})
    }

    /// `open`, the settings read handed to `adjust` before its steps start on them, as the remembered
    /// flat-field sliders are laid.
    pub fn open_adjusted(&mut self, path: &str, adjust: impl FnOnce(&mut PipelineSettings)) -> Result<(), sidecar::Error> {
        self.leave_for_opening();
        let read = Read::of(path, self.mosaic(path));
        self.opened(path, read, adjust)
    }

    /// `open_adjusted` on what `Read::of` read off this thread: the writes posted since, the frame left's included,
    /// are laid over it from memory, so the store touches no disk.
    pub fn open_read(&mut self, path: &str, read: Read, adjust: impl FnOnce(&mut PipelineSettings)) -> Result<(), sidecar::Error> {
        self.leave_for_opening();
        self.opened(path, read, adjust)
    }

    fn leave_for_opening(&mut self) {
        let _flow = oni_settings::waits::flow("open's flush");
        self.leave();
    }

    fn opened(&mut self, path: &str, read: Read, adjust: impl FnOnce(&mut PipelineSettings)) -> Result<(), sidecar::Error> {
        let Read { stamp: original, mosaic, loaded, posted } = read;
        let loaded = match &posted {
            Some(posted) => sidecar::since(loaded, posted, original),
            None => loaded,
        };
        let absent = original.is_none();
        let (mut settings, writable, persisted, fresh, result, versions) = match sidecar::served_as(loaded, Path::new(path), original) {
            Ok(loaded) => {
                // Settings a write not yet on disk carries are not the disk's.
                let on_disk = !loaded.is_new && sidecar::pending::served_as(Path::new(path), original).is_none();
                let persisted = on_disk.then(|| loaded.settings.clone());
                // A sidecar of an earlier format kept as it is opens read-only and says why.
                let result = loaded.held_back.map_or(Ok(()), |why| Err(sidecar::Error::Held(why)));
                (loaded.settings, loaded.writable, persisted, loaded.is_new, result, loaded.versions)
            }
            // A corrupt sidecar is reported and never overwritten, so it stays repairable by hand.
            Err(e) => (PipelineSettings::rest(ConversionMode::Negative, mosaic), false, None, false, Err(e), Vec::new()),
        };
        // Edits kept for the hand come back with their photo: a writable one takes them as its own and writes them at once,
        // one still out of sight shows them, read-only. Another file at the same path (a disk of the same name) never takes them.
        let kept = self.unsaved().into_iter().rfind(|u| u.path == path && (absent || u.stamp == original));
        let taken = kept.is_some() && writable;
        match &kept {
            Some(u) => settings = u.settings.clone(),
            None => adjust(&mut settings),
        }
        let shown = kept.is_some() && !taken;
        self.open = Some(Open { path: path.to_string(), writable, persisted, absent, fresh, kept: shown, refused: None, stamp: original, versions });
        self.recorded = settings.clone();
        self.replace(settings);
        self.pending = FieldSet::all();
        self.roll_touched = false;
        if taken {
            match &self.writer {
                Some(writer) => writer.retry(Path::new(path), original),
                None => self.unsaved.retain(|u| u.path != path),
            }
        }
        result
    }

    pub fn close(&mut self) {
        self.leave();
        self.open = None;
        self.recorded = PipelineSettings::default();
        self.replace(PipelineSettings::default());
        self.pending = FieldSet::all();
    }

    /// The open frame's last step recorded and its sidecar written; a write refused keeps its edits for the hand, so
    /// leaving a frame on a disk gone never drops them: the writer keeps them, or `unsaved` where the store writes.
    fn leave(&mut self) {
        self.release();
        let Some(message) = self.flush() else { return };
        let Some(open) = self.open.as_ref() else { return };
        let kept = Unsaved { path: open.path.clone(), settings: self.settings.clone(), persisted: open.persisted.clone(), stamp: open.stamp, message };
        self.unsaved.retain(|u| u.path != kept.path);
        self.unsaved.push(kept);
    }

    /// Every path the store holds goes where the disk moved it: the open frame, the edits kept for
    /// a refused write and the frames together; the files are the same ones.
    pub fn follow(&mut self, moves: &[history::Move]) {
        let moved = |path: &str| {
            moves.iter().find(|m| oni_library::paths::holds(&m.from, path)).map(|m| oni_library::paths::moved(path, &m.from, &m.to))
        };
        // The answers of writes ended before the move are laid while their paths still name the frames: a move waits for
        // the writes under it to land, and none is posted under it meanwhile.
        self.hear();
        if let Some(open) = self.open.as_mut()
            && let Some(to) = moved(&open.path)
        {
            open.path = to;
        }
        for kept in &mut self.unsaved {
            if let Some(to) = moved(&kept.path) {
                kept.path = to;
            }
        }
        if let Some(writer) = &self.writer {
            writer.follow(&|p: &Path| moved(&p.to_string_lossy()).map(std::path::PathBuf::from));
        }
        self.together.follow(&moved);
        self.measured.clear();
    }

    /// The steps follow a move made outside them, a folder renamed or found elsewhere; a step's own
    /// moves never do, or its undo would walk from where it already stands.
    pub fn follow_history(&mut self, moves: &[history::Move]) {
        self.history.follow(moves);
    }

    /// The frames whose edits a write refused, oldest first, a write of them on its way again included: the writer's, or
    /// those the store kept where it writes on its own thread.
    pub fn unsaved(&self) -> Vec<Unsaved> {
        let Some(writer) = &self.writer else { return self.unsaved.clone() };
        writer.kept().into_iter().map(|k| Unsaved {
            path: k.snapshot.original.to_string_lossy().into_owned(),
            settings: k.snapshot.settings,
            persisted: None,
            stamp: k.snapshot.stamp,
            message: super::posting::said(&k.refusal).unwrap_or_default(),
        }).collect()
    }

    /// Writes again the kept frames `named` names, every one for none, never beside an original out of sight; the first
    /// refusal's message, none while a writer answers. Named, the hand asked it.
    pub fn retry_unsaved(&mut self, named: Option<&[String]>) -> Option<String> {
        let names = |path: &str| named.is_none_or(|n| n.iter().any(|p| p == path));
        if let Some(writer) = self.writer.clone() {
            let mut posted = false;
            for kept in writer.kept().into_iter().filter(|k| !k.waits && names(&k.snapshot.original.to_string_lossy())) {
                writer.retry(&kept.snapshot.original, kept.snapshot.stamp);
                posted = true;
            }
            if posted || named.is_some() {
                self.retried = Some(named.is_some() || self.retried == Some(true));
            }
            return None;
        }
        let mut refused = None;
        self.unsaved.retain(|u| {
            if !names(&u.path) {
                return true;
            }
            let failure = match stamp(Path::new(&u.path)) {
                None => Some(tr(UNSEEN).to_string()),
                Some(now) if Some(now) != u.stamp => Some(tr(ANOTHER).to_string()),
                Some(_) => sidecar::flush(&u.settings, Some(Path::new(&u.path)), u.persisted.as_ref(), true),
            };
            if let Some(m) = &failure {
                refused.get_or_insert_with(|| m.clone());
            }
            failure.is_some()
        });
        refused
    }

    /// The edits kept for the frames `named` names, dropped at the hand's word with every write of them on its way;
    /// whether the open frame was among them, which then opens again on its sidecar.
    pub fn discard_unsaved(&mut self, named: &[String]) -> bool {
        self.retried = None;
        let dropped: Vec<Unsaved> = self.unsaved().into_iter().filter(|u| named.contains(&u.path)).collect();
        for u in &dropped {
            match &self.writer {
                Some(writer) => writer.discard(Path::new(&u.path), u.stamp),
                None => self.unsaved.retain(|kept| (&kept.path, kept.stamp) != (&u.path, u.stamp)),
            }
        }
        let dropped: Vec<String> = dropped.into_iter().map(|u| u.path).collect();
        // What the store holds of a photo dropped goes too, so nothing writes those edits again: the open frame takes no
        // hand until it opens again on its sidecar, a frame together no step until the frames are read again.
        let open = self.open.as_mut().filter(|o| dropped.contains(&o.path));
        let shown = open.is_some();
        if let Some(open) = open {
            open.writable = false;
        }
        self.together.forget(&dropped);
        shown
    }

    /// Writes what the store shows, a step whose hand has lifted recorded first, one still down left alone; the failure's
    /// message. With a writer the settings are posted, and its answers say how it went (`take_heard`).
    pub fn flush(&mut self) -> Option<String> {
        if !self.held && self.deferred.is_some() {
            let now = self.now();
            self.settle(now);
        }
        if let Some(writer) = self.writer.clone() {
            self.post_open(&writer);
            return None;
        }
        let open = self.open.as_ref()?;
        // Another file at the original's path, a disk of the same name, never takes the frame's settings.
        let another = open.stamp.is_some() && stamp(Path::new(&open.path)).is_some_and(|now| Some(now) != open.stamp);
        let failure = if another {
            (open.persisted.as_ref() != Some(&self.settings)).then(|| tr(ANOTHER).to_string())
        } else {
            sidecar::flush(&self.settings, Some(Path::new(&open.path)), open.persisted.as_ref(), open.writable)
        };
        if failure.is_none() && open.writable && sidecar::should_write(&self.settings, Path::new(&open.path)) {
            self.open.as_mut().expect("open frame").persisted = Some(self.settings.clone());
        }
        if let Some(message) = &failure {
            self.failure = Some(message.clone());
        }
        failure
    }

    /// The balance a reading lays on the open photo as it opens, in its settings and the state its next step starts from:
    /// a reading adds no step of its own.
    pub fn lay_read_balance(&mut self, path: &str, laid: &PipelineSettings) {
        if self.path() != Some(path) {
            return;
        }
        let balanced = |s: &mut PipelineSettings| {
            (s.balance_filters, s.balance_mode, s.balance_method) = (laid.balance_filters, laid.balance_mode, laid.balance_method.clone());
            s.print.set_filters(laid.print.filters());
        };
        let mut next = self.settings.clone();
        balanced(&mut next);
        balanced(&mut self.recorded);
        self.replace(next);
    }

    pub(super) fn replace(&mut self, next: PipelineSettings) -> FieldSet {
        let changed = FieldSet::between(&self.settings, &next);
        if !changed.is_empty() {
            self.settings = next;
            self.pending = self.pending.union(changed);
            self.revision += 1;
        }
        changed
    }
}
