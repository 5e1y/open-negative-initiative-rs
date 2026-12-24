//! Opening frames on their sidecars and writing them back.

use super::*;
use std::path::PathBuf;

/// What a photo whose original cannot be found says as it opens read-only.
pub(crate) const UNREACHABLE: &str = oni_i18n::marked("The original cannot be found; its disk may be disconnected. The photo opens read-only, and nothing is saved.");

/// What a retry says while the original of edits kept in memory is still out of sight.
pub const UNSEEN: &str = oni_i18n::marked("The original cannot be found; its disk may be disconnected.");

/// What a retry says when another file stands where the original was, as a disk of the same name.
pub(crate) const ANOTHER: &str = oni_i18n::marked("Another file now stands where the original was; the edits are kept for it.");

/// A frame whose edits a write refused: the edits it held, kept in memory until a write takes them or the hand drops them.
#[derive(Debug, Clone)]
pub struct Unsaved {
    pub path: String,
    pub settings: PipelineSettings,
    /// What the disk held when the frame opened, so a retry of the same settings writes nothing.
    pub(super) persisted: Option<PipelineSettings>,
    /// The original the edits were made over: another file at its path never takes them.
    pub(super) stamp: Option<Stamp>,
    /// The sidecar that refused them: a photo in a roll and among the single photos has one in each.
    pub(super) sidecar: PathBuf,
    /// The refusal, in the disk's words.
    pub message: String,
}

impl Unsaved {
    /// Whether they are the edits of `path` as the open list reads it, over the original `now` describes.
    pub(super) fn of(&self, path: &str, now: Option<Stamp>) -> bool {
        self.path == path && self.stamp == now && self.here()
    }

    /// Whether their photo's sidecar is still the one that refused them.
    fn here(&self) -> bool {
        sidecar::url_for(Path::new(&self.path)) == self.sidecar
    }

    /// Whether the file at its path is still the one the edits were made over.
    pub fn stands(&self) -> bool {
        self.of(&self.path, stamp(Path::new(&self.path)))
    }
}

/// What an opening reads of a photo before the store lays it, made on any thread: its original's stamp, whether it
/// decodes through the mosaic, and its sidecar.
#[derive(Debug)]
pub struct Read {
    pub stamp: Option<Stamp>,
    pub mosaic: bool,
    pub loaded: Result<sidecar::Loaded, sidecar::Error>,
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
        Read { stamp, mosaic, loaded }
    }
}

impl EditorStore {
    /// Opens a frame alone on its sidecar, writing those open first; the one history goes on, so an edit of a frame left
    /// stays within reach of undo.
    pub fn open(&mut self, path: &str) -> Result<(), sidecar::Error> {
        self.open_adjusted(path, |_| {})
    }

    /// `open`, the settings read handed to `adjust` before its steps start on them, as the remembered
    /// flat-field sliders are laid.
    pub fn open_adjusted(&mut self, path: &str, adjust: impl FnOnce(&mut PipelineSettings)) -> Result<(), sidecar::Error> {
        self.leave_for_opening();
        let read = Read::of(path, self.mosaic(path));
        let (frame, result) = self.frame_of(path, read, adjust);
        self.frames = vec![frame];
        self.pending = FieldSet::all();
        self.revision += 1;
        result
    }

    fn leave_for_opening(&mut self) {
        let _flow = oni_settings::waits::flow("open's flush");
        self.leave();
    }

    /// The frame `path` as `read` found it, the edits kept for the hand on it coming back; what its opening says.
    pub(super) fn frame_of(&mut self, path: &str, read: Read, adjust: impl FnOnce(&mut PipelineSettings)) -> (Frame, Result<(), sidecar::Error>) {
        let Read { stamp: original, mosaic, loaded } = read;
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
        let kept = self.unsaved().into_iter().rfind(|u| u.path == path && u.here() && (absent || u.stamp == original));
        let taken = kept.is_some() && writable;
        match &kept {
            Some(u) => settings = u.settings.clone(),
            None => adjust(&mut settings),
        }
        let shown = kept.is_some() && !taken;
        let open = Open { writable, persisted, absent, fresh, kept: shown, refused: None, stamp: original, versions };
        let frame = Frame { path: path.to_string(), open, recorded: settings.clone(), live: settings };
        self.roll_touched = false;
        if taken {
            match &self.writer {
                Some(writer) => writer.retry(Path::new(path), original),
                None => self.unsaved.retain(|u| !u.of(path, original)),
            }
        }
        (frame, result)
    }

    pub fn close(&mut self) {
        self.leave();
        self.frames.clear();
        self.pending = FieldSet::all();
        self.revision += 1;
    }

    /// The open frames' last step recorded and their sidecars written (`written_out`).
    pub(super) fn leave(&mut self) {
        self.release();
        self.written_out();
    }

    /// The open frames' sidecars written, a hand still down holding on; a write refused keeps its edits for the hand, so
    /// leaving a frame on a disk gone never drops them: the writer keeps them, or `unsaved` where the store writes.
    pub(super) fn written_out(&mut self) {
        for at in 0..self.frames.len() {
            let Some(message) = self.flush_frame(at) else { continue };
            let f = &self.frames[at];
            let sidecar = sidecar::url_for(Path::new(&f.path));
            let kept = Unsaved { path: f.path.clone(), settings: f.live.clone(), persisted: f.open.persisted.clone(), stamp: f.open.stamp, sidecar, message };
            self.keep_unsaved(kept);
        }
    }

    /// `kept` in place of the edits kept before it for the same sidecar, which it holds.
    pub(super) fn keep_unsaved(&mut self, kept: Unsaved) {
        self.unsaved.retain(|u| (&u.path, &u.sidecar) != (&kept.path, &kept.sidecar));
        self.unsaved.push(kept);
    }

    /// Every path the store holds goes where the disk moved it: the open frames and the edits kept for a refused write;
    /// the files are the same ones.
    pub fn follow(&mut self, moves: &[history::Move]) {
        let moved = |path: &str| {
            moves.iter().find(|m| oni_library::paths::holds(&m.from, path)).map(|m| oni_library::paths::moved(path, &m.from, &m.to))
        };
        // The answers of writes ended before the move are laid while their paths still name the frames: a move waits for
        // the writes under it to land, and none is posted under it meanwhile.
        self.hear();
        for frame in &mut self.frames {
            if let Some(to) = moved(&frame.path) {
                frame.path = to;
            }
        }
        for kept in &mut self.unsaved {
            if let Some(to) = moved(&kept.path) {
                (kept.path, kept.sidecar) = (to.clone(), sidecar::url_for(Path::new(&to)));
            }
        }
        if let Some(writer) = &self.writer {
            writer.follow(&|p: &Path| moved(&p.to_string_lossy()).map(std::path::PathBuf::from));
        }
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
            sidecar: sidecar::url_for(&k.snapshot.original),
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
                // Another list reads the photo now, its sidecar there not theirs: they wait for their own.
                _ if !u.here() => Some(u.message.clone()),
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
    /// whether an open frame was among them, which then opens again on its sidecar.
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
        // What the store holds of a photo dropped goes too, so nothing writes those edits again: an open frame takes no
        // hand until it opens again on its sidecar.
        let mut shown = false;
        for frame in self.frames.iter_mut().filter(|f| dropped.contains(&f.path)) {
            (frame.open.writable, shown) = (false, true);
        }
        shown
    }

    /// Writes what the store shows of every open frame, a step still under a hand left alone; the first failure's message.
    /// With a writer the settings are posted, and its answers say how it went (`take_heard`).
    pub fn flush(&mut self) -> Option<String> {
        let mut failure = None;
        for at in 0..self.frames.len() {
            let refused = self.flush_frame(at);
            failure = failure.or(refused);
        }
        failure
    }

    /// The open frame at `at` written, or posted to the writer; the failure's message.
    fn flush_frame(&mut self, at: usize) -> Option<String> {
        if let Some(writer) = self.writer.clone() {
            self.post_frame(at, &writer);
            return None;
        }
        let f = &mut self.frames[at];
        // Another file at the original's path, a disk of the same name, never takes the frame's settings.
        let another = f.open.stamp.is_some() && stamp(Path::new(&f.path)).is_some_and(|now| Some(now) != f.open.stamp);
        let failure = if another {
            (f.open.persisted.as_ref() != Some(&f.live)).then(|| tr(ANOTHER).to_string())
        } else {
            sidecar::flush(&f.live, Some(Path::new(&f.path)), f.open.persisted.as_ref(), f.open.writable)
        };
        if failure.is_none() && f.open.writable && sidecar::should_write(&f.live, Path::new(&f.path)) {
            f.open.persisted = Some(f.live.clone());
        }
        if let Some(message) = &failure {
            self.failure = Some(message.clone());
        }
        failure
    }

    /// The balance a reading lays on the open photo `path` as it opens, in its settings and the state its next step starts
    /// from: a reading adds no step of its own.
    pub fn lay_read_balance(&mut self, path: &str, laid: &PipelineSettings) {
        let balanced = |s: &mut PipelineSettings| {
            (s.balance_filters, s.balance_mode, s.balance_method) = (laid.balance_filters, laid.balance_mode, laid.balance_method.clone());
            s.print.set_filters(laid.print.filters());
        };
        let Some(frame) = self.frames.iter_mut().find(|f| f.path == path) else { return };
        let was = frame.live.clone();
        balanced(&mut frame.live);
        balanced(&mut frame.recorded);
        let changed = FieldSet::between(&was, &frame.live);
        self.moved(changed);
    }

    /// What the open photo `path` read of itself, `reference` its own: in its settings and the state its next step starts
    /// from, a reading adding no step of its own.
    pub fn lay_own_reading(&mut self, path: &str, reference: &oni_settings::frame::RollReference) {
        let Some(frame) = self.frames.iter_mut().find(|f| f.path == path) else { return };
        let was = frame.live.clone();
        for s in [&mut frame.live, &mut frame.recorded] {
            *s = crate::auto::waiting(crate::balance::carried(reference, s), crate::auto::Modes::current());
        }
        let changed = FieldSet::between(&was, &frame.live);
        self.moved(changed);
    }

    /// The open photo `path`'s automatic White point laid on `white`, its own lights' reading, where it waits on it: in its
    /// settings and the state its next step starts from, a reading adding no step of its own.
    pub fn lay_read_white(&mut self, path: &str, white: f32) {
        let Some(frame) = self.frames.iter_mut().find(|f| f.path == path) else { return };
        let was = frame.live.clone();
        for s in [&mut frame.live, &mut frame.recorded] {
            if crate::auto::waits(s) {
                *s = crate::auto::Found { balance: None, white: Some(white) }.laid(s);
            }
        }
        let changed = FieldSet::between(&was, &frame.live);
        self.moved(changed);
    }

    /// The measuring window found for the open photo `path`, in its settings and the state its next step starts from: a
    /// reading adds no step of its own.
    pub fn lay_found_window(&mut self, path: &str, window: oni_settings::cg::Rect) {
        let Some(frame) = self.frames.iter_mut().find(|f| f.path == path) else { return };
        let was = frame.live.clone();
        for s in [&mut frame.live, &mut frame.recorded] {
            s.geometry.measure_window = Some(window);
        }
        let changed = FieldSet::between(&was, &frame.live);
        self.moved(changed);
    }
}
