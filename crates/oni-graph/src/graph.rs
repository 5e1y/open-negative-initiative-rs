//! Sources, chains, and their evaluation by region on the GPU.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::stage::{AuxFrame, Frame, InstanceAux, InstanceFrame, MAX_AUX, PRELUDE, aux_prelude, instanced_source};
use crate::stages::{AnchoredLanczos, Axis, Lanczos};
use crate::texture::{BYTES_PER_PIXEL, FloatTexture, Meter, Pool, Precision};
use crate::{Rect, Stage};

mod errors;
mod source;
pub use source::Uploader;
mod chain;
mod plan;
mod cache;
mod device;
pub use device::{Gpu, gpu, ran};
mod rendering;
mod dispatch;
mod half;
pub use half::HalfBuild;
mod batch;
pub use batch::{Batch, Laid};
mod instanced;
mod laying;
mod sheet;
mod over;

/// Metal's and Direct3D 12's largest texture side: a pixel-shift frame of 16 736 px goes in tiles.
pub const TEXTURE_SIDE: u32 = 16_384;

/// Largest upload written at once; a whole 16 384 px tile is 4 GiB, past what one staging buffer may hold.
const UPLOAD_BAND_BYTES: u64 = 64 << 20;

#[derive(Debug, Clone)]
pub enum Error {
    NoAdapter(String),
    NoDevice(String),
    /// The request leaves the image's extent, or is empty.
    RegionOutside { region: Rect, extent: Rect },
    /// Stage `stage` reads nothing of its input's extent for this request.
    EmptyInput { stage: usize },
    /// Not even one pixel of output fits the GPU's texture side.
    TooLarge,
    /// The pixel count does not match the size given.
    Size { expected: u64, got: usize },
    /// Work the GPU did not finish or a readback it did not deliver: the device lost, or a buffer never made.
    Lost(String),
}

/// Counters a check reads: what the GPU was asked to do, and what the pool holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub dispatches: u64,
    /// The pixels the dispatches wrote: a render's work, whatever its stages.
    pub pixels: u64,
    pub copies: u64,
    pub textures_created: u64,
    pub live_bytes: i64,
    /// The most bytes the graph's textures held at once.
    pub peak_bytes: i64,
    pub idle_textures: usize,
    pub pipelines: usize,
}

struct SourceInner {
    id: u64,
    // The recipe it was evaluated from, with its region and precision: what a chain reading it keys on.
    recipe: Option<u64>,
    extent: Rect,
    tiles: Vec<(Rect, FloatTexture)>,
}

/// Pixels resident on the GPU, in tiles no side of which passes the graph's texture side.
#[derive(Clone)]
pub struct Source(Arc<SourceInner>);

/// A step of a recipe: a stage and the further images it reads beside its input, or a batch laid on it.
#[derive(Clone)]
enum Node {
    Stage { stage: Arc<dyn Stage>, aux: Vec<Image> },
    Laid(Laid),
}

/// A source and the stages that follow it: a recipe, evaluated only when a region is asked for.
#[derive(Clone)]
pub struct Image {
    source: Source,
    stages: Vec<Node>,
}

enum Kind<'a> {
    Source(&'a Source),
    Stage { stage: &'a dyn Stage, input: usize, aux: Vec<usize> },
    Laid { laid: &'a Laid, input: usize },
}

impl Kind<'_> {
    /// The nodes this one reads, its input first.
    fn reads(&self) -> impl Iterator<Item = usize> + '_ {
        let (input, aux): (Option<usize>, &[usize]) = match self {
            Kind::Source(_) => (None, &[]),
            Kind::Stage { input, aux, .. } => (Some(*input), aux),
            Kind::Laid { input, .. } => (Some(*input), &[]),
        };
        input.into_iter().chain(aux.iter().copied())
    }
}

/// One node of a render: its key folds in every node upstream of it, so equal keys are one node.
struct Flat<'a> {
    key: u64,
    extent: Rect,
    kind: Kind<'a>,
}

/// What one evaluation needs: each node's rectangle, `None` where nothing reads it, the cache's hits,
/// and how each node runs.
struct Plan<'a> {
    nodes: Vec<Flat<'a>>,
    last: usize,
    rects: Vec<Option<Rect>>,
    hits: Vec<Option<(FloatTexture, Rect)>>,
    runs: Vec<Run>,
    /// For each laid node, its members the request shows and the part of each one's area it holds.
    shown: HashMap<usize, Vec<(usize, Rect)>>,
}

/// How a node covers its rectangle: dispatched over all of it; as its input, where a stage with an
/// `area` misses it, its auxiliary inputs unread; or over the part of its area it holds, onto its input.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    Whole,
    Through,
    Within(Rect),
    /// A batch's members the request shows, each over its own part, onto the input.
    Laid,
}

struct Entry {
    rect: Rect,
    texture: FloatTexture,
}

/// Stage results held for the next render by node key: a change on a late stage reruns only what
/// follows it. One cache serves one view of one graph; dropping it frees its textures.
#[derive(Default)]
pub struct Cache {
    entries: HashMap<u64, Entry>,
    /// Holds only the results a changed node reads, see `Cache::frontier`.
    frontier: bool,
    /// The last render's node keys, and the ones it keeps; `None` keeps them all.
    seen: HashSet<u64>,
    keep: Option<HashSet<u64>>,
}

/// A layout for each count of auxiliary inputs.
struct Layout {
    group: wgpu::BindGroupLayout,
    pipeline: wgpu::PipelineLayout,
}

/// The GPU, the compiled stages and the texture pool.
pub struct Graph {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layouts: HashMap<usize, Layout>,
    pipelines: HashMap<(usize, usize, usize), wgpu::ComputePipeline>,
    /// The same, for a dispatch of many instances.
    instanced: (HashMap<usize, Layout>, HashMap<(usize, usize, usize), wgpu::ComputePipeline>),
    pool: Pool,
    max_side: u32,
    max_buffer: u64,
    dispatches: u64,
    pixels: u64,
    copies: u64,
    uniforms: Uniforms,
    /// The pass that packs a render into half floats, made at its first use.
    packer: Option<half::Packer>,
    door: Option<Arc<dyn Door>>,
    pub adapter: String,
    /// The last work handed to the queue, which a caller waits on before it records more.
    last: Option<wgpu::SubmissionIndex>,
}

/// Every dispatch's uniforms written in turn into one buffer, so no stage creates buffers of its own;
/// a submission's are gathered here and copied in once, as each write takes the queue's lock.
struct Uniforms {
    buffer: wgpu::Buffer,
    at: u64,
    align: u64,
    staged: Vec<u8>,
    staged_from: u64,
    /// Where the submission being recorded staged its first uniforms, and whether it wrapped since.
    first: u64,
    wrapped: bool,
}

/// The ring's size: a render writes about a kilobyte a stage; a sheet of many images can stage more.
const UNIFORM_RING: u64 = 4 << 20;

static SOURCE_IDS: AtomicU64 = AtomicU64::new(1);

/// What a graph passes before it hands work to its queue, when another owner of the device must at
/// times keep the queue still (a window reconfiguring its surface); `enter` false lets it pass.
pub trait Door: Send + Sync {
    fn enter(&self) -> bool;
    fn leave(&self);
}
