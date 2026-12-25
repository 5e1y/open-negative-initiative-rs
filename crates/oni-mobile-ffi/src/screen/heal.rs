//! The dust corrections' patches, made behind the screen on the half decode a zoom reads: each shows as it lands, no frame
//! waiting on a search. Those of the dust found and not yet taken away are made ahead, so taking it away waits for none.

use super::*;
use oni_engine::{heal, patches::PatchKey};
use oni_settings::frame::Correction;
use std::collections::HashSet;

/// The longest a caller waits on the patches under way: a stroke's trail then goes whatever became of them.
const AWAITED: Duration = Duration::from_secs(10);
/// The longest a patch made ahead waits on the frames of a hand that moves the photo.
const AHEAD_YIELD: Duration = Duration::from_millis(400);

/// The jobs whose corrections want a patch, the latest replacing one not yet taken, and whether any is under way.
#[derive(Default)]
pub(super) struct Healing {
    slot: Latest<Job>,
    busy: Mutex<bool>,
    idle: Condvar,
    /// The patches landed so far.
    pub made: AtomicU64,
    /// The patches made or refused, so a control under the hand looks for no file twice.
    settled: Mutex<HashSet<PatchKey>>,
    /// The corrections a hand may lay on the photo at this path, whose patches are made once those laid have theirs.
    ahead: Mutex<Option<(String, Vec<Correction>)>>,
}

/// What the healing thread reads and tells.
pub(super) struct Healer {
    pub healing: Arc<Healing>,
    pub wholes: Wholes,
    pub engine: Shared,
    /// The engine what is made ahead takes, so no frame waits on it.
    pub apart: Shared,
    pub viewing: Arc<Viewing>,
    pub negatives: Negatives,
    pub asked: Arc<Latest<Job>>,
    pub last: Arc<Mutex<Option<Job>>>,
    pub frames: Arc<Frames>,
    pub caches: PathBuf,
}

impl Healing {
    /// `job`'s corrections given the patches they lack.
    pub fn ask(&self, job: &Job) {
        if !job.settings.corrections.is_empty() || !self.ahead_of(&job.path).is_empty() {
            let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
            self.slot.put(job.clone());
            *busy = true;
        }
    }

    /// The patches of `corrections` made ahead for the photo at `path`, in place of any others; none of them ends it.
    pub fn ready(&self, path: &str, corrections: Vec<Correction>) {
        *self.ahead.lock().unwrap_or_else(PoisonError::into_inner) = (!corrections.is_empty()).then(|| (path.to_string(), corrections));
    }

    fn ahead_of(&self, path: &str) -> Vec<Correction> {
        self.ahead.lock().unwrap_or_else(PoisonError::into_inner).as_ref().filter(|(p, _)| p == path).map(|(_, c)| c.clone()).unwrap_or_default()
    }

    /// Whether each of `corrections`, laid on `settings`, has its patch or was refused one.
    pub fn settled(&self, settings: &PipelineSettings, corrections: &[Correction]) -> bool {
        let settled = self.lock();
        corrections.iter().map(PatchKey::under(settings)).all(|k| settled.contains(&k))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashSet<PatchKey>> {
        self.settled.lock().unwrap_or_else(PoisonError::into_inner)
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
        let told = |done: Result<(), String>| {
            if let Err(why) = done {
                oni_engine::timing::line(&format!("a dust patch not made: {why}"));
            }
        };
        loop {
            let Taken::Value(job) = self.healing.slot.take(None) else { continue };
            told(self.heal(&job));
            self.healing.done();
            told(self.heal_ahead(&job));
        }
    }

    /// `job`'s scan and the scale it stands at; none once its photo is left.
    fn scan(&self, job: &Job) -> Result<Option<(Source, f64)>, String> {
        let reading = Reading::of(&job.settings);
        let full = self.negatives.of(&self.engine, &job.path, reading.clone())?.full_width;
        let scan = self.wholes.of(&job.path, &reading, || self.latest(&job.path).is_some())?;
        Ok(scan.map(|scan| { let at = f64::from(scan.extent().w) / full; (scan, at) }))
    }

    /// The patches the corrections `latest` gives lack, made on `engine`, each told once it is written or refused.
    fn patched(&self, engine: &Shared, (scan, at): (&Source, f64), latest: impl FnMut() -> Option<PipelineSettings>, each: impl Fn(PatchKey)) {
        let mut skip = self.healing.lock().clone();
        let each = |tried: Result<heal::Made, (PatchKey, String)>| {
            let key = match tried {
                Ok((key, ..)) => key,
                Err((key, why)) => {
                    oni_engine::timing::line(&format!("a dust patch not made: {why}"));
                    key
                }
            };
            self.healing.lock().insert(key);
            each(key);
        };
        // A scan LibRaw does not halve is read whole: its patches are the export's own.
        if at < 1.0 {
            heal::ensure_reduced(engine, (scan, at), &self.caches, &mut skip, latest, each);
        } else {
            heal::ensure(engine, scan, &self.caches, &mut skip, latest, each);
        }
    }

    fn heal(&self, job: &Job) -> Result<(), String> {
        let lacks = || !heal::pending_reduced(&self.caches, &job.settings, &self.healing.lock().clone()).is_empty();
        if lacks() {
            let Some((scan, at)) = self.scan(job)? else { return Ok(()) };
            let latest = || self.latest(&job.path).map(|j| (*j.settings).clone());
            self.patched(&self.engine, (&scan, at), latest, |_| self.shown());
        }
        // Those an earlier run left on the disk are laid like the ones just made.
        if !lacks() {
            self.healing.lock().extend(job.settings.corrections.iter().map(PatchKey::under(&job.settings)));
        }
        Ok(())
    }

    /// The patches of the dust found on `job`'s photo made behind the hand, until it lays any or leaves.
    fn heal_ahead(&self, job: &Job) -> Result<(), String> {
        let latest = || {
            self.viewing.yielded(AHEAD_YIELD);
            let mut settings = (*self.latest(&job.path).filter(|_| !self.healing.slot.waiting())?.settings).clone();
            let laid: HashSet<_> = settings.corrections.iter().map(|c| c.id).collect();
            settings.corrections.extend(self.healing.ahead_of(&job.path).into_iter().filter(|c| !laid.contains(&c.id)));
            Some(settings)
        };
        let Some(all) = latest() else { return Ok(()) };
        if heal::pending_reduced(&self.caches, &all, &self.healing.lock().clone()).is_empty() {
            return Ok(());
        }
        let Some((scan, at)) = self.scan(job)? else { return Ok(()) };
        self.patched(&self.apart, (&scan, at), latest, |key| {
            // Laid while it was being made: the screen's engine, which found no patch, looks again.
            let laid = self.latest(&job.path).is_some_and(|j| j.settings.corrections.iter().any(|c| c.id == key.id));
            if laid && let Ok(mut engine) = self.engine.lock() {
                engine.forget_patch(key);
                drop(engine);
                self.shown();
            }
        });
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

impl Screens {
    /// Whether each of `corrections`, laid on `settings`, shows or cannot.
    pub fn settled(&self, settings: &PipelineSettings, corrections: &[Correction]) -> bool {
        self.healing.settled(settings, corrections)
    }

    /// The patches of `corrections`, which a hand may lay on the photo at `path`, made ahead behind it; none ends it.
    pub fn heal_ahead(&self, path: &str, corrections: Vec<Correction>) {
        self.healing.ready(path, corrections);
        if let Some(job) = self.last.lock().ok().and_then(|l| l.clone()).filter(|j| *j.path == *path) {
            self.healing.ask(&job);
        }
    }
}
