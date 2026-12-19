//! The canvas: ONI's engine renders on a thread of its own, the display kernel encodes each render into an
//! IOSurface-backed texture, and GPUI's surface element samples it where it lies, no copy between the two.

use crate::ds::theme;
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::{self, Device, Engine, Negative, Reading, View};
use oni_engine::viewport::{self, Viewport};
use oni_settings::PipelineSettings;
use objc2_core_foundation::CFRetained;
use objc2_core_video::CVPixelBuffer;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

mod behind;
mod loupe;
mod marks;
pub(crate) mod pictures;
mod rest;
mod sheet;
mod target;
mod view;
pub mod walk;
pub use loupe::Band;
pub use pictures::{Pictures, scale_probe};
pub(crate) use pictures::scale as picture_scale;
pub use sheet::{Contact, Together};
#[cfg(test)]
pub(crate) use target::target;
pub use view::{CanvasView, Resized};
pub(crate) use view::Shown;
pub use behind::{Copied, Patched};
use behind::{Behind, Whole, whole_of};
use target::Ring;

/// A CoreVideo buffer handed between the render thread and the interface, and the corner of it a render wrote, in pixels;
/// CoreVideo's retains are thread-safe.
#[derive(Clone)]
pub struct Buffer(pub CFRetained<CVPixelBuffer>, pub (u32, u32));

impl Buffer {
    /// The render painted on `bounds`: the whole buffer laid at its scale from their corner, the rest masked off.
    pub fn paint(&self, window: &mut gpui::Window, bounds: gpui::Bounds<gpui::Pixels>) {
        let whole = (objc2_core_video::CVPixelBufferGetWidth(&self.0), objc2_core_video::CVPixelBufferGetHeight(&self.0));
        let (w, h) = (self.1.0.max(1) as f32, self.1.1.max(1) as f32);
        let laid = gpui::size(bounds.size.width * (whole.0 as f32 / w), bounds.size.height * (whole.1 as f32 / h));
        let surface = self.0.clone();
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |w| w.paint_surface(gpui::Bounds { origin: bounds.origin, size: laid }, surface));
    }
}

// SAFETY: a CVPixelBuffer is reference counted atomically and read-only once encoded.
unsafe impl Send for Buffer {}

/// What the canvas asks: the photo, its settings, the canvas in drawable pixels and the view over it.
#[derive(Clone)]
pub struct Job {
    pub path: String,
    pub settings: PipelineSettings,
    pub size: (u32, u32),
    pub viewport: Viewport,
    /// Compare's before, rendered beside the photo while Compare is on.
    pub reference: Option<PipelineSettings>,
    /// The Per-Channel Levels block is open: each render reads its input's histogram too.
    pub levels: bool,
    /// The Details loupe's band in drawable pixels and its ratio, while Details shows it.
    pub loupe: Option<((f64, f64), f64)>,
    /// A hand moves the view: rendered lighter, the sharp render asked once it rests.
    pub coarse: bool,
    /// The frames edited together, rendered as one contact sheet in the photo's place.
    pub sheet: Option<Together>,
}

/// A render landed: where it lies on the canvas, in drawable pixels, the buffer holding it, and the shown image's size
/// in full-resolution pixels, which the viewport reasons on.
pub struct Landed {
    /// The offer it renders, counted from one.
    pub seq: u64,
    pub path: String,
    pub buffer: Buffer,
    pub placed: (f64, f64, f64, f64),
    /// The view and the canvas's size `placed` was laid for, which the view now moves it from.
    pub view: (Viewport, (f64, f64)),
    pub full: (f64, f64),
    /// The scan's own size in full-resolution pixels, before any crop or turn.
    pub scan: (f64, f64),
    /// The preview's share of the frame's width and whether the full resolution was read: a zoom past that share
    /// shows the preview enlarged.
    pub enlarges: (f64, bool),
    /// The picture's count, when the render holds it whole and the last count is a 30 fps frame old.
    pub histogram: Option<oni_measure::histogram::Histogram>,
    /// Compare's before over the same region, laid at the same place.
    pub before: Option<Buffer>,
    /// The Per-Channel Levels' input, when its block asks it.
    pub levels: Option<oni_measure::histogram::Histogram>,
    pub loupe: Option<Band>,
    /// The file names no colour profile, `Some(true)` where it is grey.
    pub undeclared: Option<bool>,
    /// The contact sheet it shows, while frames are edited together.
    pub contact: Option<Contact>,
}

/// Where the engine reads the custom flat-field masks and the dust patches: the instance's own.
#[derive(Clone)]
pub struct Folders {
    pub support: PathBuf,
    pub patches: PathBuf,
    /// The export's space, every picture shown proofed in it as the export writes it.
    pub proof: oni_engine::proof::Wanted,
}

/// The latest job waiting, one at a time: a render in flight, the latest behind it, every older one dropped.
#[derive(Default)]
struct Slot {
    job: Mutex<Option<(u64, Job)>>,
    ready: Condvar,
}

/// The interface's side of the render thread.
#[derive(Clone)]
pub struct Renderer {
    slot: Arc<Slot>,
    seq: Arc<Mutex<u64>>,
    /// The engine, once the render thread has made it, which the tiles' engine is made beside.
    pub engine: Arc<std::sync::OnceLock<render::Shared>>,
    pub proof: oni_engine::proof::Wanted,
    /// Each patch made behind the renders, by its correction.
    pub patched: Patched,
    /// The frames together whose sources are decoded, and how many there are.
    pub together: Arc<Mutex<(usize, usize)>>,
    /// Photos rendered at the size their room shows them, beside the canvas.
    pub pictures: Pictures,
}

impl Renderer {
    /// Starts the render thread; each render landed is sent on `landed`, each failure on `failed`.
    pub fn start(folders: Folders, landed: futures::channel::mpsc::UnboundedSender<Result<Landed, (String, String)>>) -> Renderer {
        let (slot, engine, proof) = (Arc::new(Slot::default()), Arc::new(std::sync::OnceLock::new()), folders.proof.clone());
        let (thread_slot, made, patched) = (slot.clone(), engine.clone(), Patched::default());
        let (kept, together) = (patched.clone(), Arc::new(Mutex::new((0, 0))));
        let loaded = together.clone();
        std::thread::Builder::new()
            .name("canvas".into())
            .spawn(move || {
                let mut gpu = match Gpu::open(folders, kept, loaded) {
                    Ok(gpu) => {
                        let _ = made.set(gpu.engine.clone());
                        gpu
                    }
                    Err(e) => {
                        let _ = landed.unbounded_send(Err((String::new(), e)));
                        return;
                    }
                };
                gpu.serve(&thread_slot, &landed);
            })
            .expect("canvas thread");
        let pictures = Pictures::on(engine.clone());
        Renderer { slot, seq: Arc::default(), engine, proof, patched, together, pictures }
    }

    /// Offers a job, replacing any still waiting.
    pub fn offer(&self, job: Job) {
        if job.size.0 == 0 || job.size.1 == 0 {
            return;
        }
        let seq = {
            let mut s = self.seq.lock().expect("seq");
            *s += 1;
            *s
        };
        crate::scripting::records::rec("value", seq);
        *self.slot.job.lock().expect("slot") = Some((seq, job));
        self.slot.ready.notify_one();
    }
}

/// A render's sequence, its corner and width on the canvas and the canvas's height, in drawable pixels.
type Lay = (u64, Option<(f64, f64, f64)>, u32);

/// Negatives kept on the GPU: the open photo's and the two left last, about 50 MB each at the editor's size.
const KEPT: usize = 3;

/// The files the canvas decoded, which a check reads.
pub(crate) static DECODED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The engine, the display kernel and the targets, all on the render thread.
struct Gpu {
    device: Device,
    engine: render::Shared,
    display: display::Gpu,
    /// The negatives last rendered, the open photo's first: walking back to the photo left decodes nothing.
    open: Vec<(String, Reading, Arc<Negative>)>,
    /// The open photo's full resolution once a view reads past its preview or a stroke wants its patch, by its reading.
    whole: Whole,
    patches: PathBuf,
    behind: Behind,
    ring: Ring,
    befores: Ring,
    loupes: Ring,
    counted: Option<std::time::Instant>,
    rest: rest::Rest,
    sheet: sheet::Sources,
}

impl Gpu {
    fn open(folders: Folders, patched: Patched, together: Arc<Mutex<(usize, usize)>>) -> Result<Gpu, String> {
        let device = Device::open()?;
        let engine = Engine::shared(&device);
        {
            let mut e = engine.lock()?;
            e.support = Some(folders.support);
            e.caches = Some(folders.patches.clone());
            e.proof.wanted = Some(folders.proof);
        }
        // Every kernel compiled ahead of the hand, one variant at a time behind the renders: Metal builds a pipeline at its
        // first dispatch, which a first notch would otherwise wait on.
        let warm = engine.clone();
        std::thread::Builder::new().name("prewarm".into()).spawn(move || crate::app::starter::compile(|k| warm.prewarm_counted(k))).map_err(|e| e.to_string())?;
        let display = display::Gpu::writing(&device.device, wgpu::TextureFormat::Bgra8Unorm);
        let (whole, behind) = (Arc::default(), Behind::keeping(patched));
        let (ring, befores, loupes, sheet) = (Ring::default(), Ring::default(), Ring::default(), sheet::Sources::counting(together));
        Ok(Gpu { device, engine, display, open: Vec::new(), whole, patches: folders.patches, behind, ring, befores, loupes, counted: None, rest: Default::default(), sheet })
    }

    /// The photo decoded and laid on the GPU once, kept while the jobs name it under the same reading.
    fn negative(&mut self, job: &Job) -> Result<Arc<Negative>, String> {
        let reading = Reading::of(&job.settings);
        if let Some(i) = self.open.iter().position(|(path, read, _)| *path == job.path && *read == reading) {
            let kept = self.open.remove(i);
            let negative = kept.2.clone();
            self.open.insert(0, kept);
            return Ok(negative);
        }
        let decoded = render::decode(Path::new(&job.path), reading.clone())?;
        DECODED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let negative = Arc::new(self.engine.prepare(decoded)?);
        self.open.insert(0, (job.path.clone(), reading, negative.clone()));
        self.open.truncate(KEPT);
        Ok(negative)
    }

    /// The job rendered and encoded, and whether it shows the preview stretched past its pixels for want of the full
    /// resolution.
    fn render(&mut self, seq: u64, job: &Job) -> Result<(Landed, bool), String> {
        self.sheet.let_go();
        let negative = self.negative(job)?;
        let reading = Reading::of(&job.settings);
        let whole = whole_of(&self.whole, &job.path, &reading);
        let size = (f64::from(job.size.0), f64::from(job.size.1));
        let laid = View { viewport: job.viewport, size, full: whole.clone(), coarse: job.coarse, edit: false };
        let (source, placed) = self.engine.lock()?.resident(&negative, &job.settings, Some(&laid))?;
        let e = source.extent();
        let (buffer, texture) = self.ring.next(&self.device.device, (e.w, e.h))?;
        let k = Params { ground: display::ground(theme::canvas_codes()), ..Params::new(Screen::DisplayP3, e.w, e.h, seq as u32) };
        let k = crate::editor::stripes::laid(k, placed.as_ref().map(|p| (p.x, p.y, p.width)), e.w, job.size.1);
        let view = source.view().ok_or("a resident render is one texture")?;
        self.display.run(&self.device.device, &self.device.queue, view, &k, &texture);
        let before = self.before(&negative, job.reference.as_ref(), &laid, (seq, placed.as_ref().map(|p| (p.x, p.y, p.width)), job.size.1))?;
        // The histogram counts at 30 fps at most, on a sharp render holding the whole picture.
        let due = !job.coarse && self.counted.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(33));
        let counting = due && placed.is_none_or(|p| p.whole) && self.display.count(&self.device.device, &self.device.queue, view, (e.w, e.h), Screen::DisplayP3, || {});
        let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
        let histogram = counting.then(|| self.display.histogram()).flatten();
        if histogram.is_some() {
            self.counted = Some(std::time::Instant::now());
        }
        let levels = if job.levels { self.engine.lock()?.inputs(&negative, &job.settings, false, [true, false]).and_then(|i| i.levels) } else { None };
        let loupe = self.loupe(&negative, whole.as_ref(), job, seq)?;
        let (w, h) = (f64::from(e.w), f64::from(e.h));
        let (path, scan, view) = (job.path.clone(), negative.full(), (job.viewport, size));
        let undeclared = negative.undeclared;
        let Some(p) = placed else {
            let enlarges = (1.0, true);
            return Ok((Landed { seq, path, buffer, placed: (0.0, 0.0, w, h), view, full: (w, h), scan, enlarges, histogram, before, levels, loupe, undeclared, contact: None }, false));
        };
        let enlarges = (f64::from(negative.size().0) / negative.full_width, p.at_full_resolution);
        let short = whole.is_none() && viewport::enlarged(job.viewport.effective_scale(p.full, size), enlarges.0, enlarges.1);
        Ok((Landed { seq, path, buffer, placed: (p.x, p.y, p.width, p.height), view, full: p.full, scan, enlarges, histogram, before, levels, loupe, undeclared, contact: None }, short))
    }

    /// Compare's before on the after's view, encoded beside it; none drops the one the engine keeps.
    /// `at` is the after's sequence, place and canvas height, which the before's stripes lie on.
    fn before(&mut self, negative: &Negative, reference: Option<&PipelineSettings>, laid: &View, at: Lay) -> Result<Option<Buffer>, String> {
        let (seq, placed, height) = at;
        let Some(source) = self.engine.lock()?.before(negative, reference, Some(laid))? else { return Ok(None) };
        let e = source.extent();
        let (buffer, texture) = self.befores.next(&self.device.device, (e.w, e.h))?;
        let k = Params { ground: display::ground(theme::canvas_codes()), ..Params::new(Screen::DisplayP3, e.w, e.h, seq as u32) };
        let k = crate::editor::stripes::laid(k, placed, e.w, height);
        let view = source.view().ok_or("a before is one texture")?;
        self.display.run(&self.device.device, &self.device.queue, view, &k, &texture);
        Ok(Some(buffer))
    }
}
