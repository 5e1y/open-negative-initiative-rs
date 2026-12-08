//! The sidecars a gesture writes beside the open frame: each read, laid and written side by side.

use super::deferred::{Deferred, Finish, Landing, Rewritten, rewrite};
use super::*;
use oni_library::history::Medals;
use oni_settings::Medal;
use oni_settings::sidecar::writer::Snapshot;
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
        let writer = self.writer.clone();
        // With a writer, the frames together are laid on the settings the store holds for them, read from no disk; one whose
        // sidecar took no write as they were read is left until they are read again.
        let (together, read): (Vec<String>, Vec<String>) = match &writer {
            Some(_) => paths.into_iter().partition(|p| self.together.paths.contains(p)),
            None => (Vec::new(), paths),
        };
        let mut done = rewrite(&read, &*self.mosaic_rule(), (preserving, false), &transform, (&AtomicUsize::new(0), false, writer.as_ref().map(|w| (w, true))));
        let laid = together.iter().filter_map(|p| self.together.held(p).map(|(was, stamp)| (p, was.clone(), stamp)));
        for (path, was, stamp) in laid.collect::<Vec<_>>() {
            let Some(next) = transform(path, &was) else { continue };
            done.reached.push(path.clone());
            let Some(writer) = writer.as_ref().filter(|_| next != was) else { continue };
            writer.post(Snapshot::new(path.into(), next.clone()).preserving(preserving).made_over(stamp));
            done.written.0.insert(path.clone(), was);
            done.written.1.insert(path.clone(), next);
        }
        self.rewritten(done)
    }

    /// A rewrite of `paths`, each once, by `transform`, planned here and run on any thread.
    pub(super) fn planned(&self, paths: &[String], transform: deferred::Transform) -> Deferred {
        Deferred { writer: self.writer.clone(), ..Deferred::of(once_each(paths), self.mosaic_rule(), transform) }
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
        finish: Finish,
        transform: impl Fn(&str, &PipelineSettings) -> Option<PipelineSettings> + Send + Sync + 'static,
    ) -> Deferred {
        let paths = once_each(others);
        self.deferring = Some(Landing { open, finish });
        Deferred { writer: self.writer.clone(), ..Deferred::of(paths, self.mosaic_rule(), Box::new(transform)) }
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

    /// A deferred gesture whose rewrite never ran or never ended: hands free again, what it laid already, the open
    /// frame and the frames together, recorded as its step so Undo still reaches it.
    pub fn abandoned(&mut self) {
        // A roll's writes that never ended free the queue, or nothing would open nor undo again.
        self.rolling = false;
        let Some(landing) = self.deferring.take() else { return };
        if !landing.open.0.is_empty() {
            self.finished(landing.finish, &landing.open, BTreeMap::new());
        }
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
        match (finish.label, finish.back_to) {
            (Some(label), Some(mark)) => self.history.record_back(&step.0, &step.1, &label(count), mark),
            (Some(label), None) => self.history.record_marked(&step.0, &step.1, &label(count), finish.marker),
            (None, _) => {}
        }
        count
    }

    /// Whether a gesture's frames or a roll's are being rewritten off the host's thread, or wait to be: no gesture on
    /// many photos, no undo and no other photo opened meanwhile, as each would write or show the frames they write.
    pub fn deferring(&self) -> bool {
        self.rewriting() || self.rolling || !self.rolls.is_empty()
    }

    /// A landing's door: the step under way recorded, a hand still down keeping its hold; refused while frames are
    /// written, the roll's writes that step leaves included.
    pub fn landing(&mut self) -> Result<(), Writing> {
        self.settle_under_way();
        if self.deferring() { Err(Writing) } else { Ok(()) }
    }

    /// The host runs a roll's writes, the fields an edit of its open photo shares, off its thread, one at a time.
    pub fn defer_roll_writes(&mut self) {
        self.defers_rolls = true;
    }

    /// The next roll's writes to run, the mark of the step they join; none while one runs.
    pub fn next_roll(&mut self) -> Option<(Option<u64>, Deferred)> {
        if self.rolling {
            return None;
        }
        let next = self.rolls.pop_front()?;
        self.rolling = true;
        Some(next)
    }

    /// A roll's writes back from their run, gathered into the step of the edit they follow, or a step of their own
    /// where that edit moved nothing of its photo; every frame they reached.
    pub fn roll_landed(&mut self, mark: Option<u64>, mut done: Rewritten) -> Vec<String> {
        self.rolling = false;
        let reached = done.reached().to_vec();
        let (steps, read) = (std::mem::take(&mut done.steps), std::mem::take(&mut done.read));
        let (before, after) = self.rewritten(done);
        let each: Vec<(Option<u64>, Written)> = if steps.len() > 1 { deferred::replayed(&read, steps) } else { vec![(mark, (before, after))] };
        for (mark, (before, after)) in each {
            let gathered = mark.is_some_and(|mark| self.history.amend(mark, before.clone(), after.clone()));
            if !gathered {
                self.history.record(&before, &after, "", None);
            }
        }
        reached
    }

    /// Every roll's writes still waiting, run here after the one under way has ended: what a host leaving runs before
    /// it goes.
    pub fn rolls_here(&mut self) {
        self.rolling = false;
        while let Some((mark, deferred)) = self.next_roll() {
            let done = self.run_here(deferred);
            self.roll_landed(mark, done);
        }
    }

    /// Sidecars just written, kept for the frames together: one that moved changes what the editor shows.
    pub(super) fn shown_together(&mut self, written: &Settings) {
        if self.together.landed(written) {
            self.revision += 1;
        }
    }
}

/// Each frame once: one thread per file, as a path twice would have two threads write one sidecar.
fn once_each(paths: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths.iter().filter(|p| seen.insert(p.as_str())).cloned().collect()
}
