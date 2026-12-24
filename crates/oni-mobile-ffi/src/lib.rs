//! The phone's editor: one roll at a time, its Prepare, its photos and their settings, over the desktop's engine and
//! sidecars, so a roll edited on the phone opens on the desktop as it was left. Kotlin reaches it through UniFFI.

uniffi::setup_scaffolding!();

mod asked;
mod behind;
mod canister;
mod counter;
mod dust;
mod export;
mod exports;
mod glyph;
mod hand;
mod loose;
mod orient;
mod pace;
mod stand_in;
mod panel;
mod paste;
mod prepare;
mod roll;
mod screen;
mod sheet;
mod strips;
mod weight;
mod window;

pub use canister::canister;
pub use counter::{Act, Doing, Measured, Progress, Stage};
pub use dust::{Dust, Touched};
pub use exports::{ExportRecord, FrameMark, Mark};
pub use panel::{Block, Control, Entry, Key};
pub use export::{ExportFailure, Exported};
pub use prepare::{PrepareFailure, PrepareFault};
pub use roll::{BaseProbe, Brand, Extent, Film, Photo, Roll, Stock, Whites, Window};
pub use hand::{Detent, Felt};
pub use orient::Orientation;
pub use paste::CopiedSettings;
pub use strips::Strip;
pub use weight::Weights;
pub use window::FilmFormat;
pub use screen::{Bands, Bounds, Displayed, Mat, View, Watcher, Zoom};

pub(crate) use counter::{Counter, shown, srgb_code};
use oni_core::EditorStore;
use oni_core::auto::Modes;
use oni_core::balance::Auto;
use oni_core::store::Archive;
use oni_engine::prepare::window_found::Scanned;
use oni_engine::render::{self, Device, Engine, Negative, Previews, Reading, Shared};
use oni_settings::PipelineSettings;
use oni_settings::frame::FlatField;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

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

/// A picture on the sRGB screen: its RGBA bytes, rows top first, premultiplied as Android's ARGB_8888 reads them;
/// every picture but a canister is opaque, where the two conventions agree.
#[derive(uniffi::Record, Clone)]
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

/// The open roll and photo, behind the one lock every edit takes.
pub(crate) struct State {
    pub engine: Shared,
    pub store: EditorStore,
    pub folder: Option<PathBuf>,
    pub photos: Vec<String>,
    pub open: Option<usize>,
    pub negatives: Negatives,
    /// The flat-field the next Prepare reads through, and the roll's photo it is when it lies in the roll.
    pub flat: Option<(Option<usize>, FlatField)>,
    /// Where each photo's bare film lies on its scan, by its path, once it was picked or looked for.
    pub bases: std::collections::HashMap<String, roll::Place>,
    /// The tone each roll's bare film was guessed to hold by its Prepare, by its folder, while no hand confirmed it.
    pub guessed: std::collections::HashMap<PathBuf, [f32; 3]>,
}

impl State {
    pub fn path(&self) -> Done<String> {
        self.open.and_then(|i| self.photos.get(i).cloned()).ok_or_else(|| failed(oni_i18n::tr("No photo is open.")))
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
pub(crate) struct Negatives(Arc<Mutex<Vec<(String, Reading, Decoding)>>>);

/// A photo's decode, made once by its first caller: the others asking for it wait on it, never on the list.
type Decoding = Arc<OnceLock<Result<Arc<Negative>, String>>>;

/// The bytes the decodes kept on disk take at most: a roll of 38 at 24 MP, which the system clears when it runs short.
pub(crate) const DECODES_KEPT: u64 = 1_400_000_000;

/// The bytes the photos' reduced copies take at most, 8 MB each: two rolls, which the system clears when it runs short.
const COPIES_KEPT: u64 = 600_000_000;

/// The open photo, the four around it laid ahead and the one just left: about 21 MB each at the editor's size.
const KEPT: usize = 6;

impl Negatives {
    /// `path` as `reading` reads it, decoded once; a caller asking while another decodes it waits for that decode.
    pub fn of(&self, engine: &Shared, path: &str, reading: Reading) -> Result<Arc<Negative>, String> {
        // The list is held only to find or lay the photo's slot, so a clear or another photo never waits on a decode.
        let mut mine = false;
        let slot = {
            let mut open = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let at = open.iter().position(|(p, r, _)| p == path && *r == reading);
            let kept = match at {
                Some(i) => open.remove(i),
                None => (path.to_string(), reading.clone(), Decoding::default()),
            };
            let slot = kept.2.clone();
            open.insert(0, kept);
            open.truncate(KEPT);
            slot
        };
        let made = slot
            .get_or_init(|| {
                mine = true;
                let decoded = render::decode(Path::new(path), reading.clone()).map_err(|e| e.to_string())?;
                render::copies::keep_of(Path::new(path), &reading, &decoded);
                engine.prepare(decoded).map(Arc::new).map_err(|e| e.to_string())
            })
            .clone();
        // A refused decode is not kept: the next ask reads the file again.
        if made.is_err() {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|(.., s)| !Arc::ptr_eq(s, &slot));
            // Another thread's, called off with the work it was for, is not this caller's answer.
            if !mine {
                return self.of(engine, path, reading);
            }
        }
        made
    }

    pub fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// The engine the phone holds: one GPU, the editor's engine and one apart for the strip, Prepare and export.
#[derive(uniffi::Object)]
pub struct Core {
    state: Arc<Mutex<State>>,
    /// The editor's engine and photos again, so memory handed back (`trim`) never waits on a step holding `state`.
    engine: Shared,
    negatives: Negatives,
    /// The open roll's photos again, so a preview or a place is read while a step holds `state`.
    paths: Mutex<Vec<String>>,
    /// The open roll as its camera scanned it, which each photo's window is found by.
    scanned: Mutex<Scanned>,
    apart: Shared,
    previews: Arc<Mutex<Previews>>,
    stand_ins: stand_in::StandIns,
    /// The folder keeping the single photos while they are open, which names their pictures; none for a roll.
    loose: Mutex<Option<PathBuf>>,
    support: PathBuf,
    counter: Counter,
    screens: screen::Screens,
    behind: behind::Behind,
    /// The proportions read again over a base picked on a measured roll.
    again: Mutex<Vec<roll::together::Again>>,
    /// The launch's compiling of every kernel, until `warmed` waits on it.
    warming: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// The open photo's whole decode laid on `apart` while its export is chosen.
    laid: Arc<Mutex<Option<Laid>>>,
    /// The photo `laid` is wanted for, none once let go: a decode under way for another keeps nothing.
    readied: Arc<Mutex<Option<PathBuf>>>,
    /// Why the last Prepare wrote no roll.
    prepare_failure: Mutex<Option<prepare::PrepareFailure>>,
    /// The dust last found, on the photo it was read on.
    found: Mutex<Option<dust::Found>>,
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
            // LibRaw's OpenMP workers sleep as a region ends, never spinning every core past a decode while a hand works.
            std::env::set_var("KMP_BLOCKTIME", "0");
        }
        oni_engine::migration::support(&support);
        // A sidecar of an earlier format asks its original for the camera matrix its base was read through.
        oni_engine::migration::facts::install(&support);
        oni_decode::cache::keep_in(caches.join("Decodes"), DECODES_KEPT);
        render::copies::keep_in(caches.join("Copies"), COPIES_KEPT);
        let patches = oni_engine::patches::instance(&caches, &support);
        oni_engine::measuring::set_folders(&support, Some(patches.clone()));
        // The phone has no console: the engine's log is a file in the support folder, a panic's words in it.
        let _ = oni_engine::timing::open_file(&oni_engine::timing::log_path(&support));
        oni_engine::timing::keep_panics();
        let preferences = oni_engine::preferences::Preferences::load(&support);
        // The phone opens a photo on Original, no balance laid until a hand asks one; Auto White Point stays (owner's call).
        Modes { balance: Some(Auto::Original), ..preferences.auto_modes() }.make_current();
        oni_i18n::set(oni_engine::language::resolved(oni_i18n::Language::from_key(&language)));
        // No Android driver keeps the kernels it compiled: the app does, or every launch compiles them again.
        oni_graph::keep_kernels_in(caches.join("Kernels"));
        let device = Device::open()?;
        let engine = Engine::shared(&device);
        engine.lock()?.caches = Some(patches.clone());
        let apart = engine.apart().map_err(failed)?;
        // Every kernel compiled ahead of the first photo, one variant at a time behind the renders.
        let warm = engine.clone();
        let warming = std::thread::Builder::new().name("prewarm".into()).spawn(move || {
            warm.prewarm();
            if let Err(e) = oni_graph::keep_kernels() {
                oni_engine::timing::line(&format!("the kernels are not kept: {e}"));
            }
        });
        let negatives = Negatives::default();
        let previews: Arc<Mutex<Previews>> = Arc::default();
        let stand_ins = stand_in::StandIns { engine: apart.clone(), previews: previews.clone(), support: support.clone() };
        let screens = screen::Screens::new(&device, engine.clone(), negatives.clone(), stand_ins.clone(), patches);
        let mut store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        // A photo opens only once prepared: no Undo may leave the open one, or its roll, unprepared.
        store.never_undone_past(oni_engine::prepare::stands);
        store.keep_channels_apart();
        let (bases, guessed) = Default::default();
        let state = State { engine: engine.clone(), store, folder: None, photos: Vec::new(), open: None, negatives: negatives.clone(), flat: None, bases, guessed };
        Ok(Arc::new(Core {
            state: Arc::new(Mutex::new(state)),
            engine,
            negatives,
            paths: Mutex::default(),
            scanned: Mutex::default(),
            apart,
            previews,
            stand_ins,
            loose: Mutex::default(),
            support,
            counter: Counter::default(),
            screens,
            behind: behind::Behind::started(),
            again: Mutex::default(),
            warming: Mutex::new(warming.ok()),
            laid: Arc::default(),
            readied: Arc::default(),
            prepare_failure: Mutex::default(),
            found: Mutex::default(),
        }))
    }

    /// How far Prepare or an export has gone.
    pub fn progress(&self) -> Progress {
        self.counter.read()
    }

    /// What the engine does now under a hand that waits; none when no such work runs. Never waits on it.
    pub fn doing(&self) -> Option<Doing> {
        let asked = self.screens.asking.last().and_then(|i| self.paths.lock().unwrap_or_else(|e| e.into_inner()).get(i as usize).cloned());
        self.counter.told(asked.and_then(|p| oni_decode::share(std::path::Path::new(&p))))
    }

    /// The frames Prepare has measured from the `since`-th on, in the order they were: the screen asks only what it lacks.
    pub fn measured(&self, since: u32) -> Vec<Measured> {
        self.counter.measured.lock().unwrap_or_else(|e| e.into_inner()).iter().skip(since as usize).cloned().collect()
    }

    /// Those frames let go, once no screen shows them; a step still running keeps its own.
    pub fn forget_measured(&self) {
        if !self.counter.running.load(Ordering::Relaxed) {
            self.counter.measured.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
    }

    /// The photos an export has landed from the `since`-th on, by their roll index, in the order they landed.
    pub fn exported(&self, since: u32) -> Vec<u32> {
        self.counter.landed_since(since)
    }

    /// The language readouts and labels speak from now on, "en", "fr" or "es", as `new` takes it.
    pub fn set_language(&self, language: String) {
        oni_i18n::set(oni_engine::language::resolved(oni_i18n::Language::from_key(&language)));
    }

    /// Stops Prepare or an export at its next frame.
    pub fn stop(&self) {
        self.counter.stop.store(true, Ordering::Relaxed);
    }

    /// Prepare stops reading at its next frame and writes the roll from the frames measured so far, every frame on it.
    pub fn commit(&self) {
        self.counter.commit.store(true, Ordering::Relaxed);
    }

    /// Writes every edit not on its disk now, the open photo's and those a write refused on photos left; the first refusal.
    pub fn flush(&self) -> Option<String> {
        let mut st = self.lock();
        let flushed = st.store.flush();
        let refused = flushed.or(st.store.retry_unsaved(None));
        // Told here, a refusal answers for no later step.
        if refused.is_some() {
            st.store.failure = None;
        }
        refused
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
    /// Waits for every kernel to be compiled: a measure's, never the screen's.
    pub fn warmed(&self) {
        let warming = self.warming.lock().unwrap_or_else(|e| e.into_inner()).take();
        let _ = warming.map(std::thread::JoinHandle::join);
    }

    pub(crate) fn scanned(&self) -> Scanned {
        self.scanned.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A check that cannot run here says so; where `ONI_REQUIRE_GPU` is set, on a machine that has one, it fails instead.
#[cfg(test)]
pub(crate) fn skipped(what: &str) {
    assert!(std::env::var_os("ONI_REQUIRE_GPU").is_none(), "{what}");
    println!("{what}");
}
