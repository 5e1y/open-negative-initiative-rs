//! The engine: the GPU device, the pipeline on it, its gate, and the frame kept as its preview.

use super::*;
use crate::viewport::Viewport;

mod inputs;
pub use inputs::InputHistograms;
mod kept;
pub(crate) use kept::{inputs_of, patches_for};
#[cfg(test)]
mod dedust_inquiry;
#[cfg(test)]
pub(crate) use kept::INPUTS_KEPT;
use kept::Kept;
use oni_pipeline::corrections::PatchKey;
pub mod prewarm;
pub use prewarm::Kernels;
mod tiles;
pub use tiles::Laid;
mod view;
mod scans;
mod originals;
mod edge;
use edge::rebuilt_edge;
pub use view::AHEAD;
use view::FULL_SCANS;

/// A frame's preview, resident on the GPU, and the full frame it was reduced from.
pub struct Negative {
    pub preview: Source,
    pub full_width: f64,
    /// Read off the decode, as the reduction rounds the preview's height to its own grid.
    pub full_height: f64,
    pub undeclared: Option<bool>,
    /// The photo's grain arrangement, its decode's.
    pub seed: [u32; 2],
}

impl Negative {
    pub fn size(&self) -> (u32, u32) {
        let e = self.preview.extent();
        (e.w, e.h)
    }

    /// The full-resolution frame the preview stands for.
    pub fn full(&self) -> (f64, f64) {
        (self.full_width, self.full_height)
    }

    /// The image `settings` show of the full frame, cut and turned, in its pixels: what a view's scale reasons on.
    pub fn shown(&self, settings: &PipelineSettings) -> (f64, f64) {
        shown(self.full(), settings)
    }
}

/// The image `settings` show of a frame of `full` pixels, cut and turned: with `oni_decode::full_size`, a photo's
/// shown size read from its header alone.
pub fn shown(full: (f64, f64), settings: &PipelineSettings) -> (f64, f64) {
    // Stage 0's cut on the full frame's own grid: the preview's, scaled up, is a few pixels off 1:1.
    let whole = Rect::new(0, 0, full.0.round() as u32, full.1.round() as u32);
    let cut = oni_pipeline::geometry::extent(&settings.geometry, whole, 1.0);
    (f64::from(cut.w), f64::from(cut.h))
}

/// A wgpu device the whole app shares: the render graph, the display kernel and the window's canvas.
pub struct Device {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Device {
    /// The process's one GPU (`oni_graph::gpu`): the high-performance adapter at its own limits.
    pub fn open() -> Result<Device, String> {
        let oni_graph::Gpu { instance, adapter, device, queue } = oni_graph::gpu().map_err(|e| e.to_string())?;
        // Logged, not raised: a surface reconfigure that loses a race keeps its old size until the next frame.
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| crate::timing::line(&format!("wgpu error: {e}"))));
        Ok(Device { instance, adapter, device, queue })
    }
}

/// The pipeline and the graph it records on, one per app, shared by the canvas and the thumbnails.
pub struct Engine {
    pub(super) graph: Graph,
    pipeline: Pipeline,
    /// The open frame reduced to the canvas, and the halvings it was reduced from.
    fitted: view::Fitting,
    /// Laid after the pipeline on every render the editor shows, never on an export.
    pub proof: crate::proof::Proofing,
    /// Where the custom flat-field masks are kept, and those read lately.
    pub support: Option<PathBuf>,
    custom: HashMap<String, Kept<CustomFlatField>>,
    /// Where the dust patches are kept, and those read lately.
    pub caches: Option<PathBuf>,
    patches: HashMap<PatchKey, Kept<Source>>,
    /// Counts the renders reading masks and patches, which date each one's last use.
    reads: u64,
    /// `Negative.measure` and `measureSmall` of the preview whose id leads: what the input
    /// histograms read, the small one under the hand.
    measures: Option<(u64, Source, Source)>,
    /// The last levels and curves readings, kept while what enters each stage holds.
    read: [Option<inputs::Read>; 2],
    /// The canvas render's stage results the next notch starts from.
    cache: oni_graph::Cache,
}

/// The engine every thread shares.
#[derive(Clone)]
pub struct Shared(Arc<Gated>);

pub(crate) struct Gated {
    engine: Mutex<Engine>,
    /// The threads waiting for the engine, which a background job gives way to between its steps.
    wanted: std::sync::atomic::AtomicUsize,
    uploader: oni_graph::Uploader,
}

/// The engine, locked by one thread.
pub struct EngineGuard<'a>(MutexGuard<'a, Engine>);

impl Deref for EngineGuard<'_> {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.0
    }
}

impl DerefMut for EngineGuard<'_> {
    fn deref_mut(&mut self) -> &mut Engine {
        &mut self.0
    }
}

impl Shared {
    /// Waits for the engine; the gate is passed at each submission, so a reconfigure waits one, never a whole render.
    pub fn lock(&self) -> Result<EngineGuard<'_>, String> {
        let _wait = oni_settings::waits::wait("Shared::lock");
        self.0.wanted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let locked = self.0.engine.lock();
        self.0.wanted.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        // A panic under the lock leaves only views and caches half written, all derived: they are forgotten and the
        // next render starts from the negative, so one failed frame never disables every later render.
        Ok(EngineGuard(locked.unwrap_or_else(|poisoned| {
            let mut engine = poisoned.into_inner();
            engine.trim();
            self.0.engine.clear_poison();
            crate::timing::line("engine: a render panicked; its views are forgotten");
            engine
        })))
    }

    /// Waits until no other thread waits for the engine: the mutex is not fair, and a job relocking at
    /// once would keep the window waiting for all its steps.
    pub(crate) fn give_way(&self) {
        while self.0.wanted.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The decode laid on the GPU beside the engine, band by band through the gate: a 24 MP upload
    /// holds the engine about 100 ms, which every render asked meanwhile would wait.
    pub fn upload(&self, l: &Linear) -> Result<Source, String> {
        self.0.uploader.upload(l.width as u32, l.height as u32, &l.pixels).map_err(|e| e.to_string())
    }

    /// `Engine::prepare` with the upload outside the engine.
    pub fn prepare(&self, decoded: Decoded) -> Result<Negative, String> {
        self.prepare_keeping(decoded).map(|(negative, _)| negative)
    }

    /// `prepare`, and the decode laid as it is when it was the frame's full resolution, so the full
    /// frame costs no second decode.
    pub(crate) fn prepare_keeping(&self, decoded: Decoded) -> Result<(Negative, Option<Source>), String> {
        let source = self.upload(&decoded.linear)?;
        let (w, h) = (decoded.linear.width, decoded.linear.height);
        drop(decoded.linear);
        let full = (w as f64 == decoded.full_width).then(|| source.clone());
        Ok((self.lock()?.reduce(source, (w, h), (decoded.full_width, decoded.undeclared, decoded.seed))?, full))
    }

    /// A frame's full-resolution decode laid on the GPU as it is, for a zoom past the preview.
    pub fn full(&self, decoded: Decoded) -> Result<Source, String> {
        self.upload(&decoded.linear)
    }

    /// An engine of its own on this one's device, reading the same masks and patches: a long job renders beside the
    /// editor, whose renders then wait one submission, never a whole frame.
    pub fn apart(&self) -> Result<Shared, String> {
        let (graph, support, caches) = {
            let e = self.lock()?;
            let (device, queue) = e.device();
            (Graph::from_device(device, queue, e.adapter().to_owned(), oni_graph::TEXTURE_SIDE), e.support.clone(), e.caches.clone())
        };
        let mut engine = Engine::with(graph);
        engine.support = support;
        engine.caches = caches;
        Ok(Engine::gated(engine))
    }
}

/// The bytes a reader's graph keeps idle: its reads are not on the hand's path.
const READER_IDLE: u64 = 64 << 20;

/// A graph of its own on the process's one GPU, so a reader keeps its textures apart from the canvas's.
pub fn graph() -> Option<Graph> {
    let mut graph = Graph::new().ok()?;
    graph.idle_budget(READER_IDLE);
    Some(graph)
}

impl Engine {
    pub fn on(d: &Device) -> Engine {
        let info = d.adapter.get_info();
        let name = format!("{} ({:?})", info.name, info.backend);
        Engine::with(Graph::from_device(d.device.clone(), d.queue.clone(), name, oni_graph::TEXTURE_SIDE))
    }

    fn with(graph: Graph) -> Engine {
        Engine {
            graph,
            pipeline: Pipeline::new(),
            fitted: Default::default(),
            proof: Default::default(),
            support: None,
            custom: HashMap::new(),
            caches: None,
            patches: HashMap::new(),
            reads: 0,
            measures: None,
            read: [None, None],
            cache: oni_graph::Cache::frontier(),
        }
    }

    pub fn shared(d: &Device) -> Shared {
        Engine::gated(Engine::on(d))
    }

    fn gated(engine: Engine) -> Shared {
        let uploader = engine.graph.uploader();
        Shared(Arc::new(Gated { engine: Mutex::new(engine), wanted: Default::default(), uploader }))
    }

    /// The graph and the pipeline, for a render the canvas never shows: an export reads them unproofed.
    pub fn parts(&mut self) -> (&mut Graph, &mut Pipeline) {
        (&mut self.graph, &mut self.pipeline)
    }

    pub fn device(&self) -> (wgpu::Device, wgpu::Queue) {
        self.graph.device()
    }

    pub fn stats(&self) -> oni_graph::Stats {
        self.graph.stats()
    }

    pub fn adapter(&self) -> &str {
        &self.graph.adapter
    }

    /// The decode laid on the GPU, reduced by Lanczos to the preview side, its edge rebuilt and
    /// rendered once, so a notch starts from resident pixels.
    pub fn prepare(&mut self, decoded: Decoded) -> Result<Negative, String> {
        let l = decoded.linear;
        let source = self.graph.upload_half(l.width as u32, l.height as u32, &l.pixels).map_err(|e| e.to_string())?;
        drop(l.pixels);
        self.reduce(source, (l.width, l.height), (decoded.full_width, decoded.undeclared, decoded.seed))
    }

    /// The laid decode of `size` reduced to the preview, its edge rebuilt and rendered once.
    pub fn reduce(&mut self, source: Source, size: (usize, usize), (full_width, undeclared, seed): (f64, Option<bool>, [u32; 2])) -> Result<Negative, String> {
        let mut image = Image::new(&source);
        let long = size.0.max(size.1);
        if long > PREVIEW_SIDE {
            image = image.lanczos(PREVIEW_SIDE as f64 / long as f64);
        }
        let preview = self.graph.materialise_half(&rebuilt_edge(image)).map_err(|e| e.to_string())?;
        drop(source);
        self.graph.purge();
        let full_height = full_width * size.1 as f64 / size.0.max(1) as f64;
        Ok(Negative { preview, full_width, full_height, undeclared, seed })
    }

    /// `RawDecode.linear` at the preview's side as pixels: the decode reduced and its edge rebuilt
    /// as a frame's preview is, read back whole.
    pub fn preview_pixels(&mut self, decoded: Decoded) -> Result<Linear, String> {
        let negative = self.prepare(decoded)?;
        let image = Image::new(&negative.preview);
        let region = image.extent();
        let pixels = self.graph.render(&image, region, None).map_err(|e| e.to_string())?;
        Ok(Linear { width: region.w as usize, height: region.h as usize, pixels })
    }

    /// A frame's full-resolution decode laid on the GPU as it is, for a zoom past the preview.
    pub fn full(&mut self, decoded: Decoded) -> Result<Source, String> {
        let l = decoded.linear;
        self.graph.upload_half(l.width as u32, l.height as u32, &l.pixels).map_err(|e| e.to_string())
    }

    /// `Pipeline.apply` on the preview, reduced first to a long side of `side` when given: a thumbnail's often, its
    /// grain drawn for itself, the canvas's plate kept for its own photo.
    pub fn render(&mut self, negative: &Negative, settings: &PipelineSettings, side: Option<usize>) -> Result<Linear, String> {
        let (w, h) = negative.size();
        let scale = side.map_or(1.0, |s| (s as f64 / w.max(h) as f64).min(1.0));
        let request = Request { scale, full_width: Some(negative.full_width), ..Request::default() };
        self.read_custom(settings);
        let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, None);
        let image = self.pipeline.image(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
        let image = self.proof.laid(&mut self.graph, image, settings)?;
        let region = image.extent();
        let pixels = self.graph.render(&image, region, None).map_err(|e| e.to_string())?;
        Ok(Linear { width: region.w as usize, height: region.h as usize, pixels })
    }

    /// `Pipeline.correctionSource` read back where a search for `c` looks: the decoded scan at full resolution with
    /// every other correction healed, those of its own gesture awaiting their patch marked, never a gain, and the scan's size.
    pub(crate) fn search_region(&mut self, full: &Source, settings: &PipelineSettings, c: &oni_settings::frame::Correction) -> Result<(crate::heal::Region, (f64, f64)), String> {
        let mut others = settings.clone();
        others.corrections.retain(|other| other.id != c.id);
        self.read_custom(&others);
        let inputs = Inputs { patches: patches_for(&self.patches, &others), ..Inputs::default() };
        let healed = self.pipeline.patched(&mut self.graph, Image::new(full), &others, 1.0, &inputs).map_err(|e| e.to_string())?;
        let e = healed.extent();
        let size = (f64::from(e.w), f64::from(e.h));
        let win = crate::heal::search_window(c, size.0, size.1);
        let region = Rect::new(e.x + win[0] as i32, e.y + win[1] as i32, win[2] as u32, win[3] as u32);
        let pixels = self.graph.render(&healed, region, None).map_err(|e| e.to_string())?;
        let r = crate::heal::Region {
            x: win[0] as i64,
            y: win[1] as i64,
            width: region.w as usize,
            height: region.h as usize,
            pixels,
            frame_width: size.0,
            frame_height: size.1,
            awaited: vec![],
        };
        Ok((r.awaiting(oni_pipeline::corrections::laid_with(&settings.corrections, c).filter(|other| !inputs.patches.contains_key(&other.id))), size))
    }

    /// `Pipeline.framed` read back whole at full resolution, the patches already made laid: what auto
    /// De-dust reads, so a second reading no longer sees what the first healed. Rows top first.
    pub fn framed_whole(&mut self, full: &Source, settings: &PipelineSettings) -> Result<(usize, Vec<[f32; 4]>), String> {
        self.read_custom(settings);
        let inputs = inputs_of(&self.patches, &self.custom, settings, [0, 0], None);
        let framed = self.pipeline.framed(&mut self.graph, Image::new(full), settings, 1.0, &inputs).map_err(|e| e.to_string())?;
        let e = framed.extent();
        let pixels = self.graph.render(&framed, e, None).map_err(|e| e.to_string())?;
        self.graph.purge();
        Ok((e.w as usize, pixels))
    }

    /// `Pipeline.framed` on the preview, the whole frame reduced to a long side of `side`: the scan healed, evened and
    /// framed, never inverted, as Prepare shows a frame.
    pub fn framed(&mut self, negative: &Negative, settings: &PipelineSettings, side: usize) -> Result<Linear, String> {
        let (w, h) = negative.size();
        self.read_custom(settings);
        let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, None);
        let scale = f64::from(w) / negative.full_width.max(1.0);
        let image = self.pipeline.framed(&mut self.graph, Image::new(&negative.preview), settings, scale, &inputs).map_err(|e| e.to_string())?;
        let k = side as f64 / f64::from(w.max(h).max(1));
        let image = if k < 1.0 { rebuilt_edge(image.lanczos(k)) } else { image };
        let region = image.extent();
        let pixels = self.graph.render(&image, region, None).map_err(|e| e.to_string())?;
        Ok(Linear { width: region.w as usize, height: region.h as usize, pixels })
    }

    /// The pipeline on the full-resolution frame FIRST, the region second, since
    /// the neighbourhood radii index on the incoming extent; kept on the GPU for the display kernel,
    /// `None` on an unlaid band.
    pub fn loupe(
        &mut self,
        (full, seed): (&Source, [u32; 2]),
        settings: &PipelineSettings,
        viewport: &Viewport,
        drawable: (f64, f64),
        magnification: f64,
    ) -> Result<Option<(Source, Rect)>, String> {
        self.read_custom(settings);
        let inputs = inputs_of(&self.patches, &self.custom, settings, seed, None);
        let image = self.pipeline.image(&mut self.graph, full, settings, &Request::default(), &inputs).map_err(|e| e.to_string())?;
        let image = self.proof.laid(&mut self.graph, image, settings)?;
        let Some(zone) = crate::loupe::region(image.extent(), viewport, drawable, magnification) else { return Ok(None) };
        let source = self.graph.materialise_region(&image, zone).map_err(|e| e.to_string())?;
        Ok(Some((source, zone)))
    }

    /// Frees the textures a search left idle.
    pub fn purge(&mut self) {
        self.graph.purge();
    }

    /// Everything the canvas keeps past the frame it holds, for a system short of memory: the renders, halvings and
    /// scans kept for a pan, the masks and patches read, and the idle textures; the next render makes each again.
    pub fn trim(&mut self) {
        self.fitted = Default::default();
        self.cache = oni_graph::Cache::frontier();
        self.measures = None;
        self.read = [None, None];
        self.custom.clear();
        self.patches.clear();
        self.graph.purge();
    }

    /// Forgets a patch, so the next render and input reading read it again from the cache.
    pub fn forget_patch(&mut self, key: PatchKey) {
        self.patches.remove(&key);
    }

    /// `Pipeline.apply` unproofed on the scan of `seed`'s photo, with the canvas's masks and patches: an export's render.
    pub fn unproofed(&mut self, source: &Source, seed: [u32; 2], settings: &PipelineSettings, request: &Request) -> Result<Image, String> {
        self.read_custom(settings);
        let inputs = inputs_of(&self.patches, &self.custom, settings, seed, None);
        self.pipeline.image(&mut self.graph, source, settings, request, &inputs).map_err(|e| e.to_string())
    }
}
