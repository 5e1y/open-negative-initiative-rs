//! The open frame's settings, the one place a gesture writes them. A notch is one write and
//! reports the fields it moved; the sidecar stays the truth and is written through `oni-settings`.

use crate::balance::{self, Measure, Strategy};
use crate::command::Command;
use crate::fields::{Family, FieldSet};
use crate::parameters;
use crate::presets::Preset;
use oni_library::history::{self, History, Marker, Step, Trash};
use oni_library::roll_membership::{self, RollKey};
use oni_library::{refusal, trash};
use oni_i18n::{tr, trn};
use oni_settings::document;
use oni_settings::frame::Geometry;
use oni_settings::settings::{look_settings, roll_settings};
use oni_settings::sidecar::writer::{Stamp, stamp};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Date, Id, PipelineSettings};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::Instant;

mod opening;
mod commands;
mod deferred;
mod writes;
mod posting;
pub use deferred::{Deferred, Mosaic, Rewritten};
pub use posting::Heard;
pub use paste::RollPaste;
pub use together::{Joined, Joining, read_together};
use deferred::Finish;
mod undo;
mod paste;
mod several;
mod oni_trash;
mod together;

use writes::{Written, gather};
pub use writes::Writing;

pub use opening::{Read, Unsaved};
pub use oni_library::roll_folder::{Walk, Walked};
pub use oni_trash::mark_run;

pub mod roll;

/// Seconds an unheld edit rests before its step is recorded, on the deferred release.
pub const SETTLE_DELAY: f64 = 0.15;

type Settings = BTreeMap<String, PipelineSettings>;

/// The host's view of the library: every frame's path, and which decode through the RAW mosaic,
/// which the host reads off the bytes.
pub struct Archive {
    pub paths: Vec<String>,
    /// Each path's roll as the host's index rows cache it; none given, each sidecar is read for it.
    pub rolls: Option<std::collections::HashMap<String, Option<RollKey>>>,
    /// Shared, so a mark run off the host's thread reads the same rule.
    pub mosaic: std::sync::Arc<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl Archive {
    pub fn new(paths: Vec<String>, mosaic: impl Fn(&Path) -> bool + Send + Sync + 'static) -> Archive {
        Archive { paths, rolls: None, mosaic: std::sync::Arc::new(mosaic) }
    }

    /// The frames among the paths standing on roll `key`, told off the rows when the host gave them.
    pub fn members(&self, key: &RollKey) -> std::collections::HashSet<String> {
        match &self.rolls {
            Some(rolls) => self.paths.iter().filter(|p| rolls.get(*p).is_some_and(|k| k.as_ref() == Some(key))).cloned().collect(),
            None => roll_membership::members(key, &self.paths),
        }
    }

    /// The reference `path` stands on, off its row when the host gave one, else off its sidecar.
    pub fn reference(&self, path: &str) -> Option<oni_settings::Id> {
        match self.rolls.as_ref().and_then(|rolls| rolls.get(path)) {
            Some(Some(RollKey::Measured(id))) => Some(*id),
            Some(_) => None,
            None => roll_membership::reference(path),
        }
    }
}

/// What one command did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Applied {
    /// The open frame's fields it moved.
    pub changed: FieldSet,
    /// A walk the host performs, the store holding no list of frames.
    pub walk: Option<i8>,
}

/// The settings pasted between frames, as the codec writes them so a paste reads as a sidecar does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
    pub settings: Option<String>,
    pub framing: Option<Geometry>,
}

/// Whether a paste lays one roll's look on another, which the hand confirms first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteCheck {
    Nothing,
    Ready,
    AnotherRoll,
}

struct Open {
    path: String,
    writable: bool,
    /// What the disk holds, so a write of the same settings is skipped.
    persisted: Option<PipelineSettings>,
    /// Its original cannot be seen: every hand on it is refused, nothing is written.
    absent: bool,
    /// No sidecar lay beside it as it opened, nor was one on its way: at rest it seeds none.
    fresh: bool,
    /// It shows edits kept for the hand that it did not take: read-only until a write lands them or the hand drops them.
    kept: bool,
    /// Why its last write answered was refused, until one lands.
    refused: Option<String>,
    /// The original it opened on, its size and date: its writes land on that file alone.
    stamp: Option<Stamp>,
    /// The versions it keeps, oldest first, as its sidecar held them and the hand changed them since.
    versions: Vec<oni_settings::Version>,
}

pub struct EditorStore {
    open: Option<Open>,
    settings: PipelineSettings,
    /// The open frame as its last step left it, where its next step starts.
    recorded: PipelineSettings,
    /// The session's one undo history, every frame's steps, in the gallery as in the editor.
    history: History,
    archive: Archive,
    pub board: Board,
    held: bool,
    /// When a lifted hand's step is recorded; every change before it moves it on.
    deferred: Option<f64>,
    /// A hand edit of a Roll Settings field waiting for its step, to write the roll with it.
    roll_touched: bool,
    /// A look laid on the open frame waiting for its step, to lay it on the rest of the roll.
    /// A gesture's frames being rewritten off the host's thread, what it lands with: no hand moves the store meanwhile.
    deferring: Option<deferred::Landing>,
    /// Whether the host runs the gesture under way's rewrite off its thread, and the one it parked for it.
    defers: bool,
    parked: Option<Deferred>,
    /// The roll's writes each edit of the open photo leaves, run one at a time off the host's thread where it
    /// runs them, with the mark of the step each joins; whether one runs.
    defers_rolls: bool,
    rolls: std::collections::VecDeque<(Option<u64>, Deferred)>,
    rolling: bool,
    /// Files move off the host's thread: the paths every write would name are changing.
    moving: bool,
    /// Frames edited together with the open one, every step laid on them too.
    together: together::Together,
    measured: HashMap<RollKey, BTreeSet<String>>,
    pending: FieldSet,
    revision: u64,
    epoch: Instant,
    /// The last failure a gesture met, for the host to show.
    pub failure: Option<String>,
    /// The last undo or redo of a roll on the disk, for the host to run off its thread.
    pub walking: Option<oni_library::roll_folder::Walk>,
    /// The roll marker a gesture, an undo or a redo last wrote, for the host to show the folder's roll.
    pub marked: Option<(String, Option<oni_settings::Film>)>,
    /// The projects' members an undo or a redo last turned back, from the step's one end to its
    /// other, for the host to lay on the projects as they stand and save.
    pub regrouped: Option<(oni_library::project::Rosters, oni_library::project::Rosters)>,
    /// Frames left with edits their sidecar refused, kept until a write takes them or the hand drops them, where the store
    /// writes on its own thread; a writer keeps its own.
    unsaved: Vec<opening::Unsaved>,
    /// The writer the sidecars go to off the host's thread; none writes them on the caller's.
    writer: Option<oni_settings::sidecar::writer::Writer>,
    /// What the writer's answers said since the host last took it.
    heard: Heard,
    /// The unsaved frames' edits were posted again and not all answered, at the hand's word or not.
    retried: Option<bool>,
}

impl EditorStore {
    pub fn new(archive: Archive) -> EditorStore {
        EditorStore {
            open: None,
            settings: PipelineSettings::default(),
            recorded: PipelineSettings::default(),
            history: History::default(),
            archive,
            board: Board::default(),
            held: false,
            deferred: None,
            roll_touched: false,
            deferring: None,
            defers: false,
            parked: None,
            defers_rolls: false,
            rolls: std::collections::VecDeque::new(),
            rolling: false,
            moving: false,
            together: together::Together::default(),
            measured: HashMap::new(),
            pending: FieldSet::EMPTY,
            revision: 0,
            epoch: Instant::now(),
            failure: None,
            walking: None,
            marked: None,
            regrouped: None,
            unsaved: Vec::new(),
            writer: None,
            heard: Heard::default(),
            retried: None,
        }
    }

    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    pub fn settings(&self) -> &PipelineSettings {
        &self.settings
    }

    pub fn path(&self) -> Option<&str> {
        self.open.as_ref().map(|o| o.path.as_str())
    }

    pub fn writable(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.writable)
    }

    /// The versions the open photo keeps, oldest first.
    pub fn versions(&self) -> &[oni_settings::Version] {
        self.open.as_ref().map_or(&[], |o| &o.versions)
    }

    /// The open photo's versions as the hand left them, written with its settings as they stand over the original it
    /// opened on (`posting::post_versions`); a photo read-only keeps its own.
    pub fn set_versions(&mut self, versions: Vec<oni_settings::Version>) {
        if self.open.as_ref().is_some_and(|o| o.writable && !o.absent) {
            self.post_versions(versions);
        }
    }

    /// The open frame's settings are those its sidecar holds, written since or read as it opened.
    pub fn kept(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.writable && o.persisted.as_ref() == Some(&self.settings))
    }

    /// The open frame shows edits kept for the hand that it did not take, read-only until they land or go.
    pub fn shows_kept(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.kept)
    }

    /// Why the open frame's last write was refused, while none of its later ones is on its way.
    pub fn refused(&self) -> Option<&str> {
        let open = self.open.as_ref()?;
        open.refused.as_deref().filter(|_| !sidecar::pending::waits_as(Path::new(&open.path), open.stamp))
    }

    /// The open frame's original cannot be seen, so no hand moves its settings.
    pub fn inert(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.absent)
    }

    /// Whether a gesture may change the open frame: its original in sight, its sidecar one this version writes and
    /// no gesture's frames being rewritten, or the change would show and never be saved, or land before that gesture.
    pub fn takes_hands(&self) -> bool {
        self.writable() && !self.inert() && !self.rewriting()
    }

    /// Why a gesture refused by `takes_hands` changed nothing, in English for the screen to translate.
    pub fn no_hand_why(&self) -> &'static str {
        if self.inert() {
            oni_i18n::marked("Nothing was changed: the open photo's original cannot be found.")
        } else if !self.writable() {
            oni_i18n::marked("Nothing was changed: the open photo is read-only.")
        } else {
            oni_i18n::marked("Nothing was changed: the photos are still being written.")
        }
    }

    /// A gesture's frames are rewritten or moved off the host's thread: no hand changes the open frame until they land,
    /// so no write is planned on a path the move changes.
    pub fn rewriting(&self) -> bool {
        self.deferring.is_some() || self.moving
    }

    /// Files moving off the host's thread, from the move's start to its landing.
    pub fn set_moving(&mut self, moving: bool) {
        self.moving = moving;
    }

    /// Bumped by every change, from whatever hand.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// `measuredGroups = [:]`: every roll's frames found again on the next ask.
    pub fn forget_measured(&mut self) {
        self.measured.clear();
    }

    /// The library's paths, which a roll's frames are found among: the same paths keep every roll
    /// found, so a lay reads no sidecar; any path come or gone, another folder's, scans them again.
    pub fn set_archive_paths(&mut self, paths: Vec<String>) {
        let held = |p: &[String]| p.iter().cloned().collect::<std::collections::HashSet<String>>();
        if held(&paths) != held(&self.archive.paths) || self.archive.rolls.take().is_some() {
            self.measured.clear();
        }
        self.archive.paths = paths;
    }

    /// `set_archive_paths` with each path's roll as the host's rows cache it, which every roll is then told by, no
    /// sidecar read; a roll moved on any row finds every roll again.
    pub fn set_archive_rows(&mut self, rows: Vec<(String, Option<RollKey>)>) {
        let rolls: std::collections::HashMap<String, Option<RollKey>> = rows.iter().cloned().collect();
        if self.archive.rolls.as_ref() != Some(&rolls) {
            self.measured.clear();
        }
        self.archive.paths = rows.into_iter().map(|(path, _)| path).collect();
        self.archive.rolls = Some(rolls);
    }

    /// The fields moved since the last call: what a view re-reads, and nothing else.
    pub fn take_changes(&mut self) -> FieldSet {
        std::mem::take(&mut self.pending)
    }

    fn mosaic(&self, path: &str) -> bool {
        (self.archive.mosaic)(Path::new(path))
    }

    /// The archive's rule for a mosaic, for a mark run off this thread.
    pub fn mosaic_rule(&self) -> std::sync::Arc<dyn Fn(&Path) -> bool + Send + Sync> {
        self.archive.mosaic.clone()
    }

    pub fn record_disk(&mut self, disk: Disk, label: &str) {
        self.settle_under_way();
        self.history.record_disk(disk, label);
    }

    pub fn record_members(&mut self, members: Members, label: &str) {
        self.settle_under_way();
        self.history.record_members(members, label);
    }

    /// The projects as the last undo or redo found and left them, which its step keeps.
    pub fn walked(&mut self, undone: bool, found: &[oni_library::project::Project], left: &[oni_library::project::Project]) {
        self.history.walked(undone, found, left);
    }
}

/// Re-exported for the host, which records disk and project gestures on the same history.
pub use history::{Disk, Members};

#[cfg(test)]
mod tests;
