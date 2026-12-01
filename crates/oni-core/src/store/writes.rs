//! The sidecars a gesture writes beside the open frame: each read, laid and written side by side.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a gesture wrote: each frame's settings before it, and after.
pub(super) type Written = (Settings, Settings);

/// `part` laid into `step`: a frame written twice keeps its first before and takes its last after.
pub(super) fn gather(step: &mut Written, part: Written) {
    for (path, was) in part.0 {
        step.0.entry(path).or_insert(was);
    }
    step.1.extend(part.1);
}

impl EditorStore {
    /// Reads each frame's sidecar, lays `transform` and writes what moved; a sidecar from a newer
    /// version is left alone. The before and after of every frame written.
    pub(super) fn modify(
        &mut self,
        paths: &[String],
        transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings>,
    ) -> Written {
        self.modify_with(paths, false, transform)
    }

    /// `modify`, keeping each sidecar's modification date when `preserving` so the thumbnail key holds.
    pub(super) fn modify_with(
        &mut self,
        paths: &[String],
        preserving: bool,
        transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings>,
    ) -> Written {
        let paths = once_each(paths);
        let done = rewrite(&paths, &*self.mosaic_rule(), preserving, false, &transform, &AtomicUsize::new(0));
        self.rewritten(done)
    }

    /// A rewrite's outcome laid on the store: its refusal said, the rolls a frame left or joined found again.
    fn rewritten(&mut self, done: Rewritten) -> Written {
        if let Some(failure) = done.failure {
            self.failure = Some(failure);
        }
        if done.gone > 0 {
            self.failure = Some(refusal::left_out(done.gone));
        }
        let (before, after) = done.written;
        let moved: Vec<RollKey> = before
            .iter()
            .filter_map(|(p, was)| Some((RollKey::of(p, was), RollKey::of(p, after.get(p)?))))
            .filter(|(then, now)| then != now)
            .flat_map(|(then, now)| [then, now])
            .flatten()
            .collect();
        moved.iter().for_each(|k| _ = self.measured.remove(k));
        self.shown_together(&after);
        (before, after)
    }

    /// A gesture's frames on disk laid off the host's thread: the open frame's part laid in memory and kept here,
    /// the others rewritten by `Deferred::run`, the whole one step once `land_rewrite` lays it. No hand moves the
    /// store meanwhile, or its step would land before the gesture's.
    pub(super) fn deferred(
        &mut self,
        open: Written,
        others: &[String],
        label: Option<Label>,
        targets: Vec<String>,
        transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings> + Send + Sync + 'static,
    ) -> Deferred {
        let paths = once_each(others);
        self.deferring = Some(Landing { open, label, targets, marker: None });
        Deferred { paths, mosaic: self.mosaic_rule(), candidates: false, transform: Box::new(transform), done: Arc::default() }
    }

    /// `deferred` run here when the host runs no rewrite off its thread or there is nothing to rewrite, else parked
    /// for the host to run; the frames it changed so far.
    pub(super) fn launched(&mut self, deferred: Deferred) -> usize {
        if self.defers && !deferred.paths.is_empty() {
            self.parked = Some(deferred);
            return 0;
        }
        let done = deferred.run();
        self.land_rewrite(done).0
    }

    /// Whether the host runs the next gestures' rewrites of frames on disk off its thread, each parked for `parked`:
    /// only around a gesture whose caller lands it, as every other caller reads the frames written on return.
    pub fn defer_rewrites(&mut self, on: bool) {
        self.defers = on;
    }

    /// The rewrite the last gesture parked, for the host to run and land.
    pub fn parked(&mut self) -> Option<Deferred> {
        self.parked.take()
    }

    /// A deferred gesture's rewrite back from its run: its one step recorded, an undo's or a redo's moving none; the
    /// frames it changed among its targets where it names them, and every frame it reached, changed or not.
    pub fn land_rewrite(&mut self, done: Rewritten) -> (usize, Vec<String>) {
        let Some(landing) = self.deferring.take() else { return (0, Vec::new()) };
        let mut reached: BTreeSet<String> = landing.open.0.keys().cloned().collect();
        reached.extend(done.reached.iter().cloned());
        let mut step = landing.open;
        gather(&mut step, self.rewritten(done));
        let count = if landing.targets.is_empty() { step.0.len() } else { step.0.keys().filter(|p| landing.targets.contains(p)).count() };
        if let Some(label) = landing.label {
            self.history.record_marked(&step.0, &step.1, &label(count), landing.marker);
        }
        (count, reached.into_iter().collect())
    }

    /// A deferred gesture whose rewrite never ran or never ended: hands free again, what it laid already, the open
    /// frame and the frames together, recorded as its step so Undo still reaches it.
    pub fn abandoned(&mut self) {
        let Some(landing) = self.deferring.take() else { return };
        if let Some(label) = landing.label.filter(|_| !landing.open.0.is_empty() || landing.marker.is_some()) {
            let count = landing.open.0.len();
            self.history.record_marked(&landing.open.0, &landing.open.1, &label(count), landing.marker);
        }
    }

    /// The roll's marker the deferred gesture wrote in its folder, recorded in its one step.
    pub(super) fn deferring_marked(&mut self, marker: Option<Marker>) {
        if let Some(landing) = self.deferring.as_mut() {
            landing.marker = marker;
        }
    }

    /// Whether a gesture's frames are being rewritten off the host's thread.
    pub fn deferring(&self) -> bool {
        self.deferring.is_some()
    }

    /// Sidecars just written, kept for the frames together: one that moved changes what the editor shows.
    pub(super) fn shown_together(&mut self, written: &Settings) {
        if self.together.landed(written) {
            self.revision += 1;
        }
    }
}

/// A step's name from the number of frames it changed.
pub(super) type Label = Box<dyn Fn(usize) -> String + Send>;

/// A gesture's rewrite of frames on disk, planned on the store and run on any thread.
pub struct Deferred {
    paths: Vec<String>,
    /// Whether a frame's original is a mosaic, read off its bytes where the rewrite runs, never on the host's thread.
    mosaic: Arc<dyn Fn(&Path) -> bool + Send + Sync>,
    /// Frames the gesture may not reach, its transform choosing: one unreadable is passed over unsaid.
    candidates: bool,
    transform: Box<dyn Fn(&str, &PipelineSettings) -> Option<PipelineSettings> + Send + Sync>,
    done: Arc<AtomicUsize>,
}

/// What a deferred gesture keeps on the store until its rewrite lands: the open frame's part, its step's name, the
/// frames it counts.
pub(super) struct Landing {
    open: Written,
    label: Option<Label>,
    targets: Vec<String>,
    marker: Option<Marker>,
}

impl Deferred {
    /// The frames it rewrites, and how many are done, read as it runs.
    pub fn progress(&self) -> (Arc<AtomicUsize>, usize) {
        (self.done.clone(), self.paths.len())
    }

    /// Each frame's sidecar read, the gesture laid and what moved written, a few threads at once.
    pub fn run(self) -> Rewritten {
        rewrite(&self.paths, &*self.mosaic, false, self.candidates, &*self.transform, &self.done)
    }

    /// The frames offered as candidates, each taken or left by the transform: one unreadable is passed over unsaid.
    pub(super) fn candidates(mut self) -> Deferred {
        self.candidates = true;
        self
    }
}

/// What a rewrite did: each frame's settings before and after, the frames whose original was gone, its refusal.
pub struct Rewritten {
    written: Written,
    reached: Vec<String>,
    gone: usize,
    failure: Option<String>,
}

/// Each of `paths`' sidecars read, `transform` laid and what moved written, `done` counting each frame finished; a
/// sidecar from a newer version is left alone, a missing original reads as no photo, never as a fresh one.
fn rewrite(
    paths: &[String],
    mosaic: &(dyn Fn(&Path) -> bool + Sync),
    preserving: bool,
    candidates: bool,
    transform: &dyn Fn(&str, &PipelineSettings) -> Option<PipelineSettings>,
    done: &AtomicUsize,
) -> Rewritten {
    let loaded = in_parallel(paths, |_, path| {
        let path = Path::new(path);
        sidecar::original_present(path).and_then(|()| sidecar::read(path, mosaic(path)))
    });
    let (mut gone, mut failure) = (0, None);
    let (mut writes, mut reached) = (Vec::new(), Vec::new());
    for (path, loaded) in paths.iter().zip(loaded) {
        let loaded = match loaded {
            Ok(loaded) if loaded.writable => loaded,
            Ok(_) => {
                done.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            Err(e) => {
                match e {
                    _ if candidates => {}
                    sidecar::Error::Unreachable => gone += 1,
                    e => failure = Some(refusal::said(&e)),
                }
                done.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        let next = transform(path, &loaded.settings);
        if next.is_some() {
            reached.push(path.clone());
        }
        match next.filter(|next| *next != loaded.settings) {
            Some(next) => writes.push((path.clone(), loaded.settings, next)),
            None => _ = done.fetch_add(1, Ordering::Relaxed),
        }
    }
    let options = WriteOptions { preserving_revision: preserving, ..WriteOptions::default() };
    let written = in_parallel(&writes, |_, (path, _, next)| {
        let written = sidecar::write(next, Path::new(path), options.clone());
        done.fetch_add(1, Ordering::Relaxed);
        written
    });
    let (mut before, mut after) = (Settings::new(), Settings::new());
    for ((path, was, next), result) in writes.into_iter().zip(written) {
        match result {
            Ok(()) => {
                before.insert(path.clone(), was);
                after.insert(path, next);
            }
            Err(sidecar::Error::Unreachable) => gone += 1,
            Err(e) => failure = Some(refusal::said(&e)),
        }
    }
    Rewritten { written: (before, after), reached, gone, failure }
}

/// `work` on each item, a few threads at once, the results in the items' order: a roll's sidecars
/// read and written side by side, each file its own, as Swift's batch moves them off the main thread.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    const THREADS: usize = 8;
    if items.len() < 2 {
        return items.iter().enumerate().map(|(i, t)| work(i, t)).collect();
    }
    let chunk = items.len().div_ceil(THREADS);
    std::thread::scope(|s| {
        let work = &work;
        let handles: Vec<_> = items
            .chunks(chunk)
            .enumerate()
            .map(|(c, part)| s.spawn(move || part.iter().enumerate().map(|(j, t)| work(c * chunk + j, t)).collect::<Vec<R>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("a sidecar thread")).collect()
    })
}

/// Each frame once: one thread per file, as a path twice would have two threads write one sidecar.
fn once_each(paths: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths.iter().filter(|p| seen.insert(p.as_str())).cloned().collect()
}
