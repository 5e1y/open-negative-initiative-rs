//! The phone's editor: one roll at a time, its Prepare, its photos and their settings, over the desktop's engine and
//! sidecars, so a roll edited on the phone opens on the desktop as it was left. Kotlin reaches it through UniFFI.

uniffi::setup_scaffolding!();

mod asked;
mod canister;
mod export;
mod exports;
mod glyph;
mod hand;
mod loose;
mod orient;
mod panel;
mod paste;
mod prepare;
mod roll;
mod screen;
mod weight;
mod window;

pub use canister::canister;
pub use exports::{ExportRecord, FrameMark, Mark};
pub use panel::{Block, Control, Entry, Key};
pub use export::{ExportFailure, Exported};
pub use prepare::{PrepareFailure, PrepareFault};
pub use roll::{BaseProbe, Brand, Extent, Film, Photo, Roll, Stock, Whites, Window};
pub use hand::{Detent, Felt};
pub use orient::Orientation;
pub use paste::CopiedSettings;
pub use weight::Weights;
pub use screen::{Bands, Bounds, Displayed, Mat, View, Watcher, Zoom};

use oni_core::EditorStore;
use oni_core::store::Archive;
use oni_engine::render::{self, Device, Engine, Negative, Previews, Reading, Shared};
use oni_settings::PipelineSettings;
use oni_settings::frame::FlatField;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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

/// Where the frame a step waits on stands; an export says it, Prepare never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, uniffi::Enum)]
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

/// How far a long step has gone: `done` frames of `total` are written, and the earliest frame in flight is at `stage`. A
/// step running is `begun` once its first frame is being read: before, it reads what the whole roll needs first.
#[derive(uniffi::Record)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub running: bool,
    pub begun: bool,
    pub stage: Stage,
    /// The photo, by its roll index, whose `stage` is told: an export's earliest frame in flight; none for Prepare.
    pub at: Option<u32>,
}

/// A frame Prepare has measured: its photo, its negative as the measure read it, and whether it voted for the roll.
#[derive(uniffi::Record, Clone)]
pub struct Measured {
    pub photo: u32,
    pub negative: Option<Picture>,
    pub voted: bool,
}

/// The longest side of a measured frame's picture: a film strip's frame and the hero shown while the next is read.
const MEASURED_SIDE: usize = 480;

/// A linear light, held to 0…1, as the sRGB screen's 8-bit code.
pub(crate) fn srgb_code(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (e * 255.0).round() as u8
}

/// A measure's tile, linear and premultiplied, as the sRGB screen shows it, reduced by whole blocks to `MEASURED_SIDE`.
pub(crate) fn shown(tile: &oni_measure::tiles::Picture) -> Option<Picture> {
    let (w, h) = (tile.width, tile.height);
    if w == 0 || h == 0 || tile.pixels.len() != w * h {
        return None;
    }
    let k = w.max(h).div_ceil(MEASURED_SIDE).max(1);
    let (sw, sh) = (w / k, h / k);
    let mut rgba = Vec::with_capacity(sw * sh * 4);
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = [0.0f32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    let p = tile.pixels[(y * k + dy) * w + x * k + dx];
                    sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
                }
            }
            let n = (k * k) as f32;
            let a = sum[3] / n;
            let un = |c: f32| if a > 0.0 { c / n / a } else { 0.0 };
            rgba.extend([srgb_code(un(sum[0])), srgb_code(un(sum[1])), srgb_code(un(sum[2])), 255]);
        }
    }
    Some(Picture::of((rgba, sw, sh)))
}

#[derive(Default)]
pub(crate) struct Counter {
    /// Prepare's frames in the order they were measured.
    measured: Mutex<Vec<Measured>>,
    done: AtomicU32,
    total: AtomicU32,
    running: AtomicBool,
    /// An export runs, whose frames this counter counts.
    exporting: AtomicBool,
    /// A Prepare runs, measuring the roll without holding the state.
    preparing: AtomicBool,
    /// The step's first frame is being read.
    begun: AtomicBool,
    stop: AtomicBool,
    /// Prepare ends its reading at the next frame and writes the roll from the frames read.
    commit: AtomicBool,
    /// The furthest stage each frame of the step has reached, and since when.
    stages: Mutex<Vec<Frame>>,
    /// An export's frames in the order they landed, each its photo's roll index.
    exported: Mutex<Vec<u32>>,
    /// Each frame's photo, by its roll index, where the step names them.
    photos: Mutex<Vec<u32>>,
    /// Seconds spent in decoding, rendering, encoding and writing, summed over the frames.
    spent: Mutex<[f64; 4]>,
}

/// A frame of a step: the furthest stage it has reached, since when, and whether it has landed.
#[derive(Clone, Copy)]
struct Frame {
    stage: Stage,
    since: Option<std::time::Instant>,
    landed: bool,
}

impl Counter {
    fn begin(&self, total: usize) {
        self.begin_on(total, Vec::new());
    }

    /// A step over `total` frames, frame `i` being photo `photos[i]` of the roll where given.
    fn begin_on(&self, total: usize, photos: Vec<u32>) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total as u32, Ordering::Relaxed);
        self.stop.store(false, Ordering::Relaxed);
        self.commit.store(false, Ordering::Relaxed);
        *self.stages.lock().unwrap_or_else(|e| e.into_inner()) = vec![Frame { stage: Stage::Waiting, since: None, landed: false }; total];
        self.exported.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.photos.lock().unwrap_or_else(|e| e.into_inner()) = photos;
        *self.spent.lock().unwrap_or_else(|e| e.into_inner()) = [0.0; 4];
        self.measured.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.begun.store(false, Ordering::Relaxed);
        self.running.store(true, Ordering::Relaxed);
    }

    /// A frame of the step is being read.
    fn reading(&self) {
        self.begun.store(true, Ordering::Relaxed);
    }

    /// Frame `frame` has entered `stage`; frames overlap, so a stage never goes back.
    fn reached(&self, frame: usize, stage: Stage) {
        self.reading();
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
            (at.stage, at.since) = (at.stage.max(stage), Some(std::time::Instant::now()));
        }
    }

    /// Frame `frame` is on disk: its last stage's time is counted, and its photo told in the order frames land.
    fn landed(&self, frame: usize) {
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
            at.landed = true;
        }
        if let Some(photo) = self.photos.lock().unwrap_or_else(|e| e.into_inner()).get(frame) {
            self.exported.lock().unwrap_or_else(|e| e.into_inner()).push(*photo);
        }
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// The photos landed from the `since`-th on.
    fn landed_since(&self, since: u32) -> Vec<u32> {
        self.exported.lock().unwrap_or_else(|e| e.into_inner()).iter().skip(since as usize).copied().collect()
    }

    fn close(&self, at: &mut Frame) {
        let slot = match at.stage {
            Stage::Waiting => None,
            Stage::Decoding => Some(0),
            Stage::Rendering => Some(1),
            Stage::Encoding => Some(2),
            Stage::Writing => Some(3),
        };
        if let (Some(i), Some(since)) = (slot, at.since.take()) {
            self.spent.lock().unwrap_or_else(|e| e.into_inner())[i] += since.elapsed().as_secs_f64();
        }
    }

    fn spent(&self) -> Vec<f64> {
        self.spent.lock().unwrap_or_else(|e| e.into_inner()).to_vec()
    }

    /// Frames overlap and land out of order: the stage told is the earliest frame's that has begun and not landed, else
    /// the earliest waiting one's.
    fn read(&self) -> Progress {
        let done = self.done.load(Ordering::Relaxed);
        let (frame, stage) = {
            let stages = self.stages.lock().unwrap_or_else(|e| e.into_inner());
            let open = || stages.iter().enumerate().filter(|(_, f)| !f.landed);
            let earliest = open().find(|(_, f)| f.stage != Stage::Waiting).or_else(|| open().next());
            earliest.map_or((None, Stage::Waiting), |(i, f)| (Some(i), f.stage))
        };
        let at = frame.and_then(|i| self.photos.lock().unwrap_or_else(|e| e.into_inner()).get(i).copied());
        let running = self.running.load(Ordering::Relaxed);
        Progress { done, total: self.total.load(Ordering::Relaxed), running, begun: running && self.begun.load(Ordering::Relaxed), stage, at }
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

/// About 50 MB each at the editor's size.
const KEPT: usize = 3;

impl Negatives {
    /// `path` as `reading` reads it, decoded once; a caller asking while another decodes it waits for that decode.
    pub fn of(&self, engine: &Shared, path: &str, reading: Reading) -> Result<Arc<Negative>, String> {
        // The list is held only to find or lay the photo's slot, so a clear or another photo never waits on a decode.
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
                let decoded = render::decode(Path::new(path), reading.clone()).map_err(|e| e.to_string())?;
                engine.prepare(decoded).map(Arc::new).map_err(|e| e.to_string())
            })
            .clone();
        // A refused decode is not kept: the next ask reads the file again.
        if made.is_err() {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|(.., s)| !Arc::ptr_eq(s, &slot));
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
    state: Mutex<State>,
    /// The editor's engine and photos again, so memory handed back (`trim`) never waits on a step holding `state`.
    engine: Shared,
    negatives: Negatives,
    /// The open roll's photos again, so a preview or a place is read while a step holds `state`.
    paths: Mutex<Vec<String>>,
    apart: Shared,
    previews: Arc<Mutex<Previews>>,
    support: PathBuf,
    counter: Counter,
    screens: screen::Screens,
    /// The open photo's whole decode laid on `apart` while its export is chosen.
    laid: Arc<Mutex<Option<Laid>>>,
    /// Why the last Prepare wrote no roll.
    prepare_failure: Mutex<Option<prepare::PrepareFailure>>,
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
            paths: Mutex::default(),
            apart,
            previews: Arc::new(Mutex::new(Previews::default())),
            support,
            counter: Counter::default(),
            screens,
            laid: Arc::default(),
            prepare_failure: Mutex::default(),
        }))
    }

    /// How far Prepare or an export has gone.
    pub fn progress(&self) -> Progress {
        self.counter.read()
    }

    /// The frames Prepare has measured from the `since`-th on, in the order they were: the screen asks only what it lacks.
    pub fn measured(&self, since: u32) -> Vec<Measured> {
        self.counter.measured.lock().unwrap_or_else(|e| e.into_inner()).iter().skip(since as usize).cloned().collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_begun_from_its_first_frame_read_to_its_end() {
        let counter = Counter::default();
        counter.begin(3);
        assert!(counter.read().running && !counter.read().begun, "a roll's setup is no frame");
        counter.reading();
        assert!(counter.read().begun);
        counter.running.store(false, Ordering::Relaxed);
        assert!(!counter.read().begun, "an ended step is begun no more");
        // Twin: the next step starts unbegun, never on the last one's state.
        counter.begin(2);
        assert!(!counter.read().begun);
        counter.reached(0, Stage::Decoding);
        assert!(counter.read().begun, "an export's frame reaching a stage is read");
    }

    #[test]
    fn an_export_tells_its_photos_as_they_land_and_its_earliest_frame_in_flight() {
        let counter = Counter::default();
        // Three frames, photos 4, 7 and 9 of the roll; frames 1 and 2 run ahead of frame 0.
        counter.begin_on(3, vec![4, 7, 9]);
        assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Waiting));
        counter.reached(1, Stage::Rendering);
        counter.reached(2, Stage::Writing);
        assert_eq!((counter.read().at, counter.read().stage), (Some(7), Stage::Rendering), "the earliest begun frame");
        counter.landed(2);
        counter.reached(0, Stage::Decoding);
        assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Decoding));
        counter.landed(1);
        assert_eq!(counter.read().done, 2);
        let shared = counter.landed_since(0);
        assert_eq!(shared, vec![9, 7], "in the order they landed");
        assert_eq!(counter.landed_since(1), vec![7], "only what the screen lacks");
        // Twin: the frame at `done` read as the one in flight is frame 2, already landed.
        let done = counter.read().done as usize;
        let by_done = counter.stages.lock().unwrap()[done];
        assert!(by_done.landed && by_done.stage == Stage::Writing);
        // Prepare names no photo.
        counter.begin(2);
        assert_eq!(counter.read().at, None);
        assert!(counter.landed_since(0).is_empty());
    }

    #[test]
    fn a_measured_tile_is_shown_halved_in_blocks_on_the_srgb_curve() {
        // A linear grey of 0.2158 is the sRGB code 128; one red pixel in four at 0.856 lifts the block's red to code 165.
        let (w, h) = (960, 482);
        let lit = |i: usize| (i / w) % 2 == 0 && (i % w) % 2 == 0;
        let pixels = (0..w * h).map(|i| [if lit(i) { 0.856 } else { 0.2158 }, 0.2158, 0.2158, 1.0]).collect();
        let tile = oni_measure::tiles::Picture { width: w, height: h, pixels };
        let shown = shown(&tile).expect("a picture");
        assert_eq!((shown.width, shown.height), (480, 241));
        assert_eq!(&shown.rgba[..4], &[165, 128, 128, 255]);
        // Twin: the block's mean written as a plain byte, off the curve, is another code.
        assert_ne!(shown.rgba[1], (0.2158f32 * 255.0).round() as u8);
    }
}

/// A check that cannot run here says so; where `ONI_REQUIRE_GPU` is set, on a machine that has one, it fails instead.
#[cfg(test)]
pub(crate) fn skipped(what: &str) {
    assert!(std::env::var_os("ONI_REQUIRE_GPU").is_none(), "{what}");
    println!("{what}");
}
