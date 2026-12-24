//! The sidecars a gesture writes beside the open frames: each read, laid and written side by side.

use super::deferred::{Deferred, Finish, Landing, Rewritten, rewrite};
use super::*;
use oni_library::history::Medals;
use oni_settings::Medal;
use std::sync::atomic::AtomicUsize;

/// A landing refused while a gesture's frames or a roll's are written off the host's thread, or wait to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Writing;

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
    /// version is left alone, a frame open never reached. The before and after of every frame written.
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
        let paths = once_each(&self.not_open(paths));
        let writer = self.writer.clone();
        let done = rewrite((&paths, &self.unsaved), &*self.mosaic_rule(), (preserving, false), &transform, (&AtomicUsize::new(0), writer.as_ref().map(|w| (w, true))));
        self.rewritten(done)
    }

    /// A rewrite's outcome laid on the store: its refusal said, the rolls a frame left or joined found again.
    fn rewritten(&mut self, done: Rewritten) -> Written {
        if let Some((outcome, marked)) = &done.marked {
            self.took(outcome, *marked);
        }
        if let Some(failure) = done.failure {
            self.failure = Some(failure);
        }
        if done.gone > 0 {
            self.failure = Some(refusal::left_out(done.gone));
        }
        let (before, after) = done.written;
        // What a frame was just laid on took the edits kept for it: written with them, or kept again below.
        self.unsaved.retain(|u| !after.contains_key(&u.path) || !u.of(&u.path, stamp(Path::new(&u.path))));
        for kept in done.refused {
            self.keep_unsaved(kept);
        }
        let moved: Vec<RollKey> = before
            .iter()
            .filter_map(|(p, was)| Some((RollKey::of(p, was), RollKey::of(p, after.get(p)?))))
            .filter(|(then, now)| then != now)
            .flat_map(|(then, now)| [then, now])
            .flatten()
            .collect();
        moved.iter().for_each(|k| _ = self.measured.remove(k));
        if !after.is_empty() {
            self.joins.written();
        }
        (before, after)
    }

    /// A gesture's frames on disk laid off the host's thread: the open frames' part laid in memory and kept here,
    /// the others rewritten by `Deferred::run`, the whole one step once `land_rewrite` lays it. No hand moves the
    /// store meanwhile, or its step would land before the gesture's.
    pub(super) fn deferred(
        &mut self,
        open: Written,
        others: &[String],
        finish: Finish,
        transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings> + Send + Sync + 'static,
    ) -> Deferred {
        let paths = once_each(&self.not_open(others));
        self.deferring = Some(Landing { open, finish });
        Deferred { writer: self.writer.clone(), unsaved: self.unsaved.clone(), ..Deferred::of(paths, self.mosaic_rule(), Box::new(transform)) }
    }

    /// `deferred` run here when the host runs no rewrite off its thread or there is nothing to rewrite, else parked
    /// for the host to run; the frames it changed so far.
    pub(super) fn launched(&mut self, deferred: Deferred) -> usize {
        self.launched_reaching(deferred).0
    }

    /// `launched`, with every frame it reached so far.
    pub(super) fn launched_reaching(&mut self, deferred: Deferred) -> (usize, Vec<String>) {
        if self.defers && deferred.progress().1 > 0 {
            self.parked = Some(deferred);
            return (0, Vec::new());
        }
        let done = self.run_here(deferred);
        self.land_rewrite(done)
    }

    /// `deferred` run on the host's thread, its sidecars posted to the writer where one is attached, never written here.
    pub(super) fn run_here(&self, deferred: Deferred) -> Rewritten {
        Deferred { writer: self.writer.clone(), here: true, ..deferred }.run()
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

    /// A deferred gesture's rewrite back from its run: its one step recorded as `Finish` says; the frames it changed
    /// among its targets where it names them, and every frame it reached, changed or not.
    pub fn land_rewrite(&mut self, mut done: Rewritten) -> (usize, Vec<String>) {
        let Some(landing) = self.deferring.take() else { return (0, Vec::new()) };
        let mut reached: BTreeSet<String> = landing.open.0.keys().cloned().collect();
        reached.extend(done.reached.iter().cloned());
        let worn = std::mem::take(&mut done.worn);
        let mut step = landing.open;
        gather(&mut step, self.rewritten(done));
        let count = self.finished(landing.finish, &step, worn);
        (count, reached.into_iter().collect())
    }

    /// A deferred gesture whose run never came back: the store takes hands again, the open frames' part recorded as
    /// its step, the others' writes unknown until the folder is read again.
    pub fn abandoned(&mut self) {
        let Some(landing) = self.deferring.take() else { return };
        if !landing.open.0.is_empty() {
            self.finished(landing.finish, &landing.open, BTreeMap::new());
        }
        self.measured.clear();
    }

    /// `step` recorded as `finish` asks: its frames counted, a roll joined, its name and its marker, or the medals
    /// `worn` before it; the count.
    fn finished(&mut self, finish: Finish, step: &Written, worn: BTreeMap<String, Medal>) -> usize {
        if let Some(after) = finish.medal {
            let changed = worn.values().filter(|m| **m != after).count();
            if let Some(label) = finish.label {
                self.history.record_medals(Medals { before: worn, after }, &label(changed));
            }
            return changed;
        }
        let count = if finish.targets.is_empty() { step.0.len() } else { step.0.keys().filter(|p| finish.targets.contains(p)).count() };
        if count == 0 && finish.when_changed {
            return 0;
        }
        // A roll never scanned is found whole on the next ask, never as the frames joined alone.
        if let Some(group) = finish.joined.and_then(|key| self.measured.get_mut(&key)) {
            group.extend(step.1.keys().cloned());
        }
        let floored = |p: &String, was: &PipelineSettings| self.floor.is_some_and(|stands| !stands(was) && step.1.get(p).is_some_and(stands));
        let above = |before: &Settings| before.iter().filter(|(p, was)| !floored(p, was)).map(|(p, was)| (p.clone(), was.clone())).collect::<Settings>();
        let risen = step.0.iter().any(|(p, was)| floored(p, was)).then(|| (above(&step.0), step.1.clone()));
        // A step that only brought its photos to the floor is none, its roll's marker with it.
        if risen.as_ref().is_some_and(|(before, _)| before.is_empty()) {
            return count;
        }
        let step = risen.as_ref().unwrap_or(step);
        match (finish.label, finish.back_to) {
            (Some(label), Some(mark)) => self.history.record_back(&step.0, &step.1, &label(count), mark),
            (Some(label), None) => self.history.record_marked(&step.0, &step.1, &label(count), finish.marker),
            (None, _) => {}
        }
        count
    }

    /// Whether a gesture's frames are being rewritten off the host's thread: no gesture on many photos, no undo and no
    /// other photo opened meanwhile, as each would write or show the frames they write.
    pub fn deferring(&self) -> bool {
        self.rewriting()
    }

    /// A landing's door: the step under way recorded, a hand still down keeping its hold; refused while frames are
    /// written.
    pub fn landing(&mut self) -> Result<(), Writing> {
        self.settle_under_way();
        if self.deferring() { Err(Writing) } else { Ok(()) }
    }
}

/// Each frame once: one thread per file, as a path twice would have two threads write one sidecar.
fn once_each(paths: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths.iter().filter(|p| seen.insert(p.as_str())).cloned().collect()
}
