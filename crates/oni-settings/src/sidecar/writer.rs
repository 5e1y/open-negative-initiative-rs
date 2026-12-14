//! The sidecar writes posted off the interface thread: one thread a volume writes each original's newest settings in
//! turn and says how it went by message; a volume that does not answer holds only its own queue.

use super::pending;
use crate::Version;
use crate::settings::PipelineSettings;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

mod landing;
pub use landing::land;
pub(crate) use landing::lay;

#[cfg(test)]
mod tests;

/// An original's size and modification date: what tells it from another file at its path, as a card of the same name.
pub type Stamp = (u64, Option<std::time::SystemTime>);

/// The stamp of the file at `original`; none where none can be seen.
pub fn stamp(original: &Path) -> Option<Stamp> {
    let _wait = crate::waits::wait("sidecar::stamp");
    std::fs::metadata(original).ok().map(|m| (m.len(), m.modified().ok()))
}

/// A sidecar's settings to write, taken where they changed and written on the writer's thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub original: PathBuf,
    pub settings: PipelineSettings,
    /// The sidecar keeps its modification date, so the thumbnail key holds.
    pub preserving: bool,
    /// The original its edits were made over: another file at its path never takes them. None stands for any.
    pub stamp: Option<Stamp>,
    /// The versions the photo keeps, whole; none keeps those its sidecar holds or a write not yet on disk carries.
    pub versions: Option<Vec<Version>>,
}

impl Snapshot {
    pub fn new(original: PathBuf, settings: PipelineSettings) -> Snapshot {
        Snapshot { original, settings, preserving: false, stamp: None, versions: None }
    }

    /// This snapshot, the photo keeping `versions`.
    pub fn keeping(self, versions: Vec<Version>) -> Snapshot {
        Snapshot { versions: Some(versions), ..self }
    }

    /// This snapshot, keeping the sidecar's modification date where `preserving`.
    pub fn preserving(self, preserving: bool) -> Snapshot {
        Snapshot { preserving, ..self }
    }

    /// This snapshot, its edits made over the original `stamp` describes.
    pub fn made_over(self, stamp: Option<Stamp>) -> Snapshot {
        Snapshot { stamp, ..self }
    }
}

/// How a snapshot's write went.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Saved,
    /// Nothing written: a photo at rest seeds no sidecar.
    Untouched,
    /// The original cannot be seen.
    Away,
    /// Another file stands at the original's path, as on a disk of the same name: the edits stay kept for theirs.
    Another,
    /// The disk or the sidecar refused it, in its words.
    Refused(String),
}

impl Outcome {
    /// Whether the sidecar holds what the snapshot meant.
    pub fn landed(&self) -> bool {
        matches!(self, Outcome::Saved | Outcome::Untouched)
    }
}

/// A snapshot written or refused, as the writer says it.
#[derive(Debug, Clone)]
pub struct Answer {
    pub snapshot: Snapshot,
    pub outcome: Outcome,
    /// Its edits were kept for the hand, a refused write's, before it.
    pub kept: bool,
}

/// Edits a refused write kept for the hand: the newest write of them, the refusal, and whether a write of them is on its
/// way again.
#[derive(Debug, Clone)]
pub struct Kept {
    pub snapshot: Snapshot,
    pub refusal: Outcome,
    pub waits: bool,
}

/// A volume's write under way: since when, and the originals whose writes it holds, the one laid first.
#[derive(Debug, Clone, PartialEq)]
pub struct Stall {
    /// The volume as the writer was told it, `None` for the boot disk.
    pub volume: Option<String>,
    pub since: Instant,
    pub originals: Vec<PathBuf>,
}

/// What lays a snapshot on disk: `land`, or a check's stand-in for a disk.
pub type Disk = dyn Fn(&Snapshot) -> Outcome + Send + Sync;

/// The writers of every volume, each started as its first write comes.
#[derive(Clone)]
pub struct Writer {
    inner: Arc<Inner>,
}

struct Inner {
    /// Its own among the writers of the process, whose kept edits are its own.
    id: u64,
    volumes: Mutex<HashMap<Option<String>, Arc<Volume>>>,
    /// The volume an original lies on, read from its path alone; `None` for the boot disk.
    volume_of: Box<dyn Fn(&Path) -> Option<String> + Send + Sync>,
    disk: Arc<Disk>,
    answers: Mutex<Vec<Answer>>,
    /// Called on a writer's thread once an answer waits.
    wake: Box<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct Queue {
    originals: VecDeque<PathBuf>,
    /// Each write being laid, on the volume's thread or a gesture's, and when it began.
    laying: Vec<(Instant, PathBuf)>,
}

impl Queue {
    /// Whether its writes wait or run, but for those under way for `silent`: that disk does not answer.
    fn busy(&self, silent: Duration) -> bool {
        (self.laying.is_empty() && !self.originals.is_empty()) || self.laying.iter().any(|(t, _)| t.elapsed() < silent)
    }
}

struct Volume {
    name: Option<String>,
    queue: Mutex<Queue>,
    moved: Condvar,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Writer {
    /// Writers each laying their volume's sidecars with `land`; `wake` is called once an answer waits.
    pub fn new(volume_of: impl Fn(&Path) -> Option<String> + Send + Sync + 'static, wake: impl Fn() + Send + Sync + 'static) -> Writer {
        Writer::on(Arc::new(land), volume_of, wake)
    }

    /// `new`, each snapshot laid by `disk`.
    pub fn on(disk: Arc<Disk>, volume_of: impl Fn(&Path) -> Option<String> + Send + Sync + 'static, wake: impl Fn() + Send + Sync + 'static) -> Writer {
        static WRITERS: AtomicU64 = AtomicU64::new(0);
        let id = WRITERS.fetch_add(1, Ordering::Relaxed);
        let inner = Inner { id, volumes: Mutex::default(), volume_of: Box::new(volume_of), disk, answers: Mutex::default(), wake: Box::new(wake) };
        Writer { inner: Arc::new(inner) }
    }

    /// `snapshot` handed to its volume's writer in place of its sidecar's write not yet on disk: the newest wins.
    pub fn post(&self, snapshot: Snapshot) {
        let original = snapshot.original.clone();
        pending::offer(snapshot, self.inner.id);
        queued(&self.inner, original);
    }

    /// `original`'s write posted, laid on this thread unless another lays it, and returns once it ended: a gesture's
    /// thread lays its sidecars side by side, each counted as it ends, with the answers of the volume's writer.
    pub fn land_here(&self, original: &Path) {
        let volume = volume(&self.inner, original);
        let since = landing::laying(&volume, original.to_path_buf());
        if landing::landed_one(&self.inner, &volume, original, since).is_none() {
            pending::settle(&[original]);
        }
    }

    /// The answers come since the last call, oldest first.
    pub fn answers(&self) -> Vec<Answer> {
        std::mem::take(&mut *lock(&self.inner.answers))
    }

    /// Returns once no write of `originals` waits, its answer then among `answers`.
    pub fn settle(&self, originals: &[&Path]) {
        pending::settle(originals);
    }

    fn volumes(&self) -> Vec<Arc<Volume>> {
        lock(&self.inner.volumes).values().cloned().collect()
    }

    /// Whether a volume's writes wait or run, but for one whose write has run for `silent`: that disk does not answer.
    pub fn busy(&self, silent: Duration) -> bool {
        self.volumes().iter().any(|v| lock(&v.queue).busy(silent))
    }

    /// Returns once no write waits or runs but on a volume whose write has run for `silent`: that disk does not answer.
    pub fn drain(&self, silent: Duration) {
        let _wait = crate::waits::wait("sidecar::drain");
        loop {
            let beat = pending::beat();
            if !self.busy(silent) {
                return;
            }
            // Until the next write under way turns silent, unless a write ends first.
            let now = Instant::now();
            let due = self.volumes().iter().filter_map(|v| lock(&v.queue).laying.iter().filter_map(|(t, _)| t.checked_add(silent)).filter(|d| *d > now).min()).min();
            pending::wait_beat(beat, due);
        }
    }

    /// Each volume's write under way, as long as it lasts, with the writes waiting behind it.
    pub fn under_way(&self) -> Vec<Stall> {
        let stall = |v: &Arc<Volume>| {
            let queue = lock(&v.queue);
            let since = queue.laying.iter().map(|(t, _)| *t).min()?;
            let originals = queue.laying.iter().map(|(_, o)| o.clone()).chain(queue.originals.iter().cloned()).collect();
            Some(Stall { volume: v.name.clone(), since, originals })
        };
        self.volumes().iter().filter_map(stall).collect()
    }

    /// The edits its refused writes kept for the hand, oldest first.
    pub fn kept(&self) -> Vec<Kept> {
        pending::kept(self.inner.id).into_iter().map(|(snapshot, refusal, waits)| Kept { snapshot, refusal, waits }).collect()
    }

    /// The kept edits of the file `made_over` describes at `original` written again.
    pub fn retry(&self, original: &Path, made_over: Option<Stamp>) {
        if pending::retry(original, made_over) {
            queued(&self.inner, original.to_path_buf());
        }
    }

    /// The write not yet on disk of the file `made_over` describes at `original` dropped at the hand's word, kept edits and
    /// a write waiting alike. A write its disk already holds in a call it has not answered lands still.
    pub fn discard(&self, original: &Path, made_over: Option<Stamp>) {
        pending::discard(original, made_over);
    }

    /// Every write not yet on disk goes where `moved` takes its original: the files are the same.
    pub fn follow(&self, moved: &dyn Fn(&Path) -> Option<PathBuf>) {
        for original in pending::follow(moved) {
            queued(&self.inner, original);
        }
    }
}

/// `original`'s write handed to its volume's writer, once.
fn queued(inner: &Arc<Inner>, original: PathBuf) {
    let volume = volume(inner, &original);
    let mut queue = lock(&volume.queue);
    if !queue.originals.contains(&original) {
        queue.originals.push_back(original);
    }
    drop(queue);
    volume.moved.notify_all();
}

/// The volume `original` lies on, its writer started as its first write comes.
fn volume(inner: &Arc<Inner>, original: &Path) -> Arc<Volume> {
    let name = (inner.volume_of)(original);
    let mut volumes = lock(&inner.volumes);
    if let Some(v) = volumes.get(&name) {
        return v.clone();
    }
    let volume = Arc::new(Volume { name: name.clone(), queue: Mutex::default(), moved: Condvar::new() });
    let (inner, serving) = (inner.clone(), volume.clone());
    // Named for no disk: a thread's name reaches crash reports and samples.
    let spawned = std::thread::Builder::new().name("sidecar writes".into()).spawn(move || landing::serve(&inner, &serving));
    if spawned.is_ok() {
        volumes.insert(name, volume.clone());
    }
    volume
}
