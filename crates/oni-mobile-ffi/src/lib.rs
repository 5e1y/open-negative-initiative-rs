//! The phone's editor: one roll at a time, its Prepare, its photos and their settings, over the desktop's engine and
//! sidecars, so a roll edited on the phone opens on the desktop as it was left. Kotlin reaches it through UniFFI.

uniffi::setup_scaffolding!();

mod panel;
mod roll;

pub use panel::{Block, Control, Entry, Key};
pub use roll::{Brand, Film, Photo, Roll, Stock, Window};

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

/// How far a long step has gone.
#[derive(uniffi::Record)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub running: bool,
}

#[derive(Default)]
struct Counter {
    done: AtomicU32,
    total: AtomicU32,
    running: AtomicBool,
    stop: AtomicBool,
}

impl Counter {
    fn begin(&self, total: usize) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total as u32, Ordering::Relaxed);
        self.stop.store(false, Ordering::Relaxed);
        self.running.store(true, Ordering::Relaxed);
    }

    fn read(&self) -> Progress {
        Progress { done: self.done.load(Ordering::Relaxed), total: self.total.load(Ordering::Relaxed), running: self.running.load(Ordering::Relaxed) }
    }
}

/// The open roll and photo, behind the one lock every edit takes.
pub(crate) struct State {
    pub engine: Shared,
    pub store: EditorStore,
    pub folder: Option<PathBuf>,
    pub photos: Vec<String>,
    pub open: Option<usize>,
    /// The open photo's decode, kept while its reading holds.
    pub negative: Option<(String, Reading, Arc<Negative>)>,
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
        let reading = Reading::of(self.settings());
        if let Some((p, r, n)) = &self.negative
            && *p == path
            && *r == reading
        {
            return Ok(n.clone());
        }
        let decoded = render::decode(Path::new(&path), reading.clone()).map_err(failed)?;
        let negative = Arc::new(self.engine.prepare(decoded).map_err(failed)?);
        self.negative = Some((path, reading, negative.clone()));
        Ok(negative)
    }
}

/// The engine the phone holds: one GPU, the editor's engine and one apart for the strip, Prepare and export.
#[derive(uniffi::Object)]
pub struct Core {
    state: Mutex<State>,
    apart: Shared,
    previews: Arc<Mutex<Previews>>,
    support: PathBuf,
    counter: Counter,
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
        let preferences = oni_engine::preferences::Preferences::load(&support);
        preferences.auto_modes().make_current();
        oni_i18n::set(oni_engine::language::resolved(oni_i18n::Language::from_key(&language)));
        let device = Device::open()?;
        let engine = Engine::shared(&device);
        let apart = engine.apart().map_err(failed)?;
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let state = State { engine, store, folder: None, photos: Vec::new(), open: None, negative: None, flat: None };
        Ok(Arc::new(Core { state: Mutex::new(state), apart, previews: Arc::new(Mutex::new(Previews::default())), support, counter: Counter::default() }))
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
