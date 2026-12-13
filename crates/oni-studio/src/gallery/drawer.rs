//! The tiles' drawing thread: the photos asked first, then those the gallery shows, then the rest in the folder's
//! order, each drawn once a turn whichever list asked it.

use crate::editor::reader;
use gpui::RenderImage;
use oni_engine::display::Screen;
use oni_engine::render::{self, Previews};
use oni_engine::thumbnails;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// A tile landed: its photo and its picture, none where it cannot be made.
pub type Tile = (String, Option<Arc<RenderImage>>);

/// The tiles rendered since launch, a tile read back from the disk's cache left out, which the flows read.
pub static DRAWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The photos waiting for their tile: a redraw asked first, the cells in view, then the folder's rest; each photo waiting
/// once in a list, and the lists holding it, so one drawn is passed over in the others.
#[derive(Default)]
struct Queue {
    first: VecDeque<String>,
    near: VecDeque<String>,
    rest: VecDeque<String>,
    held: HashMap<String, u8>,
}

const FIRST: u8 = 1;
const NEAR: u8 = 2;
const REST: u8 = 4;

impl Queue {
    /// The photo drawn next, the first list first; a place it held in another list is passed over once it is drawn.
    fn next(&mut self) -> Option<String> {
        loop {
            let path = self.first.pop_front().or_else(|| self.near.pop_front()).or_else(|| self.rest.pop_front())?;
            if self.held.remove(&path).is_some() {
                return Some(path);
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// `path` waiting in the folder's rest, unless it already does.
    fn ask(&mut self, path: &str) {
        let lists = self.held.entry(path.to_string()).or_default();
        if *lists & REST == 0 {
            *lists |= REST;
            self.rest.push_back(path.to_string());
        }
    }

    /// `path` drawn next.
    fn ask_first(&mut self, path: &str) {
        self.first.retain(|p| p != path);
        self.first.push_front(path.to_string());
        *self.held.entry(path.to_string()).or_default() |= FIRST;
    }

    /// The cells in view in place of those before, a photo no other list holds let go.
    fn view(&mut self, shown: Vec<String>) {
        for left in std::mem::take(&mut self.near) {
            if let Some(lists) = self.held.get_mut(&left) {
                *lists &= !NEAR;
                if *lists == 0 {
                    self.held.remove(&left);
                }
            }
        }
        for path in &shown {
            *self.held.entry(path.clone()).or_default() |= NEAR;
        }
        self.near = shown.into();
    }
}

#[derive(Clone, Default)]
pub struct Drawer {
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl Drawer {
    /// Starts the thread drawing the tiles once the canvas's engine exists, each sent on `landed`.
    pub fn start(engine: Arc<OnceLock<render::Shared>>, support: PathBuf, landed: futures::channel::mpsc::UnboundedSender<Tile>) -> Drawer {
        let drawer = Drawer::default();
        let queue = drawer.queue.clone();
        let run = move || {
            // A tile's decode yields to any the hand waits on.
            oni_engine::decode_gate::in_background();
            let editor = loop {
                if let Some(e) = engine.get() {
                    break e.clone();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            // Its own engine on the canvas's device, so the canvas's renders wait one submission, never a tile.
            let engine = apart(&editor);
            let previews = Arc::new(Mutex::new(Previews::default()));
            let mut seed = 0u32;
            loop {
                let path = {
                    let (held, ready) = &*queue;
                    let mut q = held.lock().expect("tiles");
                    if q.is_empty()
                        && let Ok(mut e) = engine.lock()
                    {
                        // Idle, the textures sized to the last photo's decode go back to the GPU.
                        e.purge();
                    }
                    loop {
                        if let Some(p) = q.next() {
                            break p;
                        }
                        q = ready.wait(q).expect("tiles");
                    }
                };
                let Some(fingerprint) = oni_library::relink::fingerprint(Path::new(&path)) else {
                    if landed.unbounded_send((path, None)).is_err() {
                        return;
                    }
                    continue;
                };
                seed = seed.wrapping_add(1);
                let tile = match thumbnails::drawn(&engine, &previews, &path, Screen::DisplayP3, seed, (&support, &fingerprint)) {
                    Ok((jpeg, (rgba, w, h))) => {
                        if jpeg.is_some() {
                            DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        if let Some(jpeg) = jpeg
                            && let Err(e) = thumbnails::persist(&support, &fingerprint, &jpeg)
                        {
                            eprintln!("oni-studio: a tile not kept: {e}");
                        }
                        super::picture(rgba, w, h)
                    }
                    Err(e) => {
                        eprintln!("oni-studio: a tile: {}", reader::said(&e));
                        None
                    }
                };
                if landed.unbounded_send((path, tile)).is_err() {
                    return;
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("tiles".into()).spawn(run) {
            eprintln!("oni-studio: no thread for the tiles: {e}");
        }
        drawer
    }

    /// `path`'s tile drawn after those asked before it; asked twice, it is drawn at its first turn.
    pub fn ask(&self, path: &str) {
        self.with(|q| q.ask(path));
    }

    /// Every photo waiting let go, as a folder is laid in place of the one they belong to.
    pub fn forget(&self) {
        self.with(|q| *q = Queue::default());
    }

    /// `path`'s tile drawn next.
    pub fn ask_first(&self, path: &str) {
        self.with(|q| q.ask_first(path));
    }

    /// The photos the gallery shows and lacks, in the view's order, drawn before the folder's rest; those that left the
    /// view wait their turn there again.
    pub fn view(&self, shown: Vec<String>) {
        self.with(|q| q.view(shown));
    }

    fn with(&self, change: impl FnOnce(&mut Queue)) {
        let (held, ready) = &*self.queue;
        let Ok(mut q) = held.lock() else { return };
        change(&mut q);
        ready.notify_one();
    }
}

/// An engine apart on the canvas's device, laying the canvas's proof, so a tile or a frame shows as the canvas does.
pub fn apart(editor: &render::Shared) -> render::Shared {
    let Ok(apart) = editor.apart() else { return editor.clone() };
    let proof = editor.lock().ok().and_then(|e| e.proof.wanted.clone());
    if let Ok(mut e) = apart.lock() {
        e.proof.wanted = proof;
    }
    apart
}

#[cfg(test)]
mod tests {
    use super::Queue;

    fn queue(first: &[&str], near: &[&str], rest: &[&str]) -> Queue {
        let mut q = Queue::default();
        rest.iter().for_each(|p| q.ask(p));
        q.view(near.iter().map(|p| p.to_string()).collect());
        first.iter().rev().for_each(|p| q.ask_first(p));
        q
    }

    fn drained(mut q: Queue) -> Vec<String> {
        std::iter::from_fn(|| q.next()).collect()
    }

    #[test]
    fn a_redraw_goes_first_then_the_view_then_the_folder_and_each_photo_once() {
        let order = drained(queue(&["E"], &["C", "D"], &["A", "B", "C", "D", "E"]));
        assert_eq!(order, ["E", "C", "D", "A", "B"]);
        // Twin: with no view, the folder's own order is kept.
        assert_eq!(drained(queue(&[], &[], &["A", "B", "C"])), ["A", "B", "C"]);
        // A photo asked again is drawn once, at its first turn.
        assert_eq!(drained(queue(&[], &[], &["A", "B", "A"])), ["A", "B"]);
    }

    #[test]
    fn a_photo_asked_again_waits_once_and_one_leaving_the_view_alone_is_let_go() {
        let mut q = queue(&[], &[], &["A", "B"]);
        (0..1000).for_each(|_| q.ask("A"));
        assert_eq!(q.rest.len(), 2, "asked a thousand times, A waits once");
        // Twin: a photo held in the view alone leaves the queue with it, so asked again it waits once more.
        q.view(vec!["C".into()]);
        q.view(Vec::new());
        assert!(!q.held.contains_key("C"), "C left with the view");
        q.ask("C");
        assert_eq!(drained(q), ["A", "B", "C"]);
    }
}
