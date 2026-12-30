//! A frame's settings to its working-space image, every stage in its
//! order, as one render-graph recipe that stays on the GPU until a region of it is read.

mod baked;
mod chain;
mod filmed;
pub mod conversion;
pub mod corrections;
pub mod film;
pub mod film_edge;
pub mod finishing;
pub mod flat_field;
pub mod geometry;
pub mod grain;
pub mod halation;
pub mod layers;
mod healing;
mod hyper_tone;
pub mod negative;
pub mod paper;
mod rescue;
pub mod resident;
pub mod stages;
pub mod stocks;

use oni_graph::{Cache, Graph, Image, Rect, Source};
use oni_settings::axis::pipeline::BLUR_FLOOR;
use oni_settings::curves::{CurveSet, SaturationCurve};
use oni_settings::frame::FlatFieldMask;
use oni_settings::id::Id;
use oni_settings::PipelineSettings;
use stages::{Before, OnGround};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// What a render is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    /// What `render` reads back, in the result's pixels; `None` is its whole extent.
    pub region: Option<Rect>,
    /// The source reduced by Lanczos before the chain: a preview's factor, 1 at full resolution.
    pub scale: f64,
    /// The width of the full-resolution frame the source was read from; `None` when it is the source.
    pub full_width: Option<f64>,
    /// A measurement: the output clip and a sheet's ground are left off.
    pub measuring: bool,
}

impl Default for Request {
    fn default() -> Self {
        Request { region: None, scale: 1.0, full_width: None, measuring: false }
    }
}

/// A custom flat-field mask, resident on the graph, for the frame naming its `id`.
pub struct CustomFlatField {
    pub id: String,
    pub mask: Source,
    pub peaks: [f32; 3],
    pub per_channel: bool,
}

/// What the settings name but do not hold: the dust patches, generated once at full resolution and
/// keyed by their correction, a custom flat-field mask, and the photo's grain seed.
#[derive(Default)]
pub struct Inputs<'a> {
    pub patches: HashMap<Id, &'a Source>,
    /// The scale of the scan each patch cut on a reduced decode was cut at; any other was cut at full resolution.
    pub reduced: HashMap<Id, f64>,
    pub custom_flat_field: Option<&'a CustomFlatField>,
    pub seed: [u32; 2],
    /// The photo's whole frame at the preview's side, which its halation's glow, a ruined negative's recipe and Hyper-Tone's
    /// surroundings are drawn on. None draws them on the render's own source reduced.
    pub plate: Option<&'a Source>,
    /// The recipe asked for its key alone, to find a scan already made: nothing is drawn on the GPU, the halation's glow
    /// left a recipe, so a lookup never evicts nor redraws the glow a scan being made reads.
    pub keyed: bool,
}

impl<'a> Inputs<'a> {
    /// These inputs, `whole` the plate read.
    fn on(&self, whole: &'a Source) -> Inputs<'a> {
        Inputs { patches: self.patches.clone(), reduced: self.reduced.clone(), custom_flat_field: self.custom_flat_field, seed: self.seed, plate: Some(whole), keyed: self.keyed }
    }

    /// The scale the patch of the correction `id` was cut at.
    fn cut_at(&self, id: Id) -> f64 {
        self.reduced.get(&id).copied().unwrap_or(1.0)
    }

    /// Whether a scan reduced to `scale` takes the patch of the correction `id`: none coarser than itself.
    pub fn lays(&self, id: Id, scale: f64) -> bool {
        self.patches.contains_key(&id) && self.cut_at(id) >= scale
    }
}

/// The constant images the chain reads, uploaded once per graph, and the tables last baked.
#[derive(Default)]
pub struct Pipeline {
    valoi: Option<(Source, [f32; 3])>,
    luts: Vec<(CurveSet, Source, Source)>,
    /// Each virtual film's table and a colour negative's scan, uploaded once per graph and file content.
    films: HashMap<(oni_settings::VirtualStock, u64), Source>,
    /// The frames' corrections as last laid.
    healing: healing::Healing,
    /// The halation's glow on the film's plate, with its recipe.
    glow: Option<(u64, Source)>,
    /// The laboratory's maps last drawn, the oldest first.
    rescues: Vec<(rescue::Key, Source)>,
    /// Hyper-Tone's reduced frames and maps last drawn, the oldest first.
    surroundings: Vec<(u64, Source)>,
}

/// A render's pixel centre onto itself.
const IDENTITY: [[f32; 3]; 2] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// Tables kept per pipeline, as two curve sets alternate.
const KEPT_LUTS: usize = 4;

type Result<T> = std::result::Result<T, oni_graph::Error>;

impl Pipeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// The corrections' sheets and recipes let go, with the frame they were laid on.
    pub fn trim(&mut self) {
        self.healing = Default::default();
        self.glow = None;
        self.rescues.clear();
        self.surroundings.clear();
    }

    /// The recipe evaluated on the request's region and read back, with that region.
    pub fn render(
        &mut self,
        graph: &mut Graph,
        source: &Source,
        settings: &PipelineSettings,
        request: &Request,
        inputs: &Inputs,
        cache: Option<&mut Cache>,
    ) -> Result<(Rect, Vec<[f32; 4]>)> {
        let image = self.image(graph, source, settings, request, inputs)?;
        let region = request.region.unwrap_or(image.extent());
        Ok((region, graph.render(&image, region, cache)?))
    }

    /// The scan healed, stage 0 with the lens's map, a positive read as a negative last.
    pub fn framed(&mut self, graph: &mut Graph, image: Image, s: &PipelineSettings, scale: f64, inputs: &Inputs) -> Result<Image> {
        let healed = self.healed(graph, image, s, scale, inputs)?;
        let e = healed.extent();
        // The map is laid on the full-resolution scan's shape, so every scale zooms alike.
        let lens = s.lens((f64::from(e.w) / scale, f64::from(e.h) / scale));
        let out = geometry::apply(healed, &s.geometry, lens.as_ref(), scale);
        Ok(if s.inverted_source && !s.mode.is_digital() { out.then(stages::reciprocal(conversion::INVERSION, conversion::INVERSION_FLOOR)) } else { out })
    }

    /// The scan in its own frame, before stage 0, evened then drawn by the laboratory's recipe where a ruined negative has one.
    pub fn healed(&mut self, graph: &mut Graph, image: Image, s: &PipelineSettings, scale: f64, inputs: &Inputs) -> Result<Image> {
        let evened = self.evened(graph, image, s, scale, inputs)?;
        self.rescued(graph, evened, s, scale, inputs)
    }

    /// The scan corrected, its exposure evened and its flat-field laid, so a patch takes the gains of the place it lies on.
    /// A digital photo was shot on no copy stand: its corrections, then its lens's vignetting.
    fn evened(&mut self, graph: &mut Graph, image: Image, s: &PipelineSettings, scale: f64, inputs: &Inputs) -> Result<Image> {
        let mut out = self.patched(graph, image, s, scale, inputs)?;
        if s.mode.is_digital() {
            return Ok(match s.optical_vignetting() {
                Some(stops) => {
                    let extent = out.extent();
                    out.then(stages::optical_vignette(extent, stops))
                }
                None => out,
            });
        }
        if s.capture_stops != 0.0 {
            out = out.then(stages::exposure(-s.capture_stops));
        }
        self.flat_field(graph, out, s, inputs)
    }

    fn flat_field(&mut self, graph: &mut Graph, image: Image, s: &PipelineSettings, inputs: &Inputs) -> Result<Image> {
        let f = &s.flat_field;
        if f.is_neutral() {
            return Ok(image);
        }
        let (mask, peaks, per_channel) = if flat_field::shipped(f) {
            if self.valoi.is_none() {
                let m = flat_field::valoi();
                self.valoi = Some((graph.upload(m.width, m.height, &m.pixels)?, m.peaks));
            }
            let (mask, peaks) = self.valoi.as_ref().expect("uploaded above");
            (mask.clone(), *peaks, false)
        } else {
            match inputs.custom_flat_field {
                Some(c) if f.mask == FlatFieldMask::Custom && f.custom.as_deref() == Some(c.id.as_str()) => {
                    (c.mask.clone(), c.peaks, c.per_channel)
                }
                // The frame's own mask is gone: the stage is left out.
                _ => return Ok(image),
            }
        };
        let fitted = flat_field::fitted(Image::new(&mask), peaks, per_channel, image.extent());
        Ok(image.then_reading(stages::flat_field(&flat_field::arguments(f, s.mode, per_channel)), &[fitted]))
    }

    /// The decoded scan with each correction's patch through its feathered stroke, laid together; one
    /// with no patch, or one coarser than the scan here, is left out. A patch is cut on it and keyed on its reading alone.
    pub fn patched(&mut self, graph: &mut Graph, image: Image, s: &PipelineSettings, scale: f64, inputs: &Inputs) -> Result<Image> {
        let patched = |c: &&oni_settings::frame::Correction| !c.stroke.is_empty();
        let named: Vec<_> = s
            .corrections
            .iter()
            .filter(patched)
            .filter(|c| inputs.lays(c.id, scale))
            .filter_map(|c| Some(healing::Named { c, patch: inputs.patches.get(&c.id)?, at: inputs.cut_at(c.id) }))
            .collect();
        self.healing.laid(graph, image, &named, scale)
    }

    fn curves(&mut self, graph: &mut Graph, image: Image, set: &CurveSet) -> Result<Image> {
        let Some(k) = finishing::curves(set) else { return Ok(image) };
        let (rgb, luma) = match self.luts.iter().find(|(s, _, _)| s == set) {
            Some((_, rgb, luma)) => (rgb.clone(), luma.clone()),
            None => {
                let n = k.rgb_lut.len() as u32;
                let rgb = graph.upload(n, 1, &k.rgb_lut)?;
                let luma = graph.upload(n, 1, &k.luma_lut)?;
                if self.luts.len() >= KEPT_LUTS {
                    self.luts.remove(0);
                }
                self.luts.push((set.clone(), rgb.clone(), luma.clone()));
                (rgb, luma)
            }
        };
        Ok(image.then_reading(stages::curves(&k), &[Image::new(&rgb), Image::new(&luma)]))
    }

    /// Curves to the output clip.
    fn finishing(&mut self, graph: &mut Graph, toned: Image, s: &PipelineSettings, scale: f64, reference: f64, measuring: bool) -> Result<Image> {
        let sheet = s.sheet.is_some();
        let mono = s.is_monochrome();
        let graded = self.curves(graph, toned, &s.manual_curves)?;
        // One two-pass stage when Texture rests between them, else denoise and sharpening on either side.
        let (ahead, last) = match (sheet, s.texture.amount == 0.0) {
            (true, _) => (None, None),
            (_, true) => (None, finishing::detail(Some(&s.chroma), Some(&s.sharpen), scale)),
            _ => (finishing::detail(Some(&s.chroma), None, scale), finishing::detail(None, Some(&s.sharpen), scale)),
        };
        let textured = texture(detail(graded, ahead, Vec::new()), s, reference);
        // The sauce, the monochrome luma and the output clip in the last detail's own pass.
        let mut run: Vec<_> = saturation(&finishing::sauce(s.secret_sauce.min(finishing::SAUCE_TOP))).into_iter().collect();
        // A black and white film keeps its luminance alone.
        if mono {
            run.push(stages::luma_only());
        }
        if measuring {
            return Ok(detail(textured, last, run));
        }
        run.push(stages::output_ended(&paper::ends(s)));
        let clipped = detail(textured, last, run);
        Ok(if sheet { clipped.then(OnGround) } else { clipped })
    }
}

fn saturation(curve: &SaturationCurve) -> Option<stages::PerPixel> {
    finishing::saturation(curve).map(|k| stages::saturation(&k))
}

/// Detail where it acts, then `after` on each pixel.
fn detail(image: Image, k: Option<oni_render::Detail>, after: Vec<stages::PerPixel>) -> Image {
    match k {
        Some(k) => stages::detailed(image, k, after),
        None => stages::laid(image, after),
    }
}

/// Three blurs and three kernels on the luma, each kernel but the last read
/// by the next blur's taps, so seven passes instead of ten.
pub fn texture(image: Image, s: &PipelineSettings, reference: f64) -> Image {
    let Some((narrow, wide, gain)) = finishing::texture(&s.texture, reference) else { return image };
    let narrowed = if narrow <= BLUR_FLOOR { image.clone().then(stages::luma_only()) } else { stages::blurred_of(image.clone(), narrow, Before::Luma) };
    // `finishing::texture` rests under `MINIMUM_BASE`, so the wide blurs always run.
    let moments = stages::blurred_of(narrowed.clone(), wide, Before::Moments);
    let based = stages::blurred_of(moments, wide, Before::Coeff(finishing::texture::EDGE_CONTRAST));
    image.then_reading(stages::texture(gain), &[narrowed, based])
}
