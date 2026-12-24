//! The dust corrections' patches, made behind the screen on the half decode a zoom reads: a correction laid by the hand, an
//! undo or the desktop shows as soon as its patch lands, no frame waiting on a search.

use super::*;
use oni_engine::{heal, patches::PatchKey};
use std::collections::HashSet;

/// The longest a caller waits on the patches under way: a stroke's trail then goes whatever became of them.
const AWAITED: std::time::Duration = std::time::Duration::from_secs(10);

/// The jobs whose corrections want a patch, the latest replacing one not yet taken, and whether any is under way.
#[derive(Default)]
pub(super) struct Healing {
    slot: Latest<Job>,
    busy: Mutex<bool>,
    idle: Condvar,
    /// The patches landed so far.
    pub made: AtomicU64,
}

/// What the healing thread reads and tells.
pub(super) struct Healer {
    pub healing: Arc<Healing>,
    pub wholes: Wholes,
    pub engine: Shared,
    pub negatives: Negatives,
    pub asked: Arc<Latest<Job>>,
    pub last: Arc<Mutex<Option<Job>>>,
    pub frames: Arc<Frames>,
    pub caches: PathBuf,
}

impl Healing {
    /// `job`'s corrections given the patches they lack.
    pub fn ask(&self, job: &Job) {
        if !job.settings.corrections.is_empty() {
            let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
            self.slot.put(job.clone());
            *busy = true;
        }
    }

    /// Waits until every correction asked so far is healed or refused.
    pub fn healed(&self) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, AWAITED, |b| *b);
    }

    fn done(&self) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.slot.waiting() {
            *busy = false;
            self.idle.notify_all();
        }
    }
}

impl Healer {
    pub fn run(self) {
        // The patches made or refused, so a control under the hand looks for no file twice.
        let mut settled = HashSet::new();
        loop {
            let Taken::Value(job) = self.healing.slot.take(None) else { continue };
            if let Err(why) = self.heal(&job, &mut settled) {
                oni_engine::timing::line(&format!("a dust patch not made: {why}"));
            }
            self.healing.done();
        }
    }

    fn heal(&self, job: &Job, settled: &mut HashSet<PatchKey>) -> Result<(), String> {
        let made = heal::pending_reduced(&self.caches, &job.settings, settled).is_empty();
        if made {
            settled.extend(job.settings.corrections.iter().map(PatchKey::under(&job.settings)));
            return Ok(());
        }
        let reading = Reading::of(&job.settings);
        let full = self.negatives.of(&self.engine, &job.path, reading.clone())?.full_width;
        let Some(scan) = self.wholes.of(&job.path, &reading, || self.latest(&job.path).is_some())? else { return Ok(()) };
        let at = f64::from(scan.extent().w) / full;
        let latest = || self.latest(&job.path).map(|j| (*j.settings).clone());
        let each = |tried: Result<heal::Made, _>| match tried {
            Ok(_) => self.shown(),
            Err((_, why)) => oni_engine::timing::line(&format!("a dust patch not made: {why}")),
        };
        // A scan LibRaw does not halve is read whole: its patches are the export's own.
        if at < 1.0 {
            heal::ensure_reduced(&self.engine, (&scan, at), &self.caches, settled, latest, each);
        } else {
            heal::ensure(&self.engine, &scan, &self.caches, settled, latest, each);
        }
        Ok(())
    }

    /// The last job asked, while its photo is still the one at `path`.
    fn latest(&self, path: &str) -> Option<Job> {
        self.last.lock().ok()?.as_ref().filter(|j| *j.path == *path).cloned()
    }

    /// The photo asked again with the patch just made; a finger still down asks for itself as it lifts.
    fn shown(&self) {
        let patches = self.healing.made.fetch_add(1, Ordering::AcqRel) + 1;
        let job = self.last.lock().ok().and_then(|l| l.clone());
        if let Some(mut job) = job.filter(|j| !j.coarse && !self.asked.waiting()) {
            // Counted as a frame of its own, so a caller waiting on the last one asked sees the patch.
            (job.patches, job.edited) = (patches, None);
            job.serial = self.frames.asked.fetch_add(1, Ordering::AcqRel) + 1;
            self.asked.put(job);
        }
    }
}
