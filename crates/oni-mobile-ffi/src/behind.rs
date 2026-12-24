//! Work nobody waits for, one photo at a time on a thread of its own, behind any decode a hand waits on: a roll's reduced
//! copies made while its film is chosen, what each photo gives its roll, read once its tile is shown, and what it says alone.

use crate::roll::{Film, base, kept, lights, own, together};
use crate::screen::{Screens, Viewing};
use crate::window::windowed;
use crate::{Core, State};
use oni_engine::prepare::window_found::Scanned;
use oni_engine::{prepare, render};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use oni_settings::{ConversionMode, PipelineSettings};
use oni_settings::frame::RollReference;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// One photo's work, by its path.
enum Task {
    /// Its picture found on its scan, for its own window and its roll's.
    Window { path: String, scanned: Scanned },
    /// Its copy made as a roll laid on the film reads it; with `opens`, its opening's decode kept too, which the copy reads.
    Copy { path: String, film: Film, opens: bool },
    /// Its tails and median read on its copy.
    Lights { path: String, scanned: Scanned },
    /// The open photo read over the bare film the hand aims at, on the roll it would lay, once the hand has stood there.
    Aimed(Aim),
    /// Read over the base picked on its measured roll, for the proportions its photos share.
    Shared { path: String, on: Arc<RollReference>, scanned: Scanned, viewing: Arc<Viewing> },
    /// Told once those before it are read.
    Told(Box<dyn FnOnce() + Send>),
    /// Read for itself where its whites wait on it, then written.
    Own { path: String, scanned: Scanned, roll: Roll },
}

/// The roll a photo read for itself is written in, and the hand its reading waits on.
#[derive(Clone)]
pub(crate) struct Roll {
    pub state: Arc<Mutex<State>>,
    pub support: PathBuf,
    pub viewing: Arc<Viewing>,
}

/// A bare film aimed at: the photo at `path` on `settings`, what a pick would lay it from, and since when.
pub(crate) struct Aim {
    pub path: String,
    pub scanned: Scanned,
    pub settings: PipelineSettings,
    /// Whether the photo stands alone, the bare film's window fractions and the black they lay.
    pub alone: bool,
    pub fractions: [f32; 3],
    pub black: [f32; 3],
    pub since: Instant,
}

/// How long the hand stands on a place before the photo is read over it: a hand still looking costs no reading.
const STOOD: Duration = Duration::from_millis(120);

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Task>,
    working: bool,
    /// The black being read over for a hand that aims.
    aiming: Option<[f32; 3]>,
    /// The photo being read over the base picked on its roll.
    reading: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct Behind(Arc<(Mutex<Queue>, Condvar)>);

impl Behind {
    pub fn started() -> Behind {
        let behind = Behind::default();
        let own = behind.clone();
        let _ = std::thread::Builder::new().name("behind".into()).spawn(move || {
            oni_engine::decode_gate::in_background();
            loop {
                let task = own.next();
                // A photo that cannot be read leaves the ones after it to be read, and says why where it is opened.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task.done(&own)));
                let mut q = own.queue();
                (q.working, q.aiming) = (false, None);
                drop(q);
                own.0.1.notify_all();
            }
        });
        behind
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> Task {
        let mut q = self.queue();
        loop {
            let left = match q.waiting.front() {
                None => None,
                Some(Task::Aimed(aim)) if aim.since.elapsed() < STOOD => Some(STOOD - aim.since.elapsed().min(STOOD)),
                Some(task) => {
                    let aiming = if let Task::Aimed(aim) = task { Some(aim.black) } else { None };
                    (q.working, q.aiming) = (true, aiming);
                    q.reading = None;
                    return q.waiting.pop_front().expect("a task waits");
                }
            };
            q = match left {
                None => self.0.1.wait(q).unwrap_or_else(PoisonError::into_inner),
                Some(left) => self.0.1.wait_timeout(q, left).unwrap_or_else(PoisonError::into_inner).0,
            };
        }
    }

    /// `aim` read before all else once the hand has stood on it, in place of the one before.
    pub fn aimed(&self, aim: Aim) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Aimed(_)));
        q.waiting.push_front(Task::Aimed(aim));
        self.0.1.notify_all();
    }

    /// The hand has picked `black`: no aim waits any more, and one being read over it is waited for, never made twice.
    pub fn picked(&self, black: [f32; 3]) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Aimed(_)));
        drop(self.0.1.wait_while(q, |q| q.aiming == Some(black)));
    }

    /// `photos` copied in order for `film`, in place of the copies asked before; the first is the one its roll opens on.
    fn copies(&self, photos: Vec<String>, film: Film) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Copy { .. }));
        q.waiting.extend(photos.into_iter().enumerate().map(|(i, path)| Task::Copy { path, film, opens: i == 0 }));
        self.0.1.notify_all();
    }

    /// The pictures of `scanned` found ahead of its copies, in place of those asked before.
    pub fn windows(&self, scanned: &Scanned) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Window { .. }));
        let at = q.waiting.iter().take_while(|t| !matches!(t, Task::Copy { .. })).count();
        for (i, path) in scanned.photos.iter().enumerate() {
            q.waiting.insert(at + i, Task::Window { path: path.clone(), scanned: scanned.clone() });
        }
        self.0.1.notify_all();
    }

    /// The photo at `path` of `scanned` read for its roll, ahead of the copies still to make: its own is made.
    pub fn lights(&self, path: &str, scanned: Scanned) {
        let mut q = self.queue();
        if !q.waiting.iter().any(|t| matches!(t, Task::Lights { path: p, .. } if p == path)) {
            let at = q.waiting.iter().take_while(|t| matches!(t, Task::Aimed(_) | Task::Lights { .. })).count();
            q.waiting.insert(at, Task::Lights { path: path.into(), scanned });
            self.0.1.notify_all();
        }
    }

    /// `photos` of `scanned`, the roll `roll` holds, read for themselves in order, ahead of the copies, in place of those asked before.
    pub fn own(&self, photos: Vec<String>, scanned: &Scanned, roll: &Roll) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Own { .. }));
        let at = q.waiting.iter().take_while(|t| matches!(t, Task::Aimed(_) | Task::Lights { .. })).count();
        for (i, path) in photos.into_iter().enumerate() {
            q.waiting.insert(at + i, Task::Own { path, scanned: scanned.clone(), roll: roll.clone() });
        }
        self.0.1.notify_all();
    }

    /// `photos` of `scanned` read over the base `on` holds, after what is read for one photo, in place of those asked
    /// before; the watcher of `screens` is told as the last is.
    pub fn shared(&self, photos: Vec<String>, on: &RollReference, scanned: &Scanned, screens: &Screens) {
        let on = Arc::new(on.clone());
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Shared { .. } | Task::Told(_)));
        let at = q.waiting.iter().take_while(|t| matches!(t, Task::Aimed(_) | Task::Lights { .. } | Task::Own { .. })).count();
        let read = photos.into_iter().map(|path| Task::Shared { path, on: on.clone(), scanned: scanned.clone(), viewing: screens.viewing.clone() });
        for (i, task) in read.chain([Task::Told(Box::new(screens.shared()))]).enumerate() {
            q.waiting.insert(at + i, task);
        }
        self.0.1.notify_all();
    }

    /// Everything still waiting dropped, as its roll is left.
    pub fn clear(&self) {
        let mut q = self.queue();
        q.waiting.clear();
        q.reading = None;
    }

    /// Waits until nothing is left to do.
    #[cfg(test)]
    pub fn idle(&self) {
        drop(self.0.1.wait_while(self.queue(), |q| q.working || !q.waiting.is_empty()));
    }
}

impl Task {
    fn done(self, behind: &Behind) {
        match self {
            Task::Window { path, scanned } => scanned.ahead(&path),
            Task::Copy { path, film, opens } => {
                let reading = prepare::reading_on(&kept(&path), film.mode());
                if opens {
                    render::keep(Path::new(&path), &reading);
                }
                let _ = render::copies::of(Path::new(&path), reading);
            }
            Task::Lights { path, scanned } => {
                lights::of(&path, &windowed(&path, &kept(&path), &scanned));
            }
            Task::Aimed(aim) => base::read_aimed(&aim),
            Task::Shared { path, on, scanned, viewing } => {
                viewing.rested();
                behind.queue().reading = Some(path.clone());
                let s = windowed(&path, &kept(&path), &scanned);
                if s.mode == ConversionMode::Negative && s.roll_reference.is_some() {
                    together::said(&path, &s, &on, true);
                }
            }
            Task::Told(tell) => tell(),
            Task::Own { path, scanned, roll } => own::written(&roll, &path, &scanned),
        }
    }
}

#[uniffi::export]
impl Core {
    /// Whether photos of the open roll are still to be read behind the hand over the base just picked: until the watcher
    /// says `shared`.
    pub fn reads_behind(&self) -> bool {
        self.behind.queue().waiting.iter().any(|t| matches!(t, Task::Told(_)))
    }

    /// The one of them being read, so its tile says so; none between two. Waits for no other work.
    pub fn reading_behind(&self) -> Option<u32> {
        let path = self.behind.queue().reading.clone()?;
        self.paths.lock().unwrap_or_else(PoisonError::into_inner).iter().position(|p| *p == path).map(|i| i as u32)
    }

    /// The open roll's photos decoded behind the hand while its film is chosen, as a Prepare on `film` then reads them, one
    /// at a time and kept on disk, none in memory: it finds them read. Never waits; another roll opened calls it off.
    pub fn prepare_ahead(&self, film: Film) {
        let mut photos = self.paths.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let sampled: Vec<String> = prepare::bare_film::sample(&photos).cloned().collect();
        // After the photo the roll opens on, those its base is looked for on.
        if let Some((_, rest)) = photos.split_first_mut() {
            rest.sort_by_key(|p| !sampled.contains(p));
        }
        self.behind.copies(photos, film);
        self.behind.windows(&self.scanned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roll::tests::roll;

    /// A roll is read ahead as its Prepare then lays it, in colour and in black and white, so what it kept is what the tiles
    /// and the measure ask; twin: a slide is read another way.
    #[test]
    fn a_roll_is_read_ahead_as_its_prepare_lays_it() {
        let Some((root, core)) = roll("ahead", 3, None) else { return crate::skipped("SKIPPED the roll read ahead: no device") };
        let path = root.join("roll").join("P0.png").to_string_lossy().into_owned();
        let ahead = |film: oni_settings::ConversionMode| prepare::reading_on(&kept(&path), film);
        let whole = crate::Window { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
        let colour = ahead(Film::Colour.mode());
        core.prepare_ahead(Film::Colour);
        core.behind.idle();
        core.prepare_generic(core.default_stock(Film::Colour).unwrap()).expect("prepared");
        assert_eq!(render::Reading::of(&kept(&path)), colour);
        let grey = ahead(Film::Monochrome.mode());
        core.prepare(Film::Monochrome, core.default_stock(Film::Monochrome).unwrap(), whole).expect("measured");
        assert_eq!(render::Reading::of(&kept(&path)), grey);
        assert_ne!(ahead(oni_settings::ConversionMode::Positive), colour);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A photo opened with no copy kept is decoded once, for the hand's picture, and that decode leaves its copy.
    #[test]
    fn a_photo_s_own_decode_leaves_the_copy_its_opening_reads() {
        let Some((root, core)) = roll("one-decode", 2, None) else { return crate::skipped("SKIPPED the opening's one decode: no device") };
        let reading = oni_engine::render::Reading::default();
        let holds = |i: u32| oni_engine::render::copies::holds(std::path::Path::new(&core.path_of(i).expect("a photo")), &reading);
        let kept = [holds(0), holds(1)];
        core.negatives.of(&core.engine, &core.path_of(0).expect("a photo"), reading.clone()).expect("decoded");
        // Twin: the photo beside it, never decoded, stands as it stood.
        assert_eq!((kept[0], holds(0), holds(1)), (false, true, kept[1]));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The photo asked last to be read for its roll goes before the copies waiting, and a roll left leaves nothing to do.
    #[test]
    fn a_photo_shown_is_read_before_the_copies_waiting_and_a_roll_left_calls_them_off() {
        let waiting = Behind::default();
        let names = |b: &Behind| -> Vec<String> {
            let named = |t: &Task| match t {
                Task::Copy { path, opens, .. } => format!("copy {path} {opens}"),
                Task::Aimed(aim) => format!("aimed {}", aim.path),
                Task::Lights { path, .. } => format!("lights {path}"),
                Task::Window { path, .. } => format!("window {path}"),
                Task::Own { path, .. } => format!("own {path}"),
                Task::Shared { path, .. } => format!("shared {path}"),
                Task::Told(_) => "told".into(),
            };
            b.queue().waiting.iter().map(named).collect()
        };
        waiting.copies(vec!["a".into(), "b".into()], Film::Colour);
        let scanned = Scanned { photos: Arc::new(vec!["a".into(), "b".into()]), format: None };
        waiting.windows(&scanned);
        waiting.windows(&scanned);
        ["a", "a", "b"].into_iter().for_each(|p| waiting.lights(p, scanned.clone()));
        assert_eq!(names(&waiting), ["lights a", "lights b", "window a", "window b", "copy a true", "copy b false"]);
        // Twin: a roll asked again takes the place of its copies alone.
        waiting.copies(vec!["b".into()], Film::Monochrome);
        assert_eq!(names(&waiting), ["lights a", "lights b", "window a", "window b", "copy b true"]);
        waiting.clear();
        assert!(names(&waiting).is_empty());
    }
}
