//! A gesture's rewrite of many photos' sidecars, planned on the store and run on any thread: its settings rewritten,
//! its medals and its ONI Trash marks laid, and how its step is recorded once it lands.

use super::*;
use oni_settings::Medal;
use oni_settings::sidecar::writer::{Snapshot, Writer};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What a gesture lays on each frame it reaches, `None` where it leaves the frame.
/// The archive's rule for a mosaic, read on whichever thread runs the rewrite.
pub type Mosaic = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

pub(super) type Transform = Box<dyn Fn(&str, &PipelineSettings) -> Option<PipelineSettings> + Send + Sync>;

/// A step's name from the number of frames it changed.
pub(super) type Label = Box<dyn Fn(usize) -> String + Send>;

/// A gesture's rewrite of frames on disk, planned on the store and run on any thread.
pub struct Deferred {
    pub(super) paths: Vec<String>,
    /// Whether a frame's original is a mosaic, read off its bytes where the rewrite runs, never on the host's thread.
    pub(super) mosaic: Mosaic,
    /// Medals laid on their photos.
    pub(super) labels: Vec<(String, Medal)>,
    /// The ONI Trash marks laid, dated, or lifted, by the archive's rule for a mosaic.
    pub(super) marks: Option<(Vec<String>, Option<oni_settings::Date>)>,
    /// Each sidecar keeps its modification date, so the thumbnail key holds.
    pub(super) preserving: bool,
    /// Photos offered to the transform, which takes those it reaches: one whose sidecar reads wrong may lie on no roll it
    /// reaches, so it is passed over; one whose original left is still said left out.
    pub(super) candidates: bool,
    pub(super) transform: Transform,
    pub(super) done: Arc<AtomicUsize>,
    /// The store's writer, through whose one landing its sidecars go: posted where it runs on the host's thread (`here`),
    /// laid side by side on the thread that runs it elsewhere.
    pub(super) writer: Option<Writer>,
    pub(super) here: bool,
    /// Edits a refused write left in memory, which the gesture is laid over in place of the disk's.
    pub(super) unsaved: Vec<Unsaved>,
}

/// What a deferred gesture keeps on the store until its rewrite lands: the open frame's part and how its step is
/// recorded.
pub(super) struct Landing {
    pub(super) open: Written,
    pub(super) finish: Finish,
}

/// How a deferred gesture's step is recorded once it lands.
pub(super) struct Finish {
    /// Its name from the frames it changed; none for an undo's or a redo's, which records nothing.
    pub(super) label: Option<Label>,
    /// The frames counted, every frame of the step where none is named.
    pub(super) targets: Vec<String>,
    /// The roll's marker the step carries, laid with it.
    pub(super) marker: Option<oni_library::history::Marker>,
    /// Recorded only where it changed a frame.
    pub(super) when_changed: bool,
    /// The roll whose measured frames take the frames it changed.
    pub(super) joined: Option<RollKey>,
    /// The medal its photos took: a step of medals, counting the photos it changed.
    pub(super) medal: Option<Medal>,
    /// The step whose state it laid its photos back on, by its mark.
    pub(super) back_to: Option<u64>,
}

impl Finish {
    /// A step named by `label` from the count of `targets` it changed, every frame where `targets` is empty.
    pub(super) fn named(label: impl Fn(usize) -> String + Send + 'static, targets: Vec<String>) -> Finish {
        Finish { label: Some(Box::new(label)), targets, marker: None, when_changed: false, joined: None, medal: None, back_to: None }
    }

    /// No step: an undo's or a redo's, whose step the history holds already.
    pub(super) fn silent() -> Finish {
        Finish { label: None, targets: Vec::new(), marker: None, when_changed: false, joined: None, medal: None, back_to: None }
    }

    pub(super) fn marked(self, marker: Option<oni_library::history::Marker>) -> Finish {
        Finish { marker, ..self }
    }

    pub(super) fn when_changed(self) -> Finish {
        Finish { when_changed: true, ..self }
    }

    pub(super) fn joining(self, key: RollKey) -> Finish {
        Finish { joined: Some(key), ..self }
    }

    pub(super) fn medalled(self, medal: Medal) -> Finish {
        Finish { medal: Some(medal), ..self }
    }
}

impl Deferred {
    /// The rewrite of `paths` by `transform`, nothing else laid.
    pub(super) fn of(paths: Vec<String>, mosaic: Mosaic, transform: Transform) -> Deferred {
        let (labels, done) = (Vec::new(), Arc::default());
        let (marks, writer) = (None, None);
        Deferred { paths, mosaic, labels, marks, preserving: false, candidates: false, transform, done, writer, here: false, unsaved: Vec::new() }
    }

    /// The frames it rewrites, and how many are done, read as it runs.
    pub fn progress(&self) -> (Arc<AtomicUsize>, usize) {
        let marks = self.marks.as_ref().map_or(0, |(files, _)| files.len());
        (self.done.clone(), self.paths.len() + self.labels.len() + marks)
    }

    /// The ONI Trash's marks, then the medals, then each frame's sidecar read, the gesture laid and what moved
    /// written, a few threads at once.
    pub fn run(self) -> Rewritten {
        let mosaic = &*self.mosaic;
        let marked = self.marks.map(|(files, date)| {
            let outcome = trash::mark(&files, date, &|p: &Path| mosaic(p));
            self.done.fetch_add(files.len(), Ordering::Relaxed);
            (outcome, date.is_some())
        });
        let labelled = in_parallel(&self.labels, |_, (path, medal)| {
            let original = Path::new(path);
            let mosaic = mosaic(original);
            let worn = sidecar::read(original, mosaic).map_or(Medal::None, |l| l.label);
            let laid = sidecar::set_label(*medal, original, mosaic);
            self.done.fetch_add(1, Ordering::Relaxed);
            (worn, laid)
        });
        let writer = self.writer.as_ref().map(|w| (w, self.here));
        let mut done = rewrite((&self.paths, &self.unsaved), mosaic, (self.preserving, self.candidates), &*self.transform, (&self.done, writer));
        for ((path, _), (worn, laid)) in self.labels.into_iter().zip(labelled) {
            match laid {
                Ok(()) => {
                    done.worn.insert(path.clone(), worn);
                    done.reached.push(path);
                }
                Err(sidecar::Error::Unreachable) => done.gone += 1,
                Err(e) => done.failure = Some(refusal::said(&e)),
            }
        }
        done.marked = marked;
        done
    }

    /// Medals laid too, each on its photo.
    pub(super) fn labelling(mut self, labels: Vec<(String, Medal)>) -> Deferred {
        self.labels = labels;
        self
    }

    /// The ONI Trash's marks laid too, dated, or lifted.
    pub(super) fn marking(mut self, files: Vec<String>, date: Option<oni_settings::Date>) -> Deferred {
        self.marks = Some((files, date));
        self
    }

    /// The photos offered as candidates, each taken or left by the transform.
    pub(super) fn candidates(mut self) -> Deferred {
        self.candidates = true;
        self
    }

    /// Each sidecar rewritten keeping its modification date.
    pub(super) fn preserving(mut self) -> Deferred {
        self.preserving = true;
        self
    }
}

/// What a rewrite did: each frame's settings before and after, the frames whose original was gone, its refusal.
pub struct Rewritten {
    pub(super) written: Written,
    pub(super) reached: Vec<String>,
    /// The medal each photo labelled wore before.
    pub(super) worn: BTreeMap<String, Medal>,
    /// The ONI Trash's marks laid, and whether they marked.
    pub(super) marked: Option<(trash::Outcome, bool)>,
    pub(super) gone: usize,
    pub(super) failure: Option<String>,
    /// The frames whose write was refused, laid all the same and kept in memory until their disk takes them.
    pub(super) refused: Vec<Unsaved>,
}

/// Each of `paths`' sidecars read, `transform` laid and what moved written, through `writer` where one is; `done` counts
/// each frame; a newer version's sidecar is left alone, a missing original is no photo; `unsaved` read before the disk.
pub(super) fn rewrite(
    (paths, unsaved): (&[String], &[Unsaved]),
    mosaic: &(dyn Fn(&Path) -> bool + Sync),
    (preserving, candidates): (bool, bool),
    transform: &dyn Fn(&str, &PipelineSettings) -> Option<PipelineSettings>,
    (done, writer): (&AtomicUsize, Option<(&Writer, bool)>),
) -> Rewritten {
    // Each original's stamp taken with its read: the write made of it lands on that file alone.
    let loaded = in_parallel(paths, |_, path| {
        let path = Path::new(path);
        let stamp = stamp(path).ok_or(sidecar::Error::Unreachable)?;
        sidecar::read(path, mosaic(path)).map(|loaded| (loaded, stamp))
    });
    let (mut gone, mut failure) = (0, None);
    let (mut writes, mut reached) = (Vec::new(), Vec::new());
    for (path, loaded) in paths.iter().zip(loaded) {
        let (loaded, stamp) = match loaded {
            Ok((loaded, stamp)) if loaded.writable => (loaded, stamp),
            Ok(_) => {
                done.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            Err(e) => {
                match e {
                    sidecar::Error::Unreachable => gone += 1,
                    // Contents no roll can be read from are no frame; a read the disk refused may be one, so it is said.
                    sidecar::Error::Codec(_) if candidates => {}
                    e => failure = Some(refusal::said(&e)),
                }
                done.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        let held = unsaved.iter().find(|u| u.of(path, Some(stamp)));
        let (was, persisted) = match held {
            Some(u) => (u.settings.clone(), u.persisted.clone()),
            None => (loaded.settings.clone(), (!loaded.is_new).then_some(loaded.settings)),
        };
        let next = transform(path, &was);
        if next.is_some() {
            reached.push(path.clone());
        }
        match next.filter(|next| *next != was) {
            Some(next) => writes.push((path.clone(), was, next, stamp, persisted)),
            None => {
                done.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    let options = WriteOptions { preserving_revision: preserving, ..WriteOptions::default() };
    let written: Vec<Result<(), sidecar::Error>> = match writer {
        Some((writer, here)) => {
            for (path, _, next, stamp, _) in &writes {
                writer.post(Snapshot::new(path.into(), next.clone()).preserving(preserving).made_over(Some(*stamp)));
            }
            in_parallel(&writes, |_, (path, ..)| {
                if !here {
                    writer.land_here(Path::new(path));
                }
                done.fetch_add(1, Ordering::Relaxed);
            });
            writes.iter().map(|_| Ok(())).collect()
        }
        None => in_parallel(&writes, |_, (path, _, next, ..)| {
            let written = sidecar::write(next, Path::new(path), options.clone());
            done.fetch_add(1, Ordering::Relaxed);
            written
        }),
    };
    let (mut before, mut after) = (Settings::new(), Settings::new());
    let mut refused = Vec::new();
    for ((path, was, next, stamp, persisted), result) in writes.into_iter().zip(written) {
        if let Err(e) = result {
            let message = refusal::said(&e);
            match e {
                sidecar::Error::Unreachable => gone += 1,
                _ => failure = Some(message.clone()),
            }
            let sidecar = sidecar::url_for(Path::new(&path));
            refused.push(Unsaved { path: path.clone(), settings: next.clone(), persisted, stamp: Some(stamp), sidecar, message });
        }
        before.insert(path.clone(), was);
        after.insert(path, next);
    }
    Rewritten { written: (before, after), reached, worn: BTreeMap::new(), marked: None, gone, failure, refused }
}

/// `work` on each item, a few threads at once, the results in the items' order: a roll's sidecars
/// read and written side by side, each file its own, off the interface thread.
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
