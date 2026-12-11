//! The canvas: ONI's engine renders on a thread of its own, the display kernel encodes each render into an
//! IOSurface-backed texture, and GPUI's surface element samples it where it lies, no copy between the two.

use crate::ds::theme;
use gpui::{Bounds, ContentMask, Context, IntoElement, Pixels, Render, Window, canvas, div, fill, point, prelude::*, size};
use crate::ds::theme::px;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetIOSurface, kCVPixelBufferIOSurfacePropertiesKey, kCVPixelFormatType_32BGRA, kCVReturnSuccess,
};
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::{self, Device, Engine, Negative, Reading, View};
use oni_engine::viewport::{self, Viewport};
use oni_settings::PipelineSettings;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

mod behind;
mod loupe;
pub use loupe::Band;
use behind::{Behind, Latest, Whole, whole_of};

/// A CoreVideo buffer handed between the render thread and the interface; CoreVideo's retains are thread-safe.
#[derive(Clone)]
pub struct Buffer(pub CFRetained<CVPixelBuffer>);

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
}

/// A render landed: where it lies on the canvas, in drawable pixels, the buffer holding it, and the shown image's size
/// in full-resolution pixels, which the viewport reasons on.
pub struct Landed {
    /// The offer it renders, counted from one.
    pub seq: u64,
    pub path: String,
    pub buffer: Buffer,
    pub placed: (f64, f64, f64, f64),
    pub full: (f64, f64),
    /// The scan's own size in full-resolution pixels, before any crop or turn.
    pub scan: (f64, f64),
    /// The picture's count, when the render holds it whole and the last count is a 30 fps frame old.
    pub histogram: Option<oni_measure::histogram::Histogram>,
    /// Compare's before over the same region, laid at the same place.
    pub before: Option<Buffer>,
    /// The Per-Channel Levels' input, when its block asks it.
    pub levels: Option<oni_measure::histogram::Histogram>,
    pub loupe: Option<Band>,
    /// The file names no colour profile, `Some(true)` where it is grey.
    pub undeclared: Option<bool>,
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
}

impl Renderer {
    /// Starts the render thread; each render landed is sent on `landed`, each failure on `failed`.
    pub fn start(folders: Folders, landed: futures::channel::mpsc::UnboundedSender<Result<Landed, (String, String)>>) -> Renderer {
        let (slot, engine, proof) = (Arc::new(Slot::default()), Arc::new(std::sync::OnceLock::new()), folders.proof.clone());
        let (thread_slot, made) = (slot.clone(), engine.clone());
        std::thread::Builder::new()
            .name("canvas".into())
            .spawn(move || {
                let mut gpu = match Gpu::open(folders) {
                    Ok(gpu) => {
                        let _ = made.set(gpu.engine.clone());
                        gpu
                    }
                    Err(e) => {
                        let _ = landed.unbounded_send(Err((String::new(), e)));
                        return;
                    }
                };
                loop {
                    let (seq, job) = {
                        let mut held = thread_slot.job.lock().expect("slot");
                        while held.is_none() {
                            held = thread_slot.ready.wait(held).expect("slot");
                        }
                        held.take().expect("a job")
                    };
                    let rendered = gpu.render(seq, &job);
                    let short = matches!(rendered, Ok((_, true)));
                    if landed.unbounded_send(rendered.map(|(l, _)| l).map_err(|e| (job.path.clone(), e))).is_err() {
                        return;
                    }
                    gpu.behind(Latest { seq, job, short }, &thread_slot);
                }
            })
            .expect("canvas thread");
        Renderer { slot, seq: Arc::default(), engine, proof }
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

/// A texture the display kernel writes and GPUI samples, on one IOSurface.
pub(crate) struct Target {
    pub(crate) buffer: Buffer,
    pub(crate) texture: wgpu::Texture,
}

/// The engine, the display kernel and the targets, all on the render thread.
struct Gpu {
    device: Device,
    engine: render::Shared,
    display: display::Gpu,
    open: Option<(String, Reading, Arc<Negative>)>,
    /// The open photo's full resolution once a view reads past its preview or a stroke wants its patch, by its reading.
    whole: Whole,
    patches: PathBuf,
    behind: Behind,
    ring: Ring,
    befores: Ring,
    loupes: Ring,
    counted: Option<std::time::Instant>,
}

impl Gpu {
    fn open(folders: Folders) -> Result<Gpu, String> {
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
        let (whole, behind) = (Arc::default(), Behind::default());
        Ok(Gpu { device, engine, display, open: None, whole, patches: folders.patches, behind, ring: Ring::default(), befores: Ring::default(), loupes: Ring::default(), counted: None })
    }

    /// The photo decoded and laid on the GPU once, kept while the jobs name it under the same reading.
    fn negative(&mut self, job: &Job) -> Result<Arc<Negative>, String> {
        let reading = Reading::of(&job.settings);
        if let Some((path, read, n)) = &self.open
            && *path == job.path
            && *read == reading
        {
            return Ok(n.clone());
        }
        let decoded = render::decode(Path::new(&job.path), reading.clone())?;
        let negative = Arc::new(self.engine.prepare(decoded)?);
        self.open = Some((job.path.clone(), reading, negative.clone()));
        Ok(negative)
    }

    /// The job rendered and encoded, and whether it shows the preview stretched past its pixels for want of the full
    /// resolution.
    fn render(&mut self, seq: u64, job: &Job) -> Result<(Landed, bool), String> {
        let negative = self.negative(job)?;
        let reading = Reading::of(&job.settings);
        let whole = whole_of(&self.whole, &job.path, &reading);
        let size = (f64::from(job.size.0), f64::from(job.size.1));
        let laid = View { viewport: job.viewport, size, full: whole.clone(), coarse: false };
        let (source, placed) = self.engine.lock()?.resident(&negative, &job.settings, Some(&laid))?;
        let e = source.extent();
        let (buffer, texture) = self.ring.next(&self.device.device, (e.w, e.h))?;
        let k = Params { ground: display::ground(theme::canvas_codes()), ..Params::new(Screen::DisplayP3, e.w, e.h, seq as u32) };
        let k = crate::editor::stripes::laid(k, placed.as_ref().map(|p| (p.x, p.y, p.width)), e.w, job.size.1);
        let view = source.view().ok_or("a resident render is one texture")?;
        self.display.run(&self.device.device, &self.device.queue, view, &k, &texture);
        let before = self.before(&negative, job.reference.as_ref(), &laid, (seq, placed.as_ref().map(|p| (p.x, p.y, p.width)), job.size.1))?;
        // The histogram counts at 30 fps at most, on a render holding the whole picture.
        let due = self.counted.is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(33));
        let counting = due && placed.is_none_or(|p| p.whole) && self.display.count(&self.device.device, &self.device.queue, view, (e.w, e.h), Screen::DisplayP3, false, || {});
        let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
        let histogram = counting.then(|| self.display.histogram()).flatten();
        if histogram.is_some() {
            self.counted = Some(std::time::Instant::now());
        }
        let levels = if job.levels { self.engine.lock()?.inputs(&negative, &job.settings, false, [true, false]).and_then(|i| i.levels) } else { None };
        let loupe = self.loupe(&negative, whole.as_ref(), job, seq)?;
        let (w, h) = (f64::from(e.w), f64::from(e.h));
        let (path, scan) = (job.path.clone(), negative.full());
        let Some(p) = placed else { return Ok((Landed { seq, path, buffer, placed: (0.0, 0.0, w, h), full: (w, h), scan, histogram, before, levels, loupe, undeclared: negative.undeclared }, false)) };
        let ratio = f64::from(negative.size().0) / negative.full_width;
        let short = whole.is_none() && viewport::enlarged(job.viewport.effective_scale(p.full, size), ratio, p.at_full_resolution);
        Ok((Landed { seq, path, buffer, placed: (p.x, p.y, p.width, p.height), full: p.full, scan, histogram, before, levels, loupe, undeclared: negative.undeclared }, short))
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

/// Three targets of one size: one shown, one perhaps still read by a frame in flight, one written.
#[derive(Default)]
struct Ring {
    targets: Vec<Target>,
    size: (u32, u32),
    next: usize,
}

impl Ring {
    fn next(&mut self, device: &wgpu::Device, size: (u32, u32)) -> Result<(Buffer, wgpu::Texture), String> {
        if self.size != size || self.targets.is_empty() {
            // SAFETY: the device is wgpu's Metal device, alive as long as `device`.
            let raw = unsafe { device.as_hal::<wgpu::hal::api::Metal>() }.ok_or("a Metal device")?.raw_device().clone();
            self.targets = (0..3).map(|_| target(device, &raw, size)).collect::<Result<_, _>>()?;
            self.size = size;
        }
        let t = &self.targets[self.next];
        self.next = (self.next + 1) % self.targets.len();
        Ok((t.buffer.clone(), t.texture.clone()))
    }
}

/// An IOSurface-backed BGRA pixel buffer and the wgpu texture the display kernel writes into the same memory.
pub(crate) fn target(device: &wgpu::Device, raw: &Retained<ProtocolObject<dyn MTLDevice>>, (w, h): (u32, u32)) -> Result<Target, String> {
    // SAFETY: the key is a CoreVideo constant.
    let key: &CFString = unsafe { kCVPixelBufferIOSurfacePropertiesKey };
    let empty = CFDictionary::<CFString, CFString>::empty();
    let attrs = CFDictionary::<CFString, CFDictionary>::from_slices(&[key], &[empty.as_opaque()]);
    let mut out = std::ptr::null_mut();
    // Core Video lays a pixel buffer on an IOSurface in B, G, R, A order alone (kCVReturnInvalidPixelFormat for R, G, B, A).
    // SAFETY: the dimensions are positive and the output pointer writable.
    let status = unsafe {
        CVPixelBufferCreate(None, w as usize, h as usize, kCVPixelFormatType_32BGRA, Some(attrs.as_opaque()), std::ptr::NonNull::from(&mut out))
    };
    if status != kCVReturnSuccess {
        return Err(format!("CVPixelBufferCreate: {status}"));
    }
    // SAFETY: a successful create hands over a retained, non-null buffer.
    let buffer = unsafe { CFRetained::from_raw(std::ptr::NonNull::new(out).ok_or("no pixel buffer")?) };
    let surface = CVPixelBufferGetIOSurface(Some(&buffer)).ok_or("the buffer has no IOSurface")?;
    // SAFETY: a plain 2D descriptor of positive size.
    let desc = unsafe { MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(MTLPixelFormat::BGRA8Unorm, w as usize, h as usize, false) };
    desc.setUsage(MTLTextureUsage::ShaderWrite | MTLTextureUsage::ShaderRead);
    desc.setStorageMode(MTLStorageMode::Shared);
    let mtl = raw.newTextureWithDescriptor_iosurface_plane(&desc, &surface, 0).ok_or("no texture on the IOSurface")?;
    // SAFETY: the texture is the descriptor's, one layer and one level, and outlives nothing wgpu holds.
    let hal = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            mtl,
            wgpu::TextureFormat::Bgra8Unorm,
            MTLTextureType::Type2D,
            1,
            1,
            wgpu::hal::CopyExtent { width: w, height: h, depth: 1 },
            None,
        )
    };
    let desc = wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    // SAFETY: the hal texture matches the descriptor and starts uninitialised.
    let texture = unsafe { device.create_texture_from_hal::<wgpu::hal::api::Metal>(hal, &desc, wgpu::TextureUses::UNINITIALIZED) };
    Ok(Target { buffer: Buffer(buffer), texture })
}

/// The view showing the latest render landed, at its place on the canvas.
pub struct CanvasView {
    pub shown: Option<Landed>,
    /// The canvas in drawable pixels as last laid out, and the scale it was laid at.
    pub size: std::rc::Rc<std::cell::Cell<((u32, u32), f32)>>,
    /// Called on the interface thread when the canvas's size changes.
    pub resized: std::rc::Rc<dyn Fn((u32, u32), &mut gpui::App)>,
    /// When each render landed, which the benches read.
    pub landings: Vec<std::time::Instant>,
    /// Compare's split, a fraction of the canvas's width, none while Compare is off.
    pub split: Option<f32>,
    pub standing: crate::editor::stand_in::Standing,
}

impl CanvasView {
    pub fn landed(&mut self, mut l: Landed, cx: &mut Context<Self>) -> Option<oni_measure::histogram::Histogram> {
        let counted = l.histogram.take();
        crate::scripting::records::rec("landed", l.seq);
        self.standing.landed(&l.path);
        self.shown = Some(l);
        self.landings.push(std::time::Instant::now());
        cx.notify();
        counted
    }
}

impl Render for CanvasView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.as_ref().filter(|l| !self.standing.hides(&l.path)).map(|l| (l.buffer.clone(), l.placed, l.before.clone()));
        let over = self.standing.element(self.size.get(), window);
        let seq = self.shown.as_ref().map(|l| l.seq);
        let split = self.split;
        let laid = self.size.clone();
        let resized = self.resized.clone();
        // A view past fit renders its filters' margin beyond the canvas: clipped here, it never lies over the bar or panel.
        div().size_full().overflow_hidden().bg(theme::c(theme::CANVAS)).child(
            canvas(
                move |bounds: Bounds<Pixels>, window, cx| {
                    let s = window.scale_factor();
                    let px_size = ((f32::from(bounds.size.width) * s).round() as u32, (f32::from(bounds.size.height) * s).round() as u32);
                    if laid.get().0 != px_size {
                        laid.set((px_size, s));
                        resized(px_size, cx);
                    }
                },
                move |bounds, (), window, _cx| {
                    let Some((buffer, (x, y, w, h), before)) = shown else { return };
                    crate::scripting::records::rec("frame", seq.unwrap_or_default());
                    let s = f64::from(window.scale_factor());
                    // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
                    let at = point(bounds.origin.x + gpui::px((x / s) as f32), bounds.origin.y + gpui::px((y / s) as f32));
                    let laid = Bounds { origin: at, size: size(gpui::px((w / s) as f32), gpui::px((h / s) as f32)) };
                    let Some((before, split)) = before.zip(split) else { return window.paint_surface(laid, buffer.0) };
                    // The before left of the split, the photo as it stands right of it, one hairline between.
                    let cut = bounds.origin.x + bounds.size.width * split;
                    let left = Bounds::from_corners(bounds.origin, point(cut, bounds.bottom()));
                    let right = Bounds::from_corners(point(cut, bounds.origin.y), bounds.bottom_right());
                    window.with_content_mask(Some(ContentMask { bounds: left }), |w| w.paint_surface(laid, before.0));
                    window.with_content_mask(Some(ContentMask { bounds: right }), |w| w.paint_surface(laid, buffer.0));
                    let line = Bounds { origin: point(cut.floor(), bounds.origin.y), size: size(px(1.0), bounds.size.height) };
                    window.paint_quad(fill(line, theme::c(theme::TEXT)));
                },
            )
            .size_full(),
        )
        .children(over)
    }
}
