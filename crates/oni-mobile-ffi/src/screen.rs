//! The photo drawn on the phone's own surface, no pixel read back: the region the view shows, rendered at its scale by
//! one thread that takes the latest view asked, so a finger never waits behind a render it has moved past.

use crate::hand::{self, Detent, Felt, Hand};
use crate::stand_in::StandIns;
use crate::{Core, Done, Negatives, Picture, failed};
use oni_engine::display::{self, Params, Screen};
use oni_engine::latest::{Latest, Taken};
use oni_engine::render::{self, Device, Reading, Shared};
use oni_engine::viewport::{self, Viewport};
use oni_graph::Source;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

mod ahead;
mod framing;
mod glide;
mod heal;
mod look;
mod loupe;
mod painter;
mod rest;
mod screens;
mod surface;
mod viewing;
mod wholes;
#[cfg(test)]
mod tests;

pub use framing::{Bands, Bounds, Displayed, Mat};
use framing::*;
use glide::*;
use heal::{Healer, Healing};
pub(crate) use look::Turn;
pub use look::{View, Zoom};
pub(crate) use viewing::{Hold, Viewing};
use look::*;
use painter::*;
use rest::Rest;
pub(crate) use ahead::{Ahead, Neighbour};
pub(crate) use screens::Screens;
pub(crate) use wholes::Wholes;
pub(crate) use loupe::Square;
use wholes::build_wholes;
use surface::*;

/// The window's ground, ONI's canvas grey, as the sRGB code each channel holds.
const GROUND: f64 = 13.0 / 255.0;

/// What the screen is asked to show.
#[derive(Clone)]
struct Job {
    photo: u32,
    /// Shared with every view the hand asks of the same edit, so a gesture's event copies no settings.
    path: Arc<str>,
    settings: Arc<PipelineSettings>,
    /// Compare's reference, laid over the photo by `blend`, 0 to 1, while a finger holds it.
    before: Option<Arc<PipelineSettings>>,
    /// The control Compare's reference holds at rest, none for the photo before any edit.
    without: Option<String>,
    blend: f32,
    /// The split's seam in surface pixels and how far right of it the photo has come back, 0 to 1.
    split: Option<(f32, f32)>,
    /// The view as `Framing` reads it, inside the mat.
    viewport: Viewport,
    stage: Stage,
    /// The whole surface, in its pixels, which a photo past the stage is drawn over, under the bands.
    canvas: (f64, f64),
    mat: Mat,
    coarse: bool,
    /// A hand moves a control: the view stands, so its frames render the visible part alone.
    edit: bool,
    /// The view an animation carries this one to, whose picture is rendered ahead.
    to: Option<Viewport>,
    /// Its place among the frames asked, which `Frames` counts: set as it is asked.
    serial: u64,
    /// When the edit it shows was made; none for a frame that shows no new edit.
    edited: Option<Instant>,
    /// How many dust patches had landed as it was asked: a picture rendered before the last shows its dust still.
    patches: u64,
}

/// The frames asked and the last one the screen laid or gave up on, so the phone knows when an edit's frame is in.
#[derive(Default)]
struct Frames {
    asked: AtomicU64,
    painted: AtomicU64,
}

/// Compare's reference of `s`: control `without` alone at rest, or its dust still there, else the photo before any edit;
/// in the film and the white the photo is shown in, as both lie on one place.
fn reference(without: Option<&str>, s: &PipelineSettings) -> PipelineSettings {
    let before = match without {
        Some(crate::dust::KEY) => PipelineSettings { corrections: Vec::new(), ..s.clone() },
        Some(id) => oni_params::get(id).and_then(|p| p.rested(s)).unwrap_or_else(|| s.clone()),
        None => oni_core::compare::reference(s),
    };
    oni_core::compare::beside(before, s)
}

/// Told when a photo's first frame lands, so the screen lifts what stood in for it, and where each frame lays the photo.
#[uniffi::export(callback_interface)]
pub trait Watcher: Send + Sync {
    fn landed(&self, photo: u32);
    /// The first frame laid on a surface just attached, `width` by `height` pixels: what stood in for the photo while
    /// the surface changed may go.
    fn presented(&self, width: u32, height: u32);
    /// The photo laid on the screen anew: a zoom, a pan, an inset, a turn or another photo moved where it lies.
    fn displayed(&self, at: Displayed);
    /// The photos of a measured roll have all said their proportions over the base picked: `Core::lay_shared` lays them.
    fn shared(&self);
    /// What the screen or a write met that the person must see, in the system's own words.
    fn refused(&self, reason: String);
}

#[uniffi::export]
impl Core {
    /// Draws from now on `window`, a reference from `Native.window` the screen keeps, `width` by `height` pixels.
    pub fn attach(&self, window: u64, width: u32, height: u32) -> Done<()> {
        let window = Window(NonNull::new(window as *mut c_void).ok_or_else(|| failed(tr("No window.")))?);
        let s = &self.screens;
        // A window takes one swapchain at a time (ERROR_NATIVE_WINDOW_IN_USE_KHR): the one it holds goes first, the lock
        // kept so no frame is laid between. A frame that panicked holding it left a canvas this one replaces whole.
        let mut held = s.canvas.lock().unwrap_or_else(PoisonError::into_inner);
        s.canvas.clear_poison();
        *held = None;
        let handle = wgpu::rwh::RawWindowHandle::AndroidNdk(wgpu::rwh::AndroidNdkWindowHandle::new(window.0));
        let display = wgpu::rwh::RawDisplayHandle::Android(wgpu::rwh::AndroidDisplayHandle::new());
        // SAFETY: the window stays valid while the canvas holds its reference, dropped after the surface.
        let surface =
            unsafe { s.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(display), raw_window_handle: handle }) }
                .map_err(|e| failed(e.to_string()))?;
        let mut config = surface.get_default_config(&s.adapter, width.max(1), height.max(1)).ok_or_else(|| failed(tr("The screen cannot be drawn on.")))?;
        let caps = surface.get_capabilities(&s.adapter);
        // Eight bits a channel, the screen's own: a phone's compositor may show a float or 10-bit swapchain black.
        use wgpu::TextureFormat as F;
        if let Some(f) = [F::Rgba8Unorm, F::Bgra8Unorm, F::Rgba8UnormSrgb, F::Bgra8UnormSrgb].into_iter().find(|f| caps.formats.contains(f)) {
            config.format = f;
        }
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        // The newest frame replaces one still waiting for the screen, where the phone offers it: a notch never queues.
        config.present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) { wgpu::PresentMode::Mailbox } else { wgpu::PresentMode::Fifo };
        config.desired_maximum_frame_latency = 2;
        s.shown.store(0, Ordering::Relaxed);
        let srgb = config.format.is_srgb();
        if let Ok(mut info) = s.info.lock() {
            *info = format!(
                "{:?} {} · {:?} {:?} {}×{} · {:?}",
                s.adapter.get_info().backend,
                s.adapter.get_info().name,
                config.format,
                config.alpha_mode,
                width,
                height,
                caps.formats
            );
        }
        *held = Some(Canvas { surface, config, srgb, configured: false, fresh: true, _window: window });
        drop(held);
        s.view(|look| look.stage_on((f64::from(width), f64::from(height)), look.bands));
        s.tell();
        // The photo on show is drawn again on the new surface, its first frame awaited as a photo's just opened.
        if let Some(photo) = s.last.lock().ok().and_then(|l| l.as_ref().map(|j| j.photo)) {
            s.awaited.store(photo + 1, Ordering::Release);
        }
        s.again(false);
        Ok(())
    }

    /// The interface covers the surface's edges by `bands`, in its pixels: the photo is fitted whole in the stage left, on
    /// the same surface, rendered light until `settled`, and where it now lies is told.
    pub fn inset(&self, bands: Bands, settled: bool) {
        self.screens.view(|look| look.stage_on(look.canvas, bands));
        self.screens.tell();
        self.screens.again(!settled);
    }

    /// The photo laid on a canvas of `width` by `height` pixels that no surface shows, as the pictures the screen draws
    /// itself are: the view, `displayed` and `on_photo` then answer on it.
    pub fn stage(&self, width: u32, height: u32) {
        self.screens.view(|look| look.stage_on((f64::from(width), f64::from(height)), look.bands));
        self.screens.tell();
    }

    /// How far, in surface pixels, a pan follows the hand past an edge, at a third of its move.
    pub fn rubber(&self, reach: f64) {
        self.screens.view(|look| look.reach = reach.max(0.0));
    }

    /// The surface as configured and the frames laid on it, a line the screen shows while phones are checked.
    pub fn screen_info(&self) -> String {
        let info = self.screens.info.lock().map(|i| i.clone()).unwrap_or_default();
        format!("{} frames · {info}", self.screens.shown.load(Ordering::Relaxed))
    }

    /// The window let go, before its surface is destroyed; no frame is laid from then on, and the textures the last ones
    /// left idle go, off the interface thread as a render may hold the engine.
    pub fn detach(&self) {
        // The swapchain goes before Android destroys its window, whatever a frame left in the lock.
        *self.screens.canvas.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.screens.canvas.clear_poison();
        let engine = self.engine.clone();
        let _ = std::thread::Builder::new().name("idle".into()).spawn(move || engine.lock().map(|mut e| e.purge()));
    }

    /// Whether the app is on the screen: away from it no photo is read ahead, as each takes the memory just given back.
    pub fn in_view(&self, on: bool) {
        self.screens.viewing.holds(Hold::Away, !on);
    }

    /// Told each time a photo's first frame lands, a surface's first frame is laid, a frame moves the photo or the screen
    /// refuses.
    pub fn watch(&self, watcher: Box<dyn Watcher>) {
        if let Ok(mut w) = self.screens.watcher.lock() {
            *w = Some(watcher);
        }
    }

    /// A pinch of `zoom` about `x`, `y` and a drag of `dx`, `dy`, in screen pixels, light until `settle`, as the hand
    /// feels it: giving way past Fit and its stop and a pan past an edge, held on Fit and 100 %, each met told once.
    pub fn gesture(&self, zoom: f64, x: f64, y: f64, dx: f64, dy: f64) -> Felt {
        let mut felt = None;
        self.screens.view(|look| felt = Some(look.gesture(zoom, (x, y), (dx, dy))));
        self.screens.tell();
        self.screens.again(true);
        felt.unwrap_or(Felt { fitted: true, scale: 0.0, caught: None, bound: false, loose: false })
    }

    /// The view set whole, light until `settle`: `scale` (1 at 100 %, none fitted), the photo's point `cx`, `cy` from its
    /// top left at the stage's centre; `held` by an animation it reaches where a hand does, else it lies lawful.
    pub fn set_view(&self, scale: Option<f64>, cx: f64, cy: f64, held: bool) {
        self.screens.view(|look| look.set(scale, (cx, cy), held));
        self.screens.tell();
        self.screens.again(true);
    }

    /// The view shown, as `set_view` takes it.
    pub fn view(&self) -> View {
        self.screens.look().view()
    }

    /// The lawful view the one shown comes to rest at, as `set_view` takes it: no smaller than fitted, no deeper than its
    /// stop, every edge covered.
    pub fn rest(&self) -> View {
        self.screens.look().rest()
    }

    /// The finger lifted: the hand let go and the view rendered sharp.
    pub fn settle(&self) {
        self.screens.view(|look| (look.hand, look.to) = (None, None));
        self.screens.again(false);
    }

    /// A double tap: from fitted to 100 % about the tap, else fitted again.
    pub fn toggle_zoom(&self, x: f64, y: f64) {
        self.screens.view(|look| look.toggle((x, y)));
        self.screens.tell();
        self.screens.again(false);
    }

    /// Where a double tap at `x`, `y` takes the view, as `set_view` takes it, nothing moved: the phone carries it there.
    pub fn toggled(&self, x: f64, y: f64) -> View {
        let mut look = self.screens.look();
        look.toggle((x, y));
        look.view()
    }

    /// The last frame asked of the screen, counted from one: an edit's frame is in once `painted_frame` reaches it.
    pub fn asked_frame(&self) -> u64 {
        self.screens.frames.asked.load(Ordering::Acquire)
    }

    /// The last frame asked that the screen laid, or could not render, as `asked_frame` counts them.
    pub fn painted_frame(&self) -> u64 {
        self.screens.frames.painted.load(Ordering::Acquire)
    }

    /// How the photo is shown now: fitted to the screen or not, and its scale, 1 at 100 %.
    pub fn zoom(&self) -> Zoom {
        let look = self.screens.look();
        if look.full.0 <= 0.0 {
            return Zoom { fitted: true, scale: 0.0 };
        }
        Zoom { fitted: look.viewport.is_fitted(), scale: look.framing().scale(&look.viewport) }
    }

    /// The mat kept around the photo from now on: fitted inside it, which melts as it is zoomed.
    pub fn mat(&self, mat: Mat) {
        self.screens.view(|look| {
            look.mat = mat;
            look.framing().clamp(&mut look.viewport);
        });
        self.screens.tell();
        self.screens.again(false);
    }

    /// Where the view lays the photo now, as the watcher's `displayed` tells it; none before its first frame.
    pub fn displayed(&self) -> Option<Displayed> {
        self.screens.look().displayed()
    }

    /// Compare's reference, the photo before any edit, laid over it by `t`: 0 the photo alone, 1 the reference whole, a
    /// crossfade between, which a hand animates frame by frame while a finger holds the photo.
    pub fn compare(&self, t: f64) {
        self.screens.view(|look| look.compare = t.clamp(0.0, 1.0));
        self.screens.again(false);
    }

    /// A split of the photo at `seam`, its x in surface pixels whatever the zoom or turn, none to end it: left of it
    /// Compare's reference by `compare`'s share, right of it that share less `after`, 0 to 1, as the photo comes back.
    pub fn split(&self, seam: Option<f64>, after: f64) {
        self.screens.view(|look| look.split = seam.map(|x| (x, after.clamp(0.0, 1.0))));
        self.screens.again(false);
    }

    /// Compare's reference made of the photo with control `id` alone at rest, or as scanned with its dust where `id` is
    /// `dust`, none back to the photo before any edit; false, and nothing laid, where that control already stands at rest. No step, no sidecar written.
    pub fn compare_without(&self, id: Option<String>) -> bool {
        let rests = match id.as_deref() {
            None => true,
            Some(crate::dust::KEY) => !self.lock().settings().corrections.is_empty(),
            Some(id) => {
                let st = self.lock();
                st.path().is_ok() && oni_params::get(id).and_then(|p| p.rested(st.settings())).is_some()
            }
        };
        if rests {
            self.screens.view(|look| look.without = id);
            self.screens.again(false);
        }
        rests
    }

    /// Where the screen point `x`, `y` lies on the photo shown, in fractions from its top left; none off the photo.
    pub fn on_photo(&self, x: f64, y: f64) -> Option<Vec<f64>> {
        self.screens.look().on_photo((x, y)).map(|(fx, fy)| vec![fx, fy])
    }
}

impl Core {
    /// The open photo asked of the screen as its settings now stand.
    pub(crate) fn draw(&self) {
        self.draw_as(&self.lock(), |s| s.clone());
    }

    /// The open photo asked of the screen as `laid` makes its settings, before a step on the roll that writes them.
    pub(crate) fn draw_as(&self, st: &crate::State, laid: impl FnOnce(&PipelineSettings) -> PipelineSettings) {
        let Some(i) = st.open else { return };
        let Ok(path) = st.path() else { return };
        let (photo, settings, edit) = (i as u32, laid(st.settings()), st.store.holding());
        let look = self.screens.look();
        let before = look.compares().then(|| Arc::new(reference(look.without.as_deref(), &settings)));
        let (without, split) = (look.without.clone(), look.split());
        let (viewport, stage, canvas, mat) = (look.viewport, look.stage, look.canvas, look.mat);
        let (path, settings) = (Arc::from(path), Arc::new(settings));
        let blend = look.compare as f32;
        self.screens.ask(Job {
            photo, path, settings, before, without, blend, split, viewport, stage,
            canvas, mat, coarse: false, edit, to: None, serial: 0, edited: Some(Instant::now()), patches: 0,
        });
    }

    /// Another photo opened, of `full` pixels as its header reads them cut and turned by `turn`: the loupe kept where
    /// `keep` lets it, else fitted; its first frame awaited, then `ahead` made ready.
    pub(crate) fn opened(&self, index: u32, ahead: Ahead, full: Option<(f64, f64)>, turn: Turn, keep: bool) {
        self.screens.view(|look| {
            look.opened(index, full, turn, keep);
            look.compare = 0.0;
            look.split = None;
            look.without = None;
        });
        self.screens.tell();
        self.screens.awaited.store(index + 1, Ordering::Release);
        self.draw();
        // After the new job is the last: a full resolution still building for the photo left is then no longer wanted.
        self.screens.release();
        self.screens.read_ahead(ahead);
    }

    /// A roll opened: the view fitted, no photo's size known until one opens.
    pub(crate) fn unlooked(&self) {
        self.screens.view(|look| {
            look.viewport.fit();
            (look.full, look.photo, look.hand, look.told) = ((0.0, 0.0), None, None, None);
        });
    }
}
