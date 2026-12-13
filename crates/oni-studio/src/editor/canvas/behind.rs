//! The work behind the renders: the full resolution and the dust patches a render lacks, made on a thread of their own
//! so no render waits on a decode, then the latest render asked again.

use super::{Gpu, Job, Slot};
use oni_decode::Abandon;
use oni_engine::render::{self, Reading};
use oni_pipeline::corrections::PatchKey;
use oni_settings::id::Id;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The latest render: its job, the number it was asked under, and whether it showed the preview stretched past its pixels.
pub(super) struct Latest {
    pub(super) seq: u64,
    pub(super) job: Job,
    pub(super) short: bool,
}

/// Where a correction's patch was copied from, in fractions of the scan y down, and whether its search found no match
/// and laid the tile beside the stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copied {
    pub offset: (f64, f64),
    pub fallback: bool,
}

/// Each patch made this session, by its correction, which the pane and the canvas read.
pub type Patched = Arc<Mutex<HashMap<Id, Copied>>>;

/// The work behind the renders: whether it runs, the patches that failed once, those made, the latest render, which it
/// serves, and the photo whose full resolution is under way with the flag calling its decode off.
#[derive(Clone, Default)]
pub(super) struct Behind {
    running: Arc<AtomicBool>,
    skip: Arc<Mutex<HashSet<PatchKey>>>,
    patched: Patched,
    latest: Arc<Mutex<Option<Latest>>>,
    building: Arc<Mutex<Option<(String, Abandon)>>>,
}

impl Behind {
    /// The work behind the renders, the patches it makes kept in `patched`.
    pub(super) fn keeping(patched: Patched) -> Behind {
        Behind { patched, ..Behind::default() }
    }

    /// The latest render while it lacks its full resolution or a patch, none once it lacks nothing.
    fn wanted(&self, whole: &Whole, patches: &Path) -> Option<Latest> {
        let latest = self.latest.lock().ok()?;
        let l = latest.as_ref()?;
        let skip = self.skip.lock().ok()?;
        let unhealed = !oni_engine::heal::pending(patches, &l.job.settings, &skip).is_empty();
        let built = whole_of(whole, &l.job.path, &Reading::of(&l.job.settings)).is_some();
        (unhealed || ((l.short || l.job.loupe.is_some()) && !built)).then(|| Latest { seq: l.seq, job: l.job.clone(), short: l.short })
    }

    /// `job`'s full resolution, kept or built; none once its photo was left, as `Gpu::behind` calls its decode off, a
    /// walk past a zoomed photo never waiting on the 2 to 3 s its build takes.
    fn whole(&self, engine: &render::Shared, whole: &Whole, job: &Job) -> Result<Option<oni_graph::Source>, String> {
        let flag = Abandon::default();
        *self.building.lock().map_err(|e| e.to_string())? = Some((job.path.clone(), flag.clone()));
        oni_decode::watched_by(Some(flag.clone()));
        let built = built_whole(engine, whole, job, &flag);
        oni_decode::watched_by(None);
        if let Ok(mut b) = self.building.lock() {
            left(&mut b, None);
        }
        match built {
            Err(_) if flag.abandoned() => Ok(None),
            built => built.map(Some),
        }
    }

    /// Each stroke of the photo at `path` without a patch given one on `full`, under the settings it holds before each.
    fn heal(&self, engine: &render::Shared, full: &oni_graph::Source, patches: &Path, path: &str) {
        let latest = || self.latest.lock().ok().and_then(|l| l.as_ref().filter(|l| l.job.path == path).map(|l| l.job.settings.clone()));
        let mut skip = self.skip.lock().map(|s| s.clone()).unwrap_or_default();
        let made = |tried: Result<oni_engine::heal::Made, _>| {
            if let (Ok((key, fallback, offset)), Ok(mut patched)) = (tried, self.patched.lock()) {
                patched.insert(key.id, Copied { offset, fallback });
            }
        };
        oni_engine::heal::ensure(engine, full, patches, &mut skip, latest, made);
        if let Ok(mut s) = self.skip.lock() {
            *s = skip;
        }
    }
}

pub(super) type Whole = Arc<Mutex<Option<(String, Reading, oni_graph::Source)>>>;

/// The full resolution kept for `path` under `reading`, if it is.
pub(super) fn whole_of(whole: &Whole, path: &str, reading: &Reading) -> Option<oni_graph::Source> {
    whole.lock().ok()?.as_ref().filter(|(p, r, _)| p == path && r == reading).map(|(.., w)| w.clone())
}

/// The job's full resolution, kept or decoded and laid on the GPU, then kept; nothing laid once `abandon` is fired.
fn built_whole(engine: &render::Shared, whole: &Whole, job: &Job, abandon: &Abandon) -> Result<oni_graph::Source, String> {
    let reading = Reading::of(&job.settings);
    if let Some(w) = whole_of(whole, &job.path, &reading) {
        return Ok(w);
    }
    let decoded = render::decode_full(Path::new(&job.path), reading.clone())?;
    if abandon.abandoned() {
        return Err(String::new());
    }
    let full = engine.lock()?.full(decoded)?;
    *whole.lock().map_err(|e| e.to_string())? = Some((job.path.clone(), reading, full.clone()));
    Ok(full)
}

impl Gpu {
    /// What the latest render lacks made off this thread, then that render asked again: the full resolution once a view
    /// reads past the preview's pixels or a stroke wants its patch, and each stroke's patch, as a render lays only those on disk.
    pub(super) fn behind(&mut self, latest: Latest, slot: &Arc<Slot>) {
        let path = latest.job.path.clone();
        *self.behind.latest.lock().expect("behind") = Some(latest);
        if let Ok(mut b) = self.behind.building.lock() {
            left(&mut b, Some(&path));
        }
        if let Ok(mut w) = self.whole.lock()
            && w.as_ref().is_some_and(|(p, ..)| *p != path)
        {
            *w = None;
        }
        if self.behind.running.swap(true, Ordering::AcqRel) {
            return;
        }
        let (engine, whole, patches, behind, slot) = (self.engine.clone(), self.whole.clone(), self.patches.clone(), self.behind.clone(), slot.clone());
        let run = move || {
            loop {
                while let Some(l) = behind.wanted(&whole, &patches) {
                    match behind.whole(&engine, &whole, &l.job) {
                        Ok(Some(full)) => behind.heal(&engine, &full, &patches, &l.job.path),
                        // Called off as its photo was left, which is no failure: the photo rendered since is served next.
                        Ok(None) => continue,
                        Err(e) => {
                            eprintln!("oni-studio: the full resolution: {e}");
                            break;
                        }
                    }
                    let mut held = slot.job.lock().expect("slot");
                    if held.is_none() {
                        *held = behind.latest.lock().expect("behind").as_ref().map(|l| (l.seq, l.job.clone()));
                        slot.ready.notify_one();
                    }
                }
                behind.running.store(false, Ordering::Release);
                // A render landed as the run ended found it running: served here, or by the run it starts.
                if behind.wanted(&whole, &patches).is_none() || behind.running.swap(true, Ordering::AcqRel) {
                    break;
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("behind".into()).spawn(run) {
            self.behind.running.store(false, Ordering::Release);
            eprintln!("oni-studio: no thread for the full resolution: {e}");
        }
    }
}

/// The mark of the full resolution under way cleared and its decode called off, unless it is `staying`'s, the photo
/// rendered now; `None` clears a build ended.
fn left(building: &mut Option<(String, Abandon)>, staying: Option<&str>) {
    if building.as_ref().is_some_and(|(b, _)| Some(b.as_str()) != staying)
        && let Some((_, flag)) = building.take()
    {
        flag.abandon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_left_calls_its_full_resolution_off_and_frees_the_mark() {
        let flag = Abandon::default();
        let mut building = Some(("a".to_string(), flag.clone()));
        left(&mut building, Some("a"));
        assert!(building.is_some() && !flag.abandoned(), "twin: the photo rendered again keeps its build");
        left(&mut building, Some("b"));
        assert!(building.is_none() && flag.abandoned(), "another photo rendered calls the build off");
    }
}
