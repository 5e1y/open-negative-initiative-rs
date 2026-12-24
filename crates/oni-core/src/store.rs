//! The open frames' settings, the one place a gesture writes them: one photo, or several open together, each step laid
//! on every one alike. A notch reports the fields it moved; the sidecars stay the truth, written through `oni-settings`.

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
pub use frames::Joined;
pub use several::{Reach, joining};
use deferred::Finish;
mod undo;
mod paste;
mod several;
mod oni_trash;
mod frames;
mod step;

use writes::{Written, gather};
pub use writes::Writing;

pub use opening::{Read, UNSEEN, Unsaved};
pub use oni_library::roll_folder::{Walk, Walked};
pub use oni_trash::mark_run;

pub mod roll;

type Settings = BTreeMap<String, PipelineSettings>;

/// The host's view of the library: every frame's path, and which decode through the RAW mosaic,
/// which the host reads off the bytes.
pub struct Archive {
    pub paths: Vec<String>,
    /// Shared, so a mark run off the host's thread reads the same rule.
    pub mosaic: std::sync::Arc<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl Archive {
    pub fn new(paths: Vec<String>, mosaic: impl Fn(&Path) -> bool + Send + Sync + 'static) -> Archive {
        Archive { paths, mosaic: std::sync::Arc::new(mosaic) }
    }

    /// The frames among the paths standing on roll `key`.
    pub fn members(&self, key: &RollKey) -> std::collections::HashSet<String> {
        roll_membership::members(key, &self.paths)
    }

    /// The reference `path` stands on, off its sidecar.
    pub fn reference(&self, path: &str) -> Option<oni_settings::Id> {
        roll_membership::reference(path)
    }
}

/// What one command did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Applied {
    /// The fields it moved, on any frame open.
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

/// What a frame opened on.
struct Open {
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

/// A photo open, alone or with others: what it opened on, its settings as its last step left them, where its next step
/// starts, and as they show, the step under way laid.
struct Frame {
    path: String,
    open: Open,
    recorded: PipelineSettings,
    live: PipelineSettings,
}

impl Frame {
    /// Whether a step reaches it: its original in sight and its sidecar one this version writes.
    fn takes(&self) -> bool {
        self.open.writable && !self.open.absent
    }
}

pub struct EditorStore {
    /// The photos open, in the order the host gave, each step laid on every one alike; one for a photo alone.
    frames: Vec<Frame>,
    /// The step under way, as each frame takes it from its own recorded settings.
    took: Vec<step::Took>,
    /// The settings shown with no photo open.
    blank: PipelineSettings,
    /// The session's one undo history, every frame's steps, in the gallery as in the editor.
    history: History,
    archive: Archive,
    pub board: Board,
    held: bool,
    /// What no undo takes a photo back from, once a step brought it there (`never_undone_past`).
    floor: Option<fn(&PipelineSettings) -> bool>,
    /// A hand edit of a Roll Settings field waiting for its step, to write the roll with it.
    roll_touched: bool,
    /// A look laid on the open frame waiting for its step, to lay it on the rest of the roll.
    /// A gesture's frames being rewritten off the host's thread, what it lands with: no hand moves the store meanwhile.
    deferring: Option<deferred::Landing>,
    /// Whether the host runs the gesture under way's rewrite off its thread, and the one it parked for it.
    defers: bool,
    /// Whether each frame keeps its gains and its windows its own: a hand's step then shares neither with its roll.
    own_channels: bool,
    parked: Option<Deferred>,
    /// The reads of frames to open together asked and answered.
    joins: frames::Joins,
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
            frames: Vec::new(),
            took: Vec::new(),
            blank: PipelineSettings::default(),
            history: History::default(),
            archive,
            board: Board::default(),
            held: false,
            floor: None,
            roll_touched: false,
            deferring: None,
            defers: false,
            own_channels: false,
            parked: None,
            joins: frames::Joins::default(),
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

    /// Shim: the panel's frame's settings (`reference`), shown until the panel shows the selection's mixed values.
    pub fn settings(&self) -> &PipelineSettings {
        self.reference().map_or(&self.blank, |f| &f.live)
    }

    /// Shim: the panel's frame's path.
    pub fn path(&self) -> Option<&str> {
        self.reference().map(|f| f.path.as_str())
    }

    /// The photos open, in the order the host gave.
    pub fn paths(&self) -> Vec<String> {
        self.frames.iter().map(|f| f.path.clone()).collect()
    }

    /// Whether more than one photo is open.
    pub fn several(&self) -> bool {
        self.frames.len() > 1
    }

    /// An open photo's settings as they show.
    pub fn live(&self, path: &str) -> Option<&PipelineSettings> {
        self.frame(path).map(|f| &f.live)
    }

    /// Every open photo with its settings as they show, in the order the host gave.
    pub fn frames_live(&self) -> Vec<(String, PipelineSettings)> {
        self.frames.iter().map(|f| (f.path.clone(), f.live.clone())).collect()
    }

    /// Every open photo's settings as they show, what a control reads over them; the blank settings while none is open.
    pub fn lives(&self) -> Vec<&PipelineSettings> {
        match self.frames.is_empty() {
            true => vec![&self.blank],
            false => self.frames.iter().map(|f| &f.live).collect(),
        }
    }

    fn frame(&self, path: &str) -> Option<&Frame> {
        self.frames.iter().find(|f| f.path == path)
    }

    /// The frame the panel shows and a structured edit is read off: the first open that takes writes, else the first.
    fn reference(&self) -> Option<&Frame> {
        self.frames.iter().find(|f| f.takes()).or(self.frames.first())
    }

    fn is_open(&self, path: &str) -> bool {
        self.frame(path).is_some()
    }

    /// Whether an open photo's sidecar takes a write.
    pub fn writable(&self) -> bool {
        self.frames.iter().any(|f| f.open.writable)
    }

    /// Shim: the versions the panel's photo keeps, oldest first.
    pub fn versions(&self) -> &[oni_settings::Version] {
        self.reference().map_or(&[], |f| &f.open.versions)
    }

    /// Shim: the panel's photo's versions as the hand left them, written with its settings as they stand over the
    /// original it opened on (`posting::post_versions`); a photo read-only keeps its own.
    pub fn set_versions(&mut self, versions: Vec<oni_settings::Version>) {
        if self.reference().is_some_and(Frame::takes) {
            self.post_versions(versions);
        }
    }

    /// Every open frame's settings are those its sidecar holds, written since or read as it opened.
    pub fn kept(&self) -> bool {
        !self.frames.is_empty() && self.frames.iter().all(|f| f.open.writable && f.open.persisted.as_ref() == Some(&f.live))
    }

    /// Why an open frame's last write was refused, while none of its later ones is on its way.
    pub fn refused(&self) -> Option<&str> {
        let waits = |f: &Frame| sidecar::pending::waits_as(Path::new(&f.path), f.open.stamp);
        self.frames.iter().find_map(|f| f.open.refused.as_deref().filter(|_| !waits(f)))
    }

    /// No open frame's original can be seen, so no hand moves their settings.
    pub fn inert(&self) -> bool {
        !self.frames.is_empty() && self.frames.iter().all(|f| f.open.absent)
    }

    /// Whether a gesture may change an open frame: its original in sight, its sidecar one this version writes and no
    /// gesture's frames being rewritten, or the change would show and never be saved, or land before that gesture.
    pub fn takes_hands(&self) -> bool {
        self.frames.iter().any(Frame::takes) && !self.rewriting()
    }

    /// Why a gesture refused by `takes_hands` changed nothing, in English for the screen to translate.
    pub fn no_hand_why(&self) -> &'static str {
        if self.inert() {
            oni_i18n::marked("Nothing was changed: the open photo's original cannot be found.")
        } else if !self.frames.iter().any(Frame::takes) {
            oni_i18n::marked("Nothing was changed: the open photo is read-only.")
        } else {
            oni_i18n::marked("Nothing was changed: the photos are still being written.")
        }
    }

    /// A gesture's frames are rewritten off the host's thread: no hand changes the open frame until they land.
    pub fn rewriting(&self) -> bool {
        self.deferring.is_some()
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
        if held(&paths) != held(&self.archive.paths) {
            self.measured.clear();
        }
        self.archive.paths = paths;
    }

    /// `photos`, none listed yet, listed after the archive's, as a roll read joins them.
    pub fn extend_archive_paths(&mut self, photos: &[String]) {
        if !photos.is_empty() {
            self.measured.clear();
        }
        self.archive.paths.extend_from_slice(photos);
    }

    /// The fields moved since the last call: what a view re-reads, and nothing else.
    #[cfg(test)]
    pub(crate) fn take_changes(&mut self) -> FieldSet {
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
