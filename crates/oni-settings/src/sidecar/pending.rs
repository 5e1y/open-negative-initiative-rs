//! Each original's one write of this run not yet on disk, its newest: posted and waiting for its writer, or refused and
//! kept for the hand; every read of the original serves it.

use super::writer::{Outcome, Snapshot, Stamp, stamp};
use crate::settings::PipelineSettings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// An original's write not yet on disk: a newer one takes its place, carrying every edit it held, as settings are whole.
struct Slot {
    snapshot: Snapshot,
    /// The writer it was handed to, among whose kept edits it counts.
    by: u64,
    /// Its writer has it, or will.
    waits: bool,
    /// A thread is laying it: no other takes it meanwhile.
    flight: bool,
    /// A newer write came while it was laid: it is laid again once that ends.
    again: bool,
    /// The refusal that keeps its edits for the hand, until a write of them lands.
    refusal: Option<Outcome>,
    /// When its edits were first posted, so the kept ones are listed oldest first.
    since: Instant,
}

/// Keyed by the path as the app holds it, which the library resolved at its door (`paths::canonical`), the volume's
/// writer chosen by it; a path holds one slot an original, told apart by its stamp, as two cards of the same name hold.
static SLOTS: LazyLock<Mutex<HashMap<PathBuf, Vec<Slot>>>> = LazyLock::new(Mutex::default);
static MOVED: Condvar = Condvar::new();

/// Moves on at every write that ends: what a wait on the disks reads to tell one that answers.
static BEAT: AtomicU64 = AtomicU64::new(0);

fn slots() -> MutexGuard<'static, HashMap<PathBuf, Vec<Slot>>> {
    SLOTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `slot` writes over the file `now` describes: one made over no file stands for any.
fn over(slot: &Slot, now: Option<Stamp>) -> bool {
    slot.snapshot.stamp.is_none() || slot.snapshot.stamp == now
}

/// `snapshot` handed to writer `by` in place of its original's write not yet on disk, which it replaces whole: the newest
/// settings win, kept edits included, as they were read with them, and the versions it names none of stay the replaced
/// one's. Another file's at the same path stays beside it.
pub(crate) fn offer(snapshot: Snapshot, by: u64) {
    let mut s = slots();
    seen(&snapshot);
    let at = s.entry(snapshot.original.clone()).or_default();
    match at.iter_mut().find(|w| w.snapshot.stamp == snapshot.stamp) {
        Some(w) => {
            let preserving = snapshot.preserving && w.snapshot.preserving;
            let versions = snapshot.versions.or_else(|| w.snapshot.versions.take());
            let snapshot = Snapshot { preserving, versions, ..snapshot };
            *w = Slot { snapshot, by, waits: true, flight: w.flight, again: w.flight, refusal: None, since: w.since };
        }
        None => at.push(Slot { snapshot, by, waits: true, flight: false, again: false, refusal: None, since: Instant::now() }),
    }
}

/// The settings the write not yet on disk of the file at `original` lays, waiting or kept: what every read of its sidecar
/// gives meanwhile. The file is looked at only where a write waits for its path, and outside the lock.
pub fn served(original: &Path) -> Option<PipelineSettings> {
    waiting(original).map(|w| w.settings)
}

/// `served` for the file `now` describes.
pub fn served_as(original: &Path, now: Option<Stamp>) -> Option<PipelineSettings> {
    waiting_as(original, now).map(|w| w.settings)
}

/// The write not yet on disk of the file at `original`, waiting or kept, whole: its settings and the versions it carries.
pub(crate) fn waiting(original: &Path) -> Option<Snapshot> {
    if !slots().contains_key(original) {
        return None;
    }
    waiting_as(original, stamp(original))
}

/// `waiting` for the file `now` describes.
pub(crate) fn waiting_as(original: &Path, now: Option<Stamp>) -> Option<Snapshot> {
    slots().get(original)?.iter().rev().find(|w| over(w, now)).map(|w| w.snapshot.clone())
}

/// The writes of an original's sidecar since the watch began, the newest a file: a read made on another thread lays them
/// as it lands, as a write landed meanwhile has left its slot.
#[derive(Debug)]
pub struct Watch(u64);

struct Watched {
    id: u64,
    original: PathBuf,
    posted: Vec<Snapshot>,
}

static WATCHED: Mutex<Vec<Watched>> = Mutex::new(Vec::new());
static WATCHES: AtomicU64 = AtomicU64::new(0);

fn watched() -> MutexGuard<'static, Vec<Watched>> {
    WATCHED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `snapshot` kept by every watch of its original as the newest write of its file, posted or made on the spot, with the
/// versions of the one it follows where it names none.
fn seen(snapshot: &Snapshot) {
    for w in watched().iter_mut().filter(|w| w.original == snapshot.original) {
        let before = w.posted.iter().position(|p| p.stamp == snapshot.stamp).map(|at| w.posted.remove(at));
        let versions = snapshot.versions.clone().or_else(|| before.and_then(|b| b.versions));
        w.posted.push(Snapshot { versions, ..snapshot.clone() });
    }
}

/// Watches the writes of `original`'s sidecar from now until the watch is dropped.
pub fn watch(original: &Path) -> Watch {
    let id = WATCHES.fetch_add(1, Ordering::Relaxed);
    watched().push(Watched { id, original: original.to_path_buf(), posted: Vec::new() });
    Watch(id)
}

impl Watch {
    /// The newest write since the watch began over the file `now` describes.
    pub fn posted(&self, now: Option<Stamp>) -> Option<Snapshot> {
        let watched = watched();
        let posted = &watched.iter().find(|w| w.id == self.0)?.posted;
        posted.iter().rev().find(|p| p.stamp.is_none() || p.stamp == now).cloned()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        watched().retain(|w| w.id != self.0);
    }
}

/// A sidecar's bytes holding the settings `served` gives: what a reader of the settings alone reads in place of the file's.
pub fn encoded(original: &Path) -> Option<Vec<u8>> {
    crate::document::encode(&crate::document::Document::of(served(original)?)).ok()
}

/// Whether a write of a file at `original` is on its way to its disk.
pub fn waits(original: &Path) -> bool {
    slots().get(original).is_some_and(|at| at.iter().any(|w| w.waits))
}

/// Whether a write of the file `made_over` describes at `original` is on its way to its disk.
pub fn waits_as(original: &Path, made_over: Option<Stamp>) -> bool {
    slots().get(original).is_some_and(|at| at.iter().any(|w| w.waits && w.snapshot.stamp == made_over))
}

/// A write of `original` waiting, taken by one thread, and whether its edits were kept for the hand; none while every
/// write of it waiting is laid by another thread.
pub(crate) fn take(original: &Path) -> Option<(Snapshot, bool)> {
    let mut s = slots();
    let slot = s.get_mut(original)?.iter_mut().find(|w| w.waits && !w.flight)?;
    (slot.flight, slot.again) = (true, false);
    Some((slot.snapshot.clone(), slot.refusal.is_some()))
}

/// How many writes have ended in this run.
pub fn beat() -> u64 {
    BEAT.load(Ordering::Relaxed)
}

/// The write of `original` made over `made_over` laid with `outcome`: landed it is done, refused its edits wait for the
/// hand; whether a write of the path waits to be laid after it, none where the hand dropped it or a move took it.
pub(crate) fn ended(original: &Path, made_over: Option<Stamp>, outcome: &Outcome) -> Option<bool> {
    let mut s = slots();
    let at = s.get_mut(original)?;
    let i = at.iter().position(|w| w.flight && w.snapshot.stamp == made_over)?;
    let slot = &mut at[i];
    if slot.again {
        (slot.flight, slot.again) = (false, false);
    } else if outcome.landed() {
        at.remove(i);
    } else {
        (slot.waits, slot.flight, slot.refusal) = (false, false, Some(outcome.clone()));
    }
    let more = at.iter().any(|w| w.waits && !w.flight);
    if at.is_empty() {
        s.remove(original);
    }
    Some(more)
}

/// A write's end told to every wait on the disks, once its writer counts it ended.
pub(crate) fn rang() {
    let s = slots();
    // Moved on under the lock, so a wait that read it there misses no end.
    BEAT.fetch_add(1, Ordering::Relaxed);
    drop(s);
    MOVED.notify_all();
}

/// Returns once a write ended since `beat` was read, or at `until`.
pub(crate) fn wait_beat(beat: u64, until: Option<Instant>) {
    let mut s = slots();
    while BEAT.load(Ordering::Relaxed) == beat {
        match until.map(|u| u.saturating_duration_since(Instant::now())) {
            Some(left) if left.is_zero() => return,
            Some(left) => s = MOVED.wait_timeout(s, left).unwrap_or_else(PoisonError::into_inner).0,
            None => s = MOVED.wait(s).unwrap_or_else(PoisonError::into_inner),
        }
    }
}

/// The kept edits of the file now at `snapshot`'s original gone, as a write made on the spot carrying them landed.
pub(crate) fn written(snapshot: &Snapshot) {
    seen(snapshot);
    let original = snapshot.original.as_path();
    if !slots().contains_key(original) {
        return;
    }
    let now = stamp(original);
    let mut s = slots();
    let Some(at) = s.get_mut(original) else { return };
    at.retain(|w| w.waits || !over(w, now));
    if at.is_empty() {
        s.remove(original);
    }
}

/// Edits kept for the hand by writer `by`, oldest first: each the newest write of them, the refusal that keeps them, and
/// whether a write of them is on its way again.
pub(crate) fn kept(by: u64) -> Vec<(Snapshot, Outcome, bool)> {
    let s = slots();
    let mut kept: Vec<_> = s.values().flatten().filter(|w| w.by == by).filter_map(|w| Some((w.since, w.snapshot.clone(), w.refusal.clone()?, w.waits))).collect();
    kept.sort_by_key(|(since, ..)| *since);
    kept.into_iter().map(|(_, snapshot, refusal, waits)| (snapshot, refusal, waits)).collect()
}

/// The kept edits of the file `made_over` describes at `original` handed to their writer again; whether there were some,
/// now waiting.
pub(crate) fn retry(original: &Path, made_over: Option<Stamp>) -> bool {
    let mut s = slots();
    let kept = s.get_mut(original).and_then(|at| at.iter_mut().find(|w| !w.waits && w.refusal.is_some() && w.snapshot.stamp == made_over));
    kept.map(|slot| slot.waits = true).is_some()
}

/// The write not yet on disk of the file `made_over` describes at `original` dropped at the hand's word, kept edits and
/// a write waiting alike; one its disk already holds in a call it has not answered lands still. Whether there was one.
pub(crate) fn discard(original: &Path, made_over: Option<Stamp>) -> bool {
    let mut s = slots();
    let Some(at) = s.get_mut(original) else { return false };
    let had = at.len();
    at.retain(|w| w.snapshot.stamp != made_over);
    for w in watched().iter_mut().filter(|w| w.original == original) {
        w.posted.retain(|p| p.stamp != made_over);
    }
    let dropped = at.len() < had;
    if at.is_empty() {
        s.remove(original);
    }
    drop(s);
    MOVED.notify_all();
    dropped
}

/// Each write not yet on disk goes where `moved` takes its original, the same file, beside any kept there for another;
/// the originals whose write then waits for a writer. One laid while it moved is laid again where it went.
pub(crate) fn follow(moved: &dyn Fn(&Path) -> Option<PathBuf>) -> Vec<PathBuf> {
    let mut s = slots();
    let lifted: Vec<_> = s.keys().filter_map(|from| Some((from.clone(), moved(from)?))).collect();
    let lifted: Vec<_> = lifted.into_iter().filter_map(|(from, to)| Some((s.remove(&from)?, to))).collect();
    let mut waiting = Vec::new();
    for (at, to) in lifted {
        for mut slot in at {
            slot.snapshot.original = to.clone();
            // Refused as away while its file moved, it is seen again where the move took it.
            slot.waits |= slot.flight || slot.refusal == Some(Outcome::Away);
            (slot.flight, slot.again) = (false, false);
            if slot.waits && !waiting.contains(&to) {
                waiting.push(to.clone());
            }
            s.entry(to.clone()).or_default().push(slot);
        }
    }
    drop(s);
    MOVED.notify_all();
    waiting
}

/// Returns once no write of `originals` is on its way: a write of their sidecars made after it lies over the posted one.
pub fn settle(originals: &[&Path]) {
    let _wait = crate::waits::wait("sidecar::settle");
    let mut s = slots();
    while originals.iter().any(|o| s.get(*o).is_some_and(|at| at.iter().any(|w| w.waits))) {
        s = MOVED.wait(s).unwrap_or_else(PoisonError::into_inner);
    }
}

/// Returns once no write is on its way for a sidecar under `folders`: their files may then move.
pub fn settle_under(folders: &[&Path]) {
    let _wait = crate::waits::wait("sidecar::settle");
    let mut s = slots();
    while s.iter().any(|(p, at)| at.iter().any(|w| w.waits) && folders.iter().any(|f| p.starts_with(f))) {
        s = MOVED.wait(s).unwrap_or_else(PoisonError::into_inner);
    }
}
