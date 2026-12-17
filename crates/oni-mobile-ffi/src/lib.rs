//! The phone's editor: one roll at a time, its Prepare, its photos and their settings, over the desktop's engine and
//! sidecars, so a roll edited on the phone opens on the desktop as it was left. Kotlin reaches it through UniFFI.

uniffi::setup_scaffolding!();

mod panel;
mod roll;
mod screen;

pub use panel::{Block, Control, Entry, Key};
pub use roll::{Brand, Exported, Film, Photo, Roll, Stock, Window};
pub use screen::Watcher;

use oni_core::EditorStore;
use oni_core::store::Archive;
use oni_engine::render::{self, Device, Engine, Negative, Previews, Reading, Shared};
use oni_settings::PipelineSettings;
use oni_settings::frame::FlatField;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// What a call refused, in words the screen shows.
#[derive(Debug, uniffi::Error)]
pub enum OniError {
    Failed { reason: String },
}

impl std::fmt::Display for OniError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OniError::Failed { reason } => f.write_str(reason),
        }
    }
}

impl std::error::Error for OniError {}

pub(crate) fn failed(reason: impl Into<String>) -> OniError {
    OniError::Failed { reason: reason.into() }
}

pub(crate) type Done<T> = Result<T, OniError>;

/// A picture on the sRGB screen: its RGBA bytes, rows top first.
#[derive(uniffi::Record)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    fn of((rgba, width, height): (Vec<u8>, usize, usize)) -> Picture {
        Picture { width: width as u32, height: height as u32, rgba }
    }
}

/// Where the frame a step waits on stands; an export says it, Prepare never does.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, uniffi::Enum)]
pub enum Stage {
    Waiting,
    Decoding,
    Rendering,
    Encoding,
    Writing,
}

impl From<oni_engine::export::batch::Stage> for Stage {
    fn from(stage: oni_engine::export::batch::Stage) -> Stage {
        use oni_engine::export::batch::Stage as Engine;
        match stage {
            Engine::Decoding => Stage::Decoding,
            Engine::Rendering => Stage::Rendering,
            Engine::Encoding => Stage::Encoding,
            Engine::Writing => Stage::Writing,
        }
    }
}

/// How far a long step has gone: `done` frames of `total` are written, and the next one is at `stage`.
#[derive(uniffi::Record)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub running: bool,
    pub stage: Stage,
}

#[derive(Default)]
struct Counter {
    done: AtomicU32,
    total: AtomicU32,
    running: AtomicBool,
    stop: AtomicBool,
    /// The furthest stage each frame of the step has reached, and since when.
    stages: Mutex<Vec<(Stage, Option<std::time::Instant>)>>,
    /// Seconds spent in decoding, rendering, encoding and writing, summed over the frames.
    spent: Mutex<[f64; 4]>,
}

impl Counter {
    fn begin(&self, total: usize) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total as u32, Ordering::Relaxed);
        self.stop.store(false, Ordering::Relaxed);
        *self.stages.lock().unwrap_or_else(|e| e.into_inner()) = vec![(Stage::Waiting, None); total];
        *self.spent.lock().unwrap_or_else(|e| e.into_inner()) = [0.0; 4];
        self.running.store(true, Ordering::Relaxed);
    }

    /// Frame `frame` has entered `stage`; frames overlap, so a stage never goes back.
    fn reached(&self, frame: usize, stage: Stage) {
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
            *at = (at.0.max(stage), Some(std::time::Instant::now()));
        }
    }

    /// Frame `frame` is on disk: its last stage's time is counted.
    fn landed(&self, frame: usize) {
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
        }
    }

    fn close(&self, at: &mut (Stage, Option<std::time::Instant>)) {
        let slot = match at.0 {
            Stage::Waiting => None,
            Stage::Decoding => Some(0),
            Stage::Rendering => Some(1),
            Stage::Encoding => Some(2),
            Stage::Writing => Some(3),
        };
        if let (Some(i), Some(since)) = (slot, at.1.take()) {
            self.spent.lock().unwrap_or_else(|e| e.into_inner())[i] += since.elapsed().as_secs_f64();
        }
    }

    fn spent(&self) -> Vec<f64> {
        self.spent.lock().unwrap_or_else(|e| e.into_inner()).to_vec()
    }

    fn read(&self) -> Progress {
        let done = self.done.load(Ordering::Relaxed);
        let stage = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get(done as usize).map_or(Stage::Waiting, |at| at.0);
        Progress { done, total: self.total.load(Ordering::Relaxed), running: self.running.load(Ordering::Relaxed), stage }
    }
}

/// The open roll and photo, behind the one lock every edit takes.
pub(crate) struct State {
    pub engine: Shared,
    pub store: EditorStore,
    pub folder: Option<PathBuf>,
    pub photos: Vec<String>,
    pub open: Option<usize>,
    pub negatives: Negatives,
    /// The flat-field the next Prepare reads through, and the photo it was taken from.
    pub flat: Option<(usize, FlatField)>,
}

impl State {
    pub fn path(&self) -> Done<String> {
        self.open.and_then(|i| self.photos.get(i).cloned()).ok_or_else(|| failed("No photo is open."))
    }

    pub fn settings(&self) -> &PipelineSettings {
        self.store.settings()
    }

    /// The open photo decoded as its settings read it, decoded again only once its reading moves.
    pub fn negative(&mut self) -> Done<Arc<Negative>> {
        let path = self.path()?;
        self.negatives.of(&self.engine, &path, Reading::of(self.settings())).map_err(failed)
    }
}

/// The photos decoded and laid on the GPU, the last used first, which the editor and the screen share: walking back to
/// a photo left decodes nothing, and no photo is decoded twice.
#[derive(Clone, Default)]
pub(crate) struct Negatives(Arc<Mutex<Vec<(String, Reading, Arc<Negative>)>>>);

/// About 50 MB each at the editor's size.
const KEPT: usize = 3;

impl Negatives {
    /// `path` as `reading` reads it, decoded once; a caller asking while another decodes it waits for that decode.
    pub fn of(&self, engine: &Shared, path: &str, reading: Reading) -> Result<Arc<Negative>, String> {
        let mut open = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = open.iter().position(|(p, r, _)| p == path && *r == reading) {
            let kept = open.remove(i);
            let negative = kept.2.clone();
            open.insert(0, kept);
            return Ok(negative);
        }
        let decoded = render::decode(Path::new(path), reading.clone())?;
        let negative = Arc::new(engine.prepare(decoded)?);
        open.insert(0, (path.to_string(), reading, negative.clone()));
        open.truncate(KEPT);
        Ok(negative)
    }

    pub fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// The engine the phone holds: one GPU, the editor's engine and one apart for the strip, Prepare and export.
#[derive(uniffi::Object)]
pub struct Core {
    state: Mutex<State>,
    /// The editor's engine and photos again, so memory handed back (`trim`) never waits on a step holding `state`.
    engine: Shared,
    negatives: Negatives,
    apart: Shared,
    previews: Arc<Mutex<Previews>>,
    support: PathBuf,
    counter: Counter,
    screens: screen::Screens,
    /// The open photo's whole decode laid on `apart` while its export is chosen.
    laid: Arc<Mutex<Option<Laid>>>,
}

/// A photo's whole decode on the GPU, as `reading` reads it.
pub(crate) struct Laid {
    pub path: PathBuf,
    pub reading: Reading,
    pub source: oni_graph::Source,
    pub seed: [u32; 2],
}

#[uniffi::export]
impl Core {
    /// The engine on `support` and `caches`, the app's own folders, speaking `language` ("en", "fr" or "es").
    #[uniffi::constructor]
    pub fn new(support: String, caches: String, language: String) -> Done<Arc<Core>> {
        let (support, caches) = (PathBuf::from(support), PathBuf::from(caches));
        std::fs::create_dir_all(&support).map_err(|e| failed(e.to_string()))?;
        std::fs::create_dir_all(&caches).map_err(|e| failed(e.to_string()))?;
        // SAFETY: set once, before any thread of the engine reads them.
        unsafe {
            std::env::set_var("ONI_SUPPORT", &support);
            std::env::set_var("ONI_CACHES", &caches);
        }
        oni_engine::migration::support(&support);
        oni_decode::cache::keep_in(caches.join("Decodes"), 1 << 30);
        oni_engine::measuring::set_folders(&support, Some(oni_engine::patches::instance(&caches, &support)));
        // The phone has no console: the engine's log is a file in the support folder, a panic's words in it.
        let _ = oni_engine::timing::open_file(&oni_engine::timing::log_path(&support));
        oni_engine::timing::keep_panics();
        let preferences = oni_engine::preferences::Preferences::load(&support);
        preferences.auto_modes().make_current();
        oni_i18n::set(oni_engine::language::resolved(oni_i18n::Language::from_key(&language)));
        let device = Device::open()?;
        let engine = Engine::shared(&device);
        let apart = engine.apart().map_err(failed)?;
        // Every kernel compiled ahead of the first photo, one variant at a time behind the renders.
        let warm = engine.clone();
        let _ = std::thread::Builder::new().name("prewarm".into()).spawn(move || warm.prewarm());
        let negatives = Negatives::default();
        let screens = screen::Screens::new(&device, engine.clone(), negatives.clone());
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let state = State { engine: engine.clone(), store, folder: None, photos: Vec::new(), open: None, negatives: negatives.clone(), flat: None };
        Ok(Arc::new(Core {
            state: Mutex::new(state),
            engine,
            negatives,
            apart,
            previews: Arc::new(Mutex::new(Previews::default())),
            support,
            counter: Counter::default(),
            screens,
            laid: Arc::default(),
        }))
    }

    /// How far Prepare or an export has gone.
    pub fn progress(&self) -> Progress {
        self.counter.read()
    }

    /// Stops Prepare or an export at its next frame.
    pub fn stop(&self) {
        self.counter.stop.store(true, Ordering::Relaxed);
    }

    /// Writes the open photo's edits to its sidecar now.
    pub fn flush(&self) -> Option<String> {
        self.lock().store.flush()
    }

    /// Hands back what the engines can make again: the idle textures always, and when `deep` the photos on the GPU,
    /// the full resolution and the previews too, decoded again when next drawn. No `state` lock; a step's engine is kept.
    pub fn trim(&self, deep: bool) {
        if deep {
            self.screens.release();
            if !self.counter.running.load(Ordering::Relaxed) {
                *self.laid.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            self.negatives.clear();
            self.previews.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
        let working = self.counter.running.load(Ordering::Relaxed);
        for engine in [Some(&self.engine), (!working).then_some(&self.apart)].into_iter().flatten() {
            if let Ok(mut e) = engine.lock() {
                // A Prepare or an export under way keeps what its next frame reads; only idle textures go.
                if deep && !working { e.trim() } else { e.purge() }
            }
        }
    }
}

impl From<String> for OniError {
    fn from(reason: String) -> OniError {
        failed(reason)
    }
}

impl Core {
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
