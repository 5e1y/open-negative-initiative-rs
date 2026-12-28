//! The automatic keys on the graph: a frame's roll, Auto White Balance and the base pick, each read
//! in front of the stage it writes, never off the screen.

use crate::filter_balance::{self, filtered, unlit};
use crate::histogram::Histogram;
use crate::pipette;
use crate::reader::{Copy, Laying, Reader, on_graph};
use crate::roll::{self, Measured};
use crate::truncate::{Stage, truncated};
use crate::window::sheet_reads;
use oni_core::balance::{self, Outcome};
use oni_graph::{Graph, Image, Source};
use oni_pipeline::Pipeline;
use oni_pipeline::resident::{Files, Resident};
use oni_settings::blocks::Gains;
use oni_settings::cg::{self, Point};
use oni_settings::frame::Geometry;
use oni_settings::PipelineSettings;
use std::path::Path;
use std::sync::Mutex;

fn at_gains(s: &PipelineSettings, stops: [f32; 3]) -> PipelineSettings {
    let mut probe = s.clone();
    probe.gains.stops = stops;
    probe
}

/// The frame's Classic as its roll measures it, read in front of the levels.
pub fn roll_measured(r: &mut Reader, copy: Copy, path: &str, s: &PipelineSettings) -> Option<Measured> {
    roll::measured(path, s, |stops| r.reading(copy, &at_gains(s, stops), Stage::Levels).histogram)
}

/// The frame's high tails, each channel's, as its roll would count them; `None` where a channel is too flat to place.
pub fn high_tails(r: &mut Reader, copy: Copy, path: &str, s: &PipelineSettings) -> Option<[f32; 3]> {
    roll_measured(r, copy, path, s).map(|m| m.tails.map(|t| t[1]))
}

/// A slide read at rest gains through its window, what the roll's screen sums; `None` for a blank
/// slide: no cell of it holds a colour, every one black or clipped.
pub fn slide_read(r: &mut Reader, copy: Copy, start: &PipelineSettings) -> Option<Histogram> {
    let read = r.reading(copy, &at_gains(start, [Gains::BASE; 3]), Stage::Levels);
    read.cells.iter().any(crate::slide_gains::usable).then_some(read.histogram)
}

/// The frame under given filters as the balance reads it.
fn filtered_raster(r: &mut Reader, copy: Copy, s: &PipelineSettings, filters: [f32; 3]) -> Option<(usize, usize, Vec<[f32; 4]>)> {
    let mut t = s.clone();
    filtered(&mut t, filters);
    r.balance_raster(copy, &t)
}

fn taken(raster: &[[f32; 4]], keeping: fn([f32; 3]) -> bool) -> Vec<bool> {
    raster.iter().map(|p| keeping([p[0], p[1], p[2]])).collect()
}

/// The frame's light under given filters, as FFCC reads it on the pixels `keeping` takes there, green 1.
pub fn light(r: &mut Reader, copy: Copy, s: &PipelineSettings, filters: [f32; 3], keeping: fn([f32; 3]) -> bool) -> Option<[f32; 3]> {
    let (w, h, raster) = filtered_raster(r, copy, s, filters)?;
    crate::ffcc::model().light(w, h, &raster, &taken(&raster, keeping))
}

/// The balance's filters by Newton on the frame before Lighting and its paper (`unlit`), until FFCC reads its light grey:
/// FFCC's prior holds each reading short of the cast, which the walk makes up step by step.
pub fn filters(r: &mut Reader, copy: Copy, s: &PipelineSettings, keeping: fn([f32; 3]) -> bool) -> Option<[f32; 3]> {
    if s.is_monochrome() {
        return Some([0.0; 3]);
    }
    let base = unlit(s);
    // Each step reads the pixels `keeping` takes unfiltered: chosen again under each filter, a walk wins by filtering
    // them away, a night under sodium lamps then read on 2 % of its frame.
    let kept = taken(&filtered_raster(r, copy, &base, [0.0; 3])?.2, keeping);
    filter_balance::filters(false, |f| {
        let (w, h, raster) = filtered_raster(r, copy, &base, f)?;
        crate::ffcc::model().light(w, h, &raster, &kept)
    })
}

/// The balance's outcome: a negative on no roll is first measured as a roll of one; a slide is read as
/// it stands, never given a roll (owner's call), and a digital photo on its film's own reference.
pub fn balance_outcome(r: &mut Reader, copy: Copy, path: &str, s: &PipelineSettings) -> Option<Outcome> {
    let (reference, referenced) = match &s.roll_reference {
        Some(own) => (Some(own.clone()), s.clone()),
        None if !s.mode.is_measured() => (None, s.clone()),
        None => {
            let frame = roll_measured(r, copy, path, s)?;
            let roll = roll::combined(&[frame], s.mode, None)?;
            let on = balance::written(&roll, s);
            (Some(roll), on)
        }
    };
    let filters = filters(r, copy, &referenced, filter_balance::witness)?;
    Some(Outcome { reference, filters })
}

/// The settings `outcome` reads: what its walk renders, Lighting and its own filters at rest and every stage past its
/// reading laid at rest as `truncated` lays them, then what nothing renders; a press or a look moves no fingerprint.
pub(crate) fn balance_inputs(s: &PipelineSettings) -> PipelineSettings {
    let mut read = truncated(&unlit(s), Stage::ManualCurves);
    filtered(&mut read, [0.0; 3]);
    let rest = PipelineSettings::default();
    PipelineSettings {
        // At no dose the sharpening's radius and halo show nothing.
        sharpen: rest.sharpen,
        // What the press and Lighting's Auto write, and what is read past the render or never.
        balance_filters: None,
        balance_mode: None,
        balance_method: None,
        auto_white_point: None,
        paper_correction: rest.paper_correction,
        manual_order: None,
        film: None,
        ..read
    }
}

/// FNV-1a on 128 bits: the same text gives the same print in every build and on every system.
fn fnv(bytes: &[u8]) -> String {
    let mut h: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for b in bytes {
        h ^= u128::from(*b);
        h = h.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    format!("{h:032x}")
}

/// What a kept outcome is valid for: the reading's code (`build.rs`), `facts` the host says of the
/// files the frame reads (its original, passes, mask and patches), and the settings the reading reads.
pub fn balance_fingerprint(s: &PipelineSettings, facts: &str) -> String {
    fnv(format!("{}\n{facts}\n{:?}", env!("ONI_READING_CODE"), balance_inputs(s)).as_bytes())
}

/// `balance_fingerprint` for a frame's part in its roll (`roll_measured`): its look and the reference it stands on move
/// no print, as neither is read.
pub fn roll_fingerprint(s: &PipelineSettings, facts: &str) -> String {
    let read = truncated(&balance_inputs(s), Stage::Levels);
    fnv(format!("roll\n{}\n{facts}\n{read:?}", env!("ONI_READING_CODE")).as_bytes())
}

/// The automatic key's outcome: on a sheet standing on its roll, each frame read alone through its own
/// window and the mean laid, as a press over the whole roll averaged would.
pub fn outcome(r: &mut Reader, copy: Copy, path: &str, s: &PipelineSettings) -> Option<Outcome> {
    let (Some(grid), Some(_)) = (&s.sheet, &s.roll_reference) else {
        return balance_outcome(r, copy, path, s);
    };
    // Each read is already what the frame's window reads: read whole, its margin never left out a second time.
    let mut frame = s.clone();
    frame.sheet = None;
    frame.geometry = Geometry::default();
    frame.corrections = Vec::new();
    frame.geometry.measure_window = Some(oni_settings::geometry::read_as(frame.geometry.crop));
    let e = copy.source.extent();
    let extent = cg::Rect::new(0.0, 0.0, f64::from(e.w), f64::from(e.h));
    let mut found = Vec::new();
    for cell in sheet_reads(grid, &extent) {
        let Ok(cut) = r.graph.materialise_region(&Image::new(copy.source), on_graph(e, &cell)) else { continue };
        if let Some(o) = balance_outcome(r, Copy { source: &cut, full_width: None }, path, &frame) {
            found.push(o);
        }
    }
    balance::averaged(&found).into_iter().next()
}

/// The bare film's frame: the start it is measured from, stripped of its framing, gains and dust.
pub fn bare(start: &PipelineSettings) -> PipelineSettings {
    let mut bare = start.clone();
    bare.geometry = Geometry::default();
    bare.gains = Gains::default();
    bare.corrections = Vec::new();
    bare
}

/// A frame as a pick of the bare film reads it, before the levels, under the key that names its file, its decode and the
/// settings it was rendered on.
type Picked = (String, std::sync::Arc<crate::plane::Plane>);

/// A file decoded on the CPU: linear Rec. 2020 pixels, and the full width of the frame they came from.
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
    pub full_width: f64,
}

/// Decodes a file as its settings ask: primaries converted, the encoding of a file naming no profile.
pub type Decode = dyn Fn(&Path, &PipelineSettings) -> Result<Decoded, String> + Send + Sync;

/// The long side of the preview, the copy the measuring one is reduced from.
pub const PREVIEW_SIDE: f64 = 2000.0;

/// What a decode reads besides the path, the file's own state included, so a measuring copy is
/// reused only for the same read of the same bytes.
pub type Reading = dyn Fn(&Path, &PipelineSettings) -> String + Send + Sync;

/// Measuring copies kept, the one asked longest ago let go first: the open frame and one more, 21 MB each at 1400 px.
const KEPT: usize = 2;

/// How far a disc may read from a picked bare film and still stand on it: the decode it was picked on reads it again
/// within 0.0002 of the window; another decode, an older engine's, lies farther and is never taken for it.
pub const BASE_FOUND: f32 = 0.001;

/// The key on files: each decoded as the app decodes it, reduced to its preview then to the
/// measuring side, then read on a graph of its own.
pub struct Measurer {
    engine: Mutex<Engine>,
    /// Apart from the engine: a pick on a frame already read never waits on a reading under way.
    picked: Mutex<Option<Picked>>,
    decode: Box<Decode>,
    reading: Box<Reading>,
}

struct Engine {
    graph: Graph,
    pipeline: Pipeline,
    /// The last copies made, keyed by path and reading, newest last.
    kept: Vec<(String, std::sync::Arc<Source>, f64)>,
    resident: Resident,
}

impl Measurer {
    pub fn new(graph: Graph, decode: Box<Decode>, reading: Box<Reading>) -> Measurer {
        Measurer { engine: Mutex::new(Engine { graph, pipeline: Pipeline::new(), kept: Vec::new(), resident: Resident::default() }), picked: Mutex::new(None), decode, reading }
    }

    /// Every reading laid with the custom mask and dust patches its frame names, read from `files`.
    pub fn laying(self, files: std::sync::Arc<dyn Files>) -> Measurer {
        self.engine().resident = Resident::new(files);
        self
    }

    /// The engine, past a reading that panicked holding it: its copies and inputs dropped, so the
    /// next reading starts clean rather than every press finding nothing for the rest of the session.
    fn engine(&self) -> std::sync::MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|poisoned| {
            self.engine.clear_poison();
            let mut e = poisoned.into_inner();
            e.kept.clear();
            e.resident = std::mem::take(&mut e.resident).emptied();
            e.graph.purge();
            e
        })
    }

    /// The copies kept, the frame a pick reads and what its readings laid let go: each is made again at its next reading.
    pub fn trim(&self) {
        *self.picked.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        let e = &mut *self.engine();
        e.kept.clear();
        e.resident = std::mem::take(&mut e.resident).emptied();
        e.pipeline.trim();
        e.graph.purge();
    }

    /// What its graph has done and holds.
    pub fn stats(&self) -> oni_graph::Stats {
        self.engine().graph.stats()
    }

    /// The preview, then the measuring copy, each edge rebuilt.
    fn copy(graph: &mut Graph, pipeline: &mut Pipeline, d: &Decoded) -> Option<Source> {
        let source = graph.upload(d.width, d.height, &d.pixels).ok()?;
        let long = f64::from(d.width.max(d.height));
        let mut image = Image::new(&source);
        if long > PREVIEW_SIDE {
            image = image.lanczos(PREVIEW_SIDE / long);
        }
        let preview = graph.materialise(&oni_pipeline::stages::rebuilt_edge(image)).ok()?;
        drop(source);
        let measuring = Reader { graph, pipeline, laying: Laying::Nothing }.measuring(&preview);
        graph.purge();
        measuring
    }

    /// The frame's measuring copy, the kept one when the same file was read the same way.
    fn kept(&self, path: &str, s: &PipelineSettings) -> Option<(std::sync::Arc<Source>, f64)> {
        let key = format!("{path}\u{0}{}", (self.reading)(Path::new(path), s));
        {
            let kept = &mut self.engine().kept;
            if let Some(at) = kept.iter().position(|k| k.0 == key) {
                let found = kept.remove(at);
                let read = (found.1.clone(), found.2);
                kept.push(found);
                return Some(read);
            }
        }
        let d = (self.decode)(Path::new(path), s).ok()?;
        let mut guard = self.engine();
        let e = &mut *guard;
        let source = std::sync::Arc::new(Self::copy(&mut e.graph, &mut e.pipeline, &d)?);
        e.kept.retain(|k| k.0 != key);
        if e.kept.len() >= KEPT {
            e.kept.remove(0);
        }
        e.kept.push((key, source.clone(), d.full_width));
        Some((source, d.full_width))
    }

    /// Makes the frame's measuring copy ahead of a press, so the press reads at once.
    pub fn prepare(&self, path: &str, s: &PipelineSettings) {
        self.kept(path, s);
    }

    /// Reads with `read` on no copy of the reader's own: what a frame already read elsewhere needs.
    pub fn bare<T>(&self, read: impl FnOnce(&mut Reader) -> Option<T>) -> Option<T> {
        let mut guard = self.engine();
        let Engine { graph, pipeline, .. } = &mut *guard;
        let out = read(&mut Reader { graph, pipeline, laying: Laying::Nothing });
        graph.purge();
        out
    }

    /// Reads one frame with `read`, on its measuring copy; `None` where the file reads nothing.
    pub fn with<T>(&self, path: &str, s: &PipelineSettings, read: impl FnOnce(&mut Reader, Copy) -> Option<T>) -> Option<T> {
        let (source, full_width) = self.kept(path, s)?;
        let mut guard = self.engine();
        let Engine { graph, pipeline, resident, .. } = &mut *guard;
        resident.fresh();
        let out = read(&mut Reader { graph, pipeline, laying: Laying::Read(resident) }, Copy { source: &source, full_width: Some(full_width) });
        graph.purge();
        out
    }
}

impl Measurer {
    /// The base picked on a frame, decoded and read on `start`, the settings its frame is measured
    /// from, so the base belongs to the decode the roll's frames are read on.
    pub fn base(&self, path: &str, start: &PipelineSettings, unit: Point, radius: f64) -> Option<[f32; 3]> {
        self.base_reading(path, start, unit, radius).map(|x| x.fractions)
    }

    /// The disc `base` reads, with how unevenly it holds (`pipette::Reading::spread`).
    pub fn base_reading(&self, path: &str, start: &PipelineSettings, unit: Point, radius: f64) -> Option<pipette::Reading> {
        let plane = self.picked(path, start)?;
        pipette::read(&plane, unit, radius)
    }

    /// The frame a pick reads made ahead of the hand, so each reading under it is a disc of pixels and waits on no other.
    pub fn prepare_base(&self, path: &str, start: &PipelineSettings) {
        self.picked(path, start);
    }

    /// The frame a pick reads on `start`: the one kept, else rendered and kept in its place.
    fn picked(&self, path: &str, start: &PipelineSettings) -> Option<std::sync::Arc<crate::plane::Plane>> {
        let bare = truncated(&bare(start), Stage::Levels);
        let key = format!("{path}\u{0}{}\u{0}{bare:?}", (self.reading)(Path::new(path), start));
        let held = || self.picked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, plane)) = held().as_ref().filter(|(of, _)| *of == key) {
            return Some(plane.clone());
        }
        let plane = std::sync::Arc::new(self.with(path, start, |r, copy| r.plane(copy, &bare, Stage::Levels))?);
        *held() = Some((key, plane.clone()));
        Some(plane)
    }
}

impl Measurer {
    /// The photo's high tails on `start`, the settings its frame is measured from (`high_tails`).
    pub fn tails(&self, path: &str, start: &PipelineSettings) -> Option<[f32; 3]> {
        self.with(path, start, |r, copy| high_tails(r, copy, path, start))
    }
}

impl balance::Measure for Measurer {
    fn balance(&self, path: &str, settings: &PipelineSettings) -> Option<Outcome> {
        self.with(path, settings, |r, copy| outcome(r, copy, path, settings))
    }
}

impl oni_core::auto::Reads for Measurer {
    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        self.with(path, s, |r, copy| crate::lighting::white_point(r, copy, s))
    }
}
