//! Work nobody waits for, one photo at a time on a thread of its own, behind any decode a hand waits on: a roll's reduced
//! copies made while its film is chosen, what each photo gives its roll, read once its tile is shown, and what it says alone.

use crate::roll::{Film, kept, lights, own};
use crate::window::windowed;
use crate::{Core, State};
use oni_engine::prepare::window_found::Scanned;
use oni_engine::{prepare, render};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// One photo's work, by its path.
enum Task {
    /// Its picture found on its scan, for its own window and its roll's.
    Window { path: String, scanned: Scanned },
    /// Its copy made as a roll laid on the film reads it; with `opens`, its opening's decode kept too, which the copy reads.
    Copy { path: String, film: Film, opens: bool },
    /// Its tails and median read on its copy.
    Lights { path: String, scanned: Scanned },
    /// Read for itself where its whites wait on it, then written.
    Own { path: String, scanned: Scanned, state: Arc<Mutex<State>>, support: PathBuf },
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Task>,
    working: bool,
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
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task.done()));
                own.queue().working = false;
                own.0.1.notify_all();
            }
        });
        behind
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> Task {
        let mut q = self.0.1.wait_while(self.queue(), |q| q.waiting.is_empty()).unwrap_or_else(PoisonError::into_inner);
        q.working = true;
        q.waiting.pop_front().expect("a task waits")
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
            let at = q.waiting.iter().take_while(|t| matches!(t, Task::Lights { .. })).count();
            q.waiting.insert(at, Task::Lights { path: path.into(), scanned });
            self.0.1.notify_all();
        }
    }

    /// `photos` of `scanned`, the roll `state` holds, read for themselves in order, ahead of the copies, in place of those asked before.
    pub fn own(&self, photos: Vec<String>, scanned: &Scanned, state: &Arc<Mutex<State>>, support: &Path) {
        let mut q = self.queue();
        q.waiting.retain(|t| !matches!(t, Task::Own { .. }));
        let at = q.waiting.iter().take_while(|t| matches!(t, Task::Lights { .. })).count();
        for (i, path) in photos.into_iter().enumerate() {
            q.waiting.insert(at + i, Task::Own { path, scanned: scanned.clone(), state: state.clone(), support: support.into() });
        }
        self.0.1.notify_all();
    }

    /// Everything still waiting dropped, as its roll is left.
    pub fn clear(&self) {
        self.queue().waiting.clear();
    }

    /// Waits until nothing is left to do.
    #[cfg(test)]
    pub fn idle(&self) {
        drop(self.0.1.wait_while(self.queue(), |q| q.working || !q.waiting.is_empty()));
    }
}

impl Task {
    fn done(self) {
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
            Task::Own { path, scanned, state, support } => own::written(&state, &support, &path, &scanned),
        }
    }
}

#[uniffi::export]
impl Core {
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

    /// The photo asked last to be read for its roll goes before the copies waiting, and a roll left leaves nothing to do.
    #[test]
    fn a_photo_shown_is_read_before_the_copies_waiting_and_a_roll_left_calls_them_off() {
        let waiting = Behind::default();
        let names = |b: &Behind| -> Vec<String> {
            b.queue().waiting.iter().map(|t| match t { Task::Copy { path, opens, .. } => format!("copy {path} {opens}"), Task::Lights { path, .. } => format!("lights {path}"), Task::Window { path, .. } => format!("window {path}"), Task::Own { path, .. } => format!("own {path}") }).collect()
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
