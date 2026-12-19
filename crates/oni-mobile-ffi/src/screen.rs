//! The photo drawn straight on the phone's screen, as the desktop's canvas draws it: the region the view shows rendered
//! at the screen's scale, encoded on the GPU and laid on the window's own surface, no pixel read back. One render
//! thread takes the latest view asked, so a finger never waits behind a render it has moved past.

use crate::hand::{self, Detent, Felt, Hand};
use crate::{Core, Done, Negatives, Picture, failed};
use oni_engine::display::{self, Params, Screen};
use oni_engine::latest::{Latest, Taken};
use oni_engine::render::{self, Device, Reading, Shared};
use oni_engine::viewport::{self, Viewport};
use oni_graph::Source;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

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
    /// Its place among the frames asked, which `Frames` counts: set as it is asked.
    serial: u64,
}

/// The frames asked and the last one the screen laid or gave up on, so the phone knows when an edit's frame is in.
#[derive(Default)]
struct Frames {
    asked: AtomicU64,
    painted: AtomicU64,
}

/// What the screen shows of the photo: its view, the stage it is fitted in, the mat around it and the image's displayed
/// size in full pixels; the stage is the surface less the band the interface lays over one of its edges.
#[derive(Clone, Default)]
struct Look {
    viewport: Viewport,
    stage: Stage,
    mat: Mat,
    full: (f64, f64),
    /// How far Compare's reference covers the photo, 0 to 1.
    compare: f64,
    /// The split's seam, its x in surface pixels, and how far right of it the photo has come back, 0 to 1.
    split: Option<(f64, f64)>,
    /// The control Compare's reference holds at rest, none for the photo before any edit.
    without: Option<String>,
    canvas: (f64, f64),
    bands: Bands,
    /// The quarter turns and the mirror the last frame laid the photo with.
    turn: Turn,
    /// The photo the look is laid for, which a frame of another photo still painting never resizes.
    photo: Option<u32>,
    /// A pinch under way, from its first move to the view set or settled.
    hand: Option<Hand>,
    /// How far, in surface pixels, a pan follows past an edge.
    reach: f64,
    /// Where the watcher was last told the photo lies.
    told: Option<Displayed>,
}

/// How a frame turns the photo: its quarter turns counter-clockwise, 0 to 3, and whether it is flipped left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Turn {
    quarters: u8,
    mirrored: bool,
}

impl Turn {
    pub(crate) fn of(s: &PipelineSettings) -> Turn {
        Turn { quarters: s.geometry.quarter_turns.rem_euclid(4) as u8, mirrored: s.geometry.mirrored }
    }
}

/// Compare's reference of `s`: control `without` alone at rest, else the photo before any edit.
fn reference(without: Option<&str>, s: &PipelineSettings) -> PipelineSettings {
    match without.and_then(oni_params::get) {
        Some(p) => p.rested(s).unwrap_or_else(|| s.clone()),
        None => oni_core::compare::reference(s),
    }
}

impl Look {
    /// Whether a frame lays Compare's reference: it covers the photo by a share, or a split shows it.
    fn compares(&self) -> bool {
        self.compare > 0.0 || self.split.is_some()
    }

    /// The split as the blit's uniform carries it.
    fn split(&self) -> Option<(f32, f32)> {
        self.split.map(|(seam, after)| (seam as f32, after as f32))
    }
}

/// The bands the interface lays over the surface's edges, in its pixels: a sheet, a panel, a rail, a bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct Bands {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Where the photo is fitted on the surface: its corner from the surface's top left and its size, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stage {
    at: (f64, f64),
    size: (f64, f64),
}

impl Stage {
    /// `canvas` less its four `bands`, a pixel across and down at least: the near band first, the far one within what
    /// it leaves.
    fn of(canvas: (f64, f64), bands: Bands) -> Stage {
        let (w, h) = canvas;
        let cut = |len: f64, near: f64, far: f64| {
            let near = near.clamp(0.0, (len - 1.0).max(0.0));
            (near, far.clamp(0.0, (len - 1.0 - near).max(0.0)))
        };
        let ((left, right), (top, bottom)) = (cut(w, bands.left, bands.right), cut(h, bands.top, bands.bottom));
        Stage { at: (left, top), size: ((w - left - right).max(0.0), (h - top - bottom).max(0.0)) }
    }

    /// A point of the surface in the stage's own pixels.
    fn local(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (x - self.at.0, y - self.at.1)
    }

    fn bounds(&self) -> Bounds {
        Bounds { left: self.at.0, top: self.at.1, right: self.at.0 + self.size.0, bottom: self.at.1 + self.size.1 }
    }
}

/// A rectangle of the surface, in its pixels from its top left.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// What the screen shows of the photo: the whole photo's rectangle, past the stage once zoomed, the stage it is fitted
/// in, its scale against its full resolution (1 at 100 %) and the scale fitting it, and that full resolution in pixels.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Displayed {
    pub photo: Bounds,
    pub stage: Bounds,
    pub scale: f64,
    pub fit: f64,
    pub fitted: bool,
    pub full_width: f64,
    pub full_height: f64,
    /// The quarter turns counter-clockwise, 0 to 3, and the mirror the frame lays: a turn of a square photo moves no bound.
    pub quarters: u8,
    pub mirrored: bool,
    /// The deepest scale a pinch reaches, its hard stop.
    pub most: f64,
}

impl Displayed {
    /// `viewport` as `framing` lays it, turned by `turn`, as the screen shows it.
    fn of(viewport: &Viewport, framing: &Framing, turn: Turn) -> Displayed {
        let (x, y, w, h) = framing.image(viewport);
        let (x, y) = (x + framing.stage.at.0, y + framing.stage.at.1);
        Displayed {
            photo: Bounds { left: x, top: y, right: x + w, bottom: y + h },
            stage: framing.stage.bounds(),
            scale: framing.scale(viewport),
            fit: framing.fit(),
            fitted: viewport.is_fitted(),
            full_width: framing.full.0,
            full_height: framing.full.1,
            quarters: turn.quarters,
            mirrored: turn.mirrored,
            most: hand::most(framing.fit()),
        }
    }
}

/// The margin kept around the photo at fit, in surface pixels on each side, melting as it is zoomed.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Mat {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// The zoom, in fitted scales, from which no mat is left: whole at fit, melting evenly to there.
    pub release: f64,
    /// The share of the height to spare above a photo fitted by its width, at most `panorama` wide over high.
    pub bias: f64,
    pub panorama: f64,
}

/// No mat: the photo fitted to the stage's edges and centred in it.
impl Default for Mat {
    fn default() -> Mat {
        Mat { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0, release: 1.0, bias: 0.5, panorama: 0.0 }
    }
}

/// How a view lays a photo of `full` pixels in `stage` within `mat`; every rectangle in the stage's own pixels. A view's
/// offset is the photo's centre from the centre of the region the mat leaves at its scale, along an axis it overflows.
#[derive(Clone, Copy, Debug)]
struct Framing {
    full: (f64, f64),
    stage: Stage,
    mat: Mat,
}

impl Framing {
    /// The region left inside `share` of the mat: its corner and size, a pixel across at least.
    fn region(&self, share: f64) -> (f64, f64, f64, f64) {
        let (m, (w, h)) = (&self.mat, self.stage.size);
        let (left, top) = (m.left.max(0.0) * share, m.top.max(0.0) * share);
        let (right, bottom) = (m.right.max(0.0) * share, m.bottom.max(0.0) * share);
        (left, top, (w - left - right).max(1.0), (h - top - bottom).max(1.0))
    }

    /// The scale fitting the photo whole inside the full mat.
    fn fit(&self) -> f64 {
        let (.., w, h) = self.region(1.0);
        Viewport::default().effective_scale(self.full, (w, h))
    }

    fn scale(&self, v: &Viewport) -> f64 {
        v.scale.unwrap_or_else(|| self.fit())
    }

    /// The share of the mat left at scale `s`: whole at fit, none from `release` times it.
    fn melted(&self, s: f64) -> f64 {
        let (fit, release) = (self.fit(), self.mat.release);
        if release > 1.0 { (1.0 - (s / fit - 1.0) / (release - 1.0)).clamp(0.0, 1.0) } else { f64::from(u8::from(s <= fit)) }
    }

    /// The share of the height to spare laid above the photo: the mat's bias for a photo fitted by its width whose
    /// width over height is at most the mat's panorama, a half for any other.
    fn above(&self) -> f64 {
        let ((w, h), (.., rw, rh)) = (self.full, self.region(1.0));
        let by_width = w * rh > h * rw;
        if by_width && h > 0.0 && w / h <= self.mat.panorama { self.mat.bias.clamp(0.0, 1.0) } else { 0.5 }
    }

    /// The photo's corner and size at `v`, in the stage's pixels.
    fn image(&self, v: &Viewport) -> (f64, f64, f64, f64) {
        let s = self.scale(v);
        let (iw, ih) = (self.full.0 * s, self.full.1 * s);
        let (rx, ry, rw, rh) = self.region(self.melted(s));
        let share = if ih < rh { self.above() } else { 0.5 };
        (rx + (rw - iw) / 2.0 + v.offset.0, ry + share * (rh - ih) + v.offset.1, iw, ih)
    }

    /// How far a pan reaches at scale `s` along each axis: the photo still covering the region it overflows.
    fn limit(&self, s: f64) -> (f64, f64) {
        let (.., rw, rh) = self.region(self.melted(s));
        ((self.full.0 * s - rw).max(0.0) / 2.0, (self.full.1 * s - rh).max(0.0) / 2.0)
    }

    /// `v`'s offset held where the photo still covers the region it overflows, none along an axis it fits.
    fn clamp(&self, v: &mut Viewport) {
        let limit = self.limit(self.scale(v));
        v.offset = (v.offset.0.clamp(-limit.0, limit.0), v.offset.1.clamp(-limit.1, limit.1));
    }

    /// The offset laying the photo's point under `around`, in the stage's pixels, where it lay at `v`, once at scale `to`;
    /// unheld, so a hand's pinch may carry it past an edge.
    fn about(&self, v: &Viewport, to: f64, around: (f64, f64)) -> (f64, f64) {
        let from = self.scale(v);
        let (x, y, ..) = self.image(v);
        let held = ((around.0 - x) / from, (around.1 - y) / from);
        let centre = (around.0 - held.0 * to + self.full.0 * to / 2.0, around.1 - held.1 * to + self.full.1 * to / 2.0);
        self.offset_for(to, centre)
    }

    /// The offset laying the photo's centre at `centre`, in the stage's pixels, at scale `s`.
    fn offset_for(&self, s: f64, centre: (f64, f64)) -> (f64, f64) {
        let (rx, ry, rw, rh) = self.region(self.melted(s));
        (centre.0 - (rx + rw / 2.0), centre.1 - (ry + rh / 2.0))
    }

    /// The photo's point at the stage's centre under `v`, in fractions from its top left.
    fn centred(&self, v: &Viewport) -> (f64, f64) {
        let (x, y, w, h) = self.image(v);
        let (sw, sh) = self.stage.size;
        ((sw / 2.0 - x) / w.max(1e-9), (sh / 2.0 - y) / h.max(1e-9))
    }

    /// The view that lays the photo's point `cx`, `cy` at the stage's centre at scale `s`, fitted when `s` is none.
    fn at(&self, s: Option<f64>, (cx, cy): (f64, f64)) -> Viewport {
        let to = s.unwrap_or_else(|| self.fit());
        let (w, h) = self.stage.size;
        let offset = self.offset_for(to, (w / 2.0 - (cx - 0.5) * self.full.0 * to, h / 2.0 - (cy - 0.5) * self.full.1 * to));
        Viewport { scale: s, offset }
    }

    /// The lawful view `v` comes to rest at: no smaller than fitted, no deeper than its stop, every edge covered.
    fn rest(&self, v: &Viewport) -> Viewport {
        let (fit, s) = (self.fit(), self.scale(v));
        let mut rest = if s <= fit { Viewport { scale: None, offset: v.offset } } else { Viewport { scale: Some(s.min(hand::most(fit))), offset: v.offset } };
        self.clamp(&mut rest);
        rest
    }

    /// `v` at the scale `wanted`, the photo's point under `around`, in the stage's pixels, held there as far as a pan
    /// reaches.
    fn zoom_to(&self, v: &mut Viewport, wanted: f64, around: (f64, f64)) {
        let (from, to) = (self.scale(v), wanted.clamp(viewport::RANGE.0, viewport::RANGE.1));
        if to == from || self.full.0 <= 0.0 {
            return;
        }
        let (x, y, ..) = self.image(v);
        let held = ((around.0 - x) / from, (around.1 - y) / from);
        v.scale = Some(to);
        let (corner, size) = ((around.0 - held.0 * to, around.1 - held.1 * to), (self.full.0 * to, self.full.1 * to));
        self.centre(v, (corner.0 + size.0 / 2.0, corner.1 + size.1 / 2.0));
    }

    /// `v` laying the photo's centre at `centre`, in the stage's pixels, as far as a pan reaches.
    fn centre(&self, v: &mut Viewport, centre: (f64, f64)) {
        let (rx, ry, rw, rh) = self.region(self.melted(self.scale(v)));
        v.offset = (centre.0 - (rx + rw / 2.0), centre.1 - (ry + rh / 2.0));
        self.clamp(v);
    }

    /// What of a surface of `canvas` pixels the photo is rendered over at `v`: the stage while it lies within it, as
    /// fitted, else the whole surface, so a zoomed photo lies under the bands.
    fn drawn(&self, v: &Viewport, canvas: (f64, f64)) -> Stage {
        let (x, y, w, h) = self.image(v);
        let (sw, sh) = self.stage.size;
        // Half a pixel past the stage's edge is still within it: a fitted photo meets its edges to the rounding.
        let within = x >= -0.5 && y >= -0.5 && x + w <= sw + 0.5 && y + h <= sh + 0.5;
        if within { self.stage } else { Stage { at: (0.0, 0.0), size: canvas } }
    }

    /// The engine's view over `over`, a rectangle of the surface, laying the photo where `v` does.
    fn engine(&self, v: &Viewport, over: Stage) -> Viewport {
        let (x, y, w, h) = self.image(v);
        let (x, y) = (x + self.stage.at.0 - over.at.0, y + self.stage.at.1 - over.at.1);
        let (ow, oh) = over.size;
        Viewport { scale: Some(self.scale(v)), offset: (x + w / 2.0 - ow / 2.0, y + h / 2.0 - oh / 2.0) }
    }
}

/// The rectangle `x`, `y`, `w`, `h` of a surface of `size` pixels as the blit's clip-space corners.
fn corners((x, y, w, h): (f64, f64, f64, f64), size: (f64, f64)) -> [f32; 4] {
    let (sw, sh) = (size.0.max(1.0), size.1.max(1.0));
    [(x / sw * 2.0 - 1.0) as f32, (1.0 - y / sh * 2.0) as f32, ((x + w) / sw * 2.0 - 1.0) as f32, (1.0 - (y + h) / sh * 2.0) as f32]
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
    /// What the screen or a write met that the person must see, in the system's own words.
    fn refused(&self, reason: String);
}

/// The window's surface and the reference to the window it holds, dropped after the surface.
struct Canvas {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The surface encodes sRGB itself, so the blit hands it linear light.
    srgb: bool,
    /// Configured by the render thread alone, the only one drawing on it, so the interface never waits on the GPU.
    configured: bool,
    /// No frame has been laid on it yet.
    fresh: bool,
    _window: Window,
}

impl Canvas {
    /// The surface configured as `config` says, or why wgpu refused it.
    fn configure(&mut self, device: &wgpu::Device) -> Result<(), String> {
        let set = device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(device, &self.config);
        if let Some(e) = pollster::block_on(set.pop()) {
            return Err(format!("the screen's surface cannot be configured: {e}"));
        }
        self.configured = true;
        Ok(())
    }
}

/// A native window's reference, released as it drops.
struct Window(NonNull<c_void>);

// SAFETY: a window reference may be released from any thread; only the render thread draws through it.
unsafe impl Send for Window {}

impl Drop for Window {
    fn drop(&mut self) {
        #[cfg(target_os = "android")]
        // SAFETY: the reference `Native.window` took.
        unsafe {
            ANativeWindow_release(self.0.as_ptr());
        }
    }
}

/// Lays an encoded picture on the surface at its place, filtered, the rest on the ground.
struct Blit {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// The uniform, written each frame, and the bindings of the last two pictures laid: a pan lays the same ones again.
    block: wgpu::Buffer,
    bound: Option<(wgpu::Texture, wgpu::Texture, wgpu::BindGroup)>,
}

const BLIT: &str = r#"
struct Laid { dst: vec4<f32>, flags: vec4<f32> }
@group(0) @binding(0) var<uniform> laid: Laid;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var filtered: sampler;
@group(0) @binding(3) var over: texture_2d<f32>;
struct Out { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let c = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    var o: Out;
    o.at = vec4<f32>(mix(laid.dst.x, laid.dst.z, c.x), mix(laid.dst.y, laid.dst.w, c.y), 0.0, 1.0);
    o.uv = c;
    return o;
}
fn linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
// The two pictures crossfade on the screen's codes, as any fade the interface draws; right of a split's seam the
// photo comes back by `flags.w`, the seam drawn white with a dark edge each side.
@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let seam = laid.flags.z;
    let t = select(laid.flags.y * (1.0 - laid.flags.w), laid.flags.y, i.at.x < seam);
    var c = mix(textureSample(picture, filtered, i.uv).rgb, textureSample(over, filtered, i.uv).rgb, t);
    let d = abs(i.at.x - seam);
    c = select(select(c, mix(c, vec3<f32>(0.0), 0.35), d < 1.5), mix(c, vec3<f32>(1.0), 0.8), d < 0.5);
    return vec4<f32>(select(c, linear(c), laid.flags.x > 0.5), 1.0);
}
"#;

/// One frame of the blit: where its pictures lie in clip space, whether the target encodes sRGB itself, and what it lays.
struct Laying<'a> {
    corners: [f32; 4],
    srgb: bool,
    pictures: Pictures<'a>,
}

/// No seam: every pixel lies right of one this far left, and the photo there is never brought back.
const NO_SEAM: f32 = -1.0e9;

/// The blit's uniform: the corners, the sRGB flag, the reference's share, the split's seam and how far right of it the
/// photo has come back.
fn uniform(corners: [f32; 4], srgb: bool, blend: f32, split: Option<(f32, f32)>) -> [f32; 8] {
    let [x0, y0, x1, y1] = corners;
    let (seam, after) = split.unwrap_or((NO_SEAM, 0.0));
    [x0, y0, x1, y1, if srgb { 1.0 } else { 0.0 }, blend.clamp(0.0, 1.0), seam, after.clamp(0.0, 1.0)]
}

impl Blit {
    /// `laying` drawn on `target`, the rest of it on the ground.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, laying: Laying) -> wgpu::SubmissionIndex {
        let Laying { corners, srgb, pictures } = laying;
        let (over, blend) = pictures.over.unwrap_or((pictures.photo, 0.0));
        let laid = uniform(corners, srgb, blend, pictures.split.filter(|_| pictures.over.is_some()));
        let bytes: Vec<u8> = laid.iter().flat_map(|v| v.to_ne_bytes()).collect();
        queue.write_buffer(&self.block, 0, &bytes);
        if self.bound.as_ref().is_some_and(|(p, o, _)| p != pictures.photo || o != over) {
            self.bound = None;
        }
        let (layout, block, sampler) = (&self.layout, &self.block, &self.sampler);
        let (_, _, group) = self.bound.get_or_insert_with(|| {
            let (picture, seen) = (pictures.photo.create_view(&Default::default()), over.create_view(&Default::default()));
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blit"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: block.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&picture) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&seen) },
                ],
            });
            (pictures.photo.clone(), over.clone(), group)
        });
        let ground = if srgb { ((GROUND + 0.055) / 1.055).powf(2.4) } else { GROUND };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: ground, g: ground, b: ground, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &*group, &[]);
            pass.draw(0..4, 0..1);
        }
        queue.submit([encoder.finish()])
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blit {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(
                    3,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("blit"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("blit"), source: wgpu::ShaderSource::Wgsl(BLIT.into()) });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let block = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blit"),
            size: (8 * std::mem::size_of::<f32>()) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Blit { pipeline, layout, sampler, format, block, bound: None }
    }
}

/// The open photo's full resolution, by its path and reading, once a view reads past its preview.
type Whole = Arc<Mutex<Option<(String, Reading, Source)>>>;

/// What a frame did: it never reached the screen, or it was laid there, with where the photo now lies if that moved and
/// the surface's size if it is the first frame laid on it.
enum Painted {
    Unseen,
    Laid(Option<Displayed>, Option<(u32, u32)>),
}

/// What `present` lays: the photo, a picture crossfaded over it by a share, 0 to 1, and the split's seam and return.
struct Pictures<'a> {
    photo: &'a wgpu::Texture,
    over: Option<(&'a wgpu::Texture, f32)>,
    split: Option<(f32, f32)>,
}

/// What the last frame encoded in the two target slots: its job, the after in slot 0 and the reference in slot 1 if
/// `over`, the full resolution it read, where it laid them, and the photo's size and whole place on the surface then.
struct Encoded {
    job: Job,
    whole: bool,
    over: bool,
    laid: (f64, f64, f64, f64),
    full: (f64, f64),
    image: (f64, f64, f64, f64),
}

/// The most a hand's frame magnifies the pixels last rendered before it renders the view again.
const MAX_STRETCH: f64 = 1.5;

/// Where pictures laid at `laid`, the whole photo then lying at `was`, lie once it lies at `now`; none when that
/// stretches them past `MAX_STRETCH` either way or leaves bare a part of `shown` the photo covers.
fn restretched(was: (f64, f64, f64, f64), laid: (f64, f64, f64, f64), now: (f64, f64, f64, f64), shown: (f64, f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    let k = now.2 / was.2;
    if !(k.is_finite() && (1.0 / MAX_STRETCH..=MAX_STRETCH).contains(&k)) {
        return None;
    }
    let at = (now.0 + (laid.0 - was.0) * k, now.1 + (laid.1 - was.1) * k, laid.2 * k, laid.3 * k);
    let (x0, y0) = (shown.0.max(now.0), shown.1.max(now.1));
    let (x1, y1) = ((shown.0 + shown.2).min(now.0 + now.2), (shown.1 + shown.3).min(now.1 + now.3));
    let edge = 0.5;
    let covers = at.0 <= x0 + edge && at.1 <= y0 + edge && at.0 + at.2 >= x1 - edge && at.1 + at.3 >= y1 - edge;
    covers.then_some(at)
}

impl Job {
    /// Whether `other` lays the same pictures as this job, at most Compare's share and split differing.
    fn renders_as(&self, other: &Job) -> bool {
        self.shows_as(other) && self.viewport == other.viewport && self.coarse == other.coarse && self.edit == other.edit
    }

    /// Whether `other` shows the same photo as this job, as edited, at most where the view lays it differing.
    fn shows_as(&self, other: &Job) -> bool {
        let Job { photo, path, settings, before, without, viewport: _, stage, canvas, mat, coarse: _, edit: _, blend: _, split: _, serial: _ } = self;
        // The same edit is most often the same Arc, so a hand's frame compares no settings field by field.
        let same = |a: &Arc<PipelineSettings>, b: &Arc<PipelineSettings>| Arc::ptr_eq(a, b) || a == b;
        *photo == other.photo
            && *path == other.path
            && same(settings, &other.settings)
            && match (before, &other.before) {
                (Some(a), Some(b)) => same(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && *without == other.without
            && *stage == other.stage
            && *canvas == other.canvas
            && *mat == other.mat
    }
}

/// The render thread's own: the GPU, the engine, the kernels and what it keeps between frames.
struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    engine: Shared,
    negatives: Negatives,
    display: display::Gpu,
    blit: Option<Blit>,
    /// The photo's encoded picture and the one crossfaded over it, kept while their size holds, with the render each
    /// holds encoded, so a pan laying the same render again encodes nothing.
    targets: [Option<((u32, u32), wgpu::Texture, u64)>; 2],
    whole: Whole,
    /// The views that need the full resolution, read by the one thread that builds it.
    building: Arc<Latest<Job>>,
    canvas: Arc<Mutex<Option<Canvas>>>,
    look: Arc<Mutex<Look>>,
    asked: Arc<Latest<Job>>,
    shown: Arc<AtomicU32>,
    /// The last acquire ran out of time: its job is asked again.
    timed_out: bool,
    /// The last frame's submission, which the next job waits for, so the GPU never holds more than one frame's work.
    in_flight: Option<wgpu::SubmissionIndex>,
    /// What the target slots hold, when the last frame encoded both pictures.
    encoded: Option<Encoded>,
}

/// The screen: the window's canvas, the view the finger lays, and the render thread's slot.
pub(crate) struct Screens {
    canvas: Arc<Mutex<Option<Canvas>>>,
    look: Arc<Mutex<Look>>,
    asked: Arc<Latest<Job>>,
    /// The last job asked, which a gesture asks again on its new view.
    last: Arc<Mutex<Option<Job>>>,
    whole: Whole,
    /// The photos to decode ahead, the latest list replacing one not yet taken.
    ahead: Arc<Latest<Vec<String>>>,
    /// The photo whose first frame the watcher waits for, plus one; none at zero.
    awaited: Arc<AtomicU32>,
    watcher: Arc<Mutex<Option<Box<dyn Watcher>>>>,
    /// The surface as configured, for the screen to show while its drawing is checked on phones.
    info: Mutex<String>,
    /// Frames laid on the surface since it was attached.
    shown: Arc<AtomicU32>,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The display kernel a loupe encodes with, made on its first use.
    loupe: Mutex<Option<display::Gpu>>,
    /// The viewer's work in flight, which an export yields to.
    pub viewing: Arc<Viewing>,
    /// The photo the hand asked last: a first frame decoding for one left stops.
    pub asking: crate::asked::Asked,
    frames: Arc<Frames>,
}

/// The viewer's work in flight: photos opening, and a frame of the screen asked or painting. An export waits on it at
/// each stage a frame reaches, so the photo the hand looks at renders first.
#[derive(Default)]
pub(crate) struct Viewing {
    busy: Mutex<(u32, bool)>,
    idle: Condvar,
}

impl Viewing {
    /// A photo opening, its work counted until the guard drops.
    pub fn opening(&self) -> Opening<'_> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner).0 += 1;
        Opening(self)
    }

    /// A frame painted: the viewer's work ends unless another frame is `waiting`, read under the lock `ask` takes.
    fn painted(&self, waiting: impl FnOnce() -> bool) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if !waiting() {
            busy.1 = false;
            if busy.0 == 0 {
                self.idle.notify_all();
            }
        }
    }

    /// Waits while the viewer works, `most` at the longest, so an export never starves.
    pub fn yielded(&self, most: std::time::Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.0 > 0 || b.1);
    }
}

/// A photo opening, counted in the viewer's work while it lives.
pub(crate) struct Opening<'a>(&'a Viewing);

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        let mut busy = self.0.busy.lock().unwrap_or_else(PoisonError::into_inner);
        busy.0 = busy.0.saturating_sub(1);
        if busy.0 == 0 && !busy.1 {
            self.0.idle.notify_all();
        }
    }
}

impl Screens {
    pub fn new(gpu: &Device, engine: Shared, negatives: Negatives) -> Screens {
        let (canvas, look, asked): (Arc<Mutex<Option<Canvas>>>, Arc<Mutex<Look>>, Arc<Latest<Job>>) = Default::default();
        let (awaited, watcher): (Arc<AtomicU32>, Arc<Mutex<Option<Box<dyn Watcher>>>>) = Default::default();
        let shown: Arc<AtomicU32> = Arc::default();
        let (whole, last): (Whole, Arc<Mutex<Option<Job>>>) = Default::default();
        let (building, ahead): (Arc<Latest<Job>>, Arc<Latest<Vec<String>>>) = Default::default();
        let viewing: Arc<Viewing> = Arc::default();
        let asking = crate::asked::Asked::default();
        let frames: Arc<Frames> = Arc::default();
        let _ = std::thread::Builder::new().name("whole".into()).spawn({
            let (building, whole, engine, asked, canvas, last) = (building.clone(), whole.clone(), engine.clone(), asked.clone(), canvas.clone(), last.clone());
            move || build_wholes(&building, &whole, &engine, &asked, &canvas, &last)
        });
        let _ = std::thread::Builder::new().name("ahead".into()).spawn({
            let ahead = ahead.clone();
            move || read_ahead(&ahead)
        });
        let mut painter = Painter {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            engine,
            negatives,
            display: display::Gpu::new(&gpu.device),
            blit: None,
            targets: Default::default(),
            whole: whole.clone(),
            building,
            canvas: canvas.clone(),
            look: look.clone(),
            asked: asked.clone(),
            shown: shown.clone(),
            timed_out: false,
            in_flight: None,
            encoded: None,
        };
        let (waits, told, working, asked_last, counted) = (awaited.clone(), watcher.clone(), viewing.clone(), asking.clone(), frames.clone());
        // A wgpu error is told to the person, whose phone shows no log: a frame it voided stays black, its clear too.
        let told_wgpu = watcher.clone();
        gpu.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            let reason = format!("wgpu: {e}");
            oni_engine::timing::line(&reason);
            if let Some(w) = told_wgpu.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                w.refused(reason);
            }
        }));
        let _ = std::thread::Builder::new().name("screen".into()).spawn(move || {
            loop {
                let Taken::Value(job) = painter.asked.take(None) else {
                    continue;
                };
                // A panic ends its frame, not the screen: this thread is the only one that paints.
                painter.timed_out = false;
                // A frame's decode is wanted while its photo is the one asked, the photo the hand moved to opening next.
                let watched = crate::asked::Watched::by(&asked_last.of(job.photo));
                let painted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| painter.paint(&job))).unwrap_or_else(|p| {
                    // What the frame held half built goes with it; the canvas and the view stay whole, so the next frame paints.
                    painter.blit = None;
                    painter.targets = Default::default();
                    painter.encoded = None;
                    painter.canvas.clear_poison();
                    painter.look.clear_poison();
                    Err(format!("The screen's frame panicked: {}", said(p.as_ref())))
                });
                drop(watched);
                // The next job is taken once this frame ran, so notches asked meanwhile give way to the newest, never
                // queued behind it on the GPU, and a frame counts painted once it truly is.
                if let Some(index) = painter.in_flight.take() {
                    let _ = oni_graph::ran(&painter.device, &index);
                }
                // The viewer's work ends with the last frame asked; a frame asked again below is the compositor's, not the hand's.
                working.painted(|| painter.asked.waiting());
                // A frame the compositor gave no image for in its second is asked again, unless a newer one waits.
                if painter.timed_out && !painter.asked.waiting() {
                    painter.asked.put(job.clone());
                }
                if !matches!(painted, Ok(Painted::Unseen)) {
                    counted.painted.fetch_max(job.serial, Ordering::AcqRel);
                }
                match painted {
                    Ok(Painted::Laid(moved, first)) => {
                        let watcher = told.lock().ok();
                        let watcher = watcher.as_ref().and_then(|w| w.as_ref());
                        if let (Some(shown), Some(w)) = (moved, watcher) {
                            w.displayed(shown);
                        }
                        if let (Some((width, height)), Some(w)) = (first, watcher) {
                            w.presented(width, height);
                        }
                        if waits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
                            && let Some(w) = watcher
                        {
                            w.landed(job.photo);
                        }
                    }
                    Ok(Painted::Unseen) => {}
                    // A photo that cannot render is not waited for: the screen shows its ground and the strip goes on.
                    // A decode called off as its photo was left says nothing: the photo asked since paints next.
                    Err(e) if e.is_empty() => {}
                    Err(e) => {
                        oni_engine::timing::line(&format!("screen: {e}"));
                        if let Some(w) = told.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                            w.refused(e.clone());
                        }
                        if waits.compare_exchange(job.photo + 1, 0, Ordering::AcqRel, Ordering::Relaxed).is_ok()
                            && let Some(w) = told.lock().ok().as_ref().and_then(|w| w.as_ref())
                        {
                            w.landed(job.photo);
                        }
                    }
                }
            }
        });
        Screens {
            canvas,
            look,
            asked,
            last,
            whole,
            ahead,
            awaited,
            watcher,
            info: Mutex::default(),
            shown,
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            loupe: Mutex::default(),
            viewing,
            asking,
            frames,
        }
    }

    /// The full resolution let go, as another photo opens or the system runs short of memory: about 8 bytes a pixel.
    pub fn release(&self) {
        if let Ok(mut whole) = self.whole.lock() {
            *whole = None;
        }
    }

    /// `why` told to the watcher.
    pub fn refuse(&self, why: String) {
        if let Some(w) = self.watcher.lock().ok().as_ref().and_then(|w| w.as_ref()) {
            w.refused(why);
        }
    }

    /// Where photo `index` of `full` pixels, turned by `turn`, would lie once opened as `opened` lays it; the view unmoved.
    pub(crate) fn placed(&self, index: u32, full: Option<(f64, f64)>, turn: Turn, keep: bool) -> Option<Displayed> {
        let mut look = self.look();
        look.opened(index, full, turn, keep);
        look.displayed()
    }

    fn ask(&self, mut job: Job) {
        job.serial = self.frames.asked.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut last) = self.last.lock() {
            *last = Some(job.clone());
        }
        // Asked under the viewer's lock, so the painter never reads the queue empty between this job and its mark.
        let mut busy = self.viewing.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.asked.put(job);
        busy.1 = true;
    }

    /// Where the photo now lies told to the watcher, once each time it moves.
    pub fn tell(&self) {
        let moved = self.look.lock().ok().and_then(|mut look| look.moved());
        if let (Some(at), Some(w)) = (moved, self.watcher.lock().ok().as_ref().and_then(|w| w.as_ref())) {
            w.displayed(at);
        }
    }

    /// The last job asked again on the view as it now stands.
    fn again(&self, coarse: bool) {
        let look = self.look();
        let Some(job) = self.last.lock().ok().and_then(|l| l.clone()) else {
            return;
        };
        // A reference of another kind, or of none, is made again from the settings the job lays.
        let kept = job.before.filter(|_| job.without == look.without);
        let before = look.compares().then(|| kept.unwrap_or_else(|| Arc::new(reference(look.without.as_deref(), &job.settings))));
        let (without, split) = (look.without.clone(), look.split());
        let (viewport, stage, canvas, mat) = (look.viewport, look.stage, look.canvas, look.mat);
        self.ask(Job { viewport, stage, canvas, mat, coarse, edit: false, before, without, blend: look.compare as f32, split, ..job });
    }

    fn look(&self) -> Look {
        self.look.lock().map(|l| l.clone()).unwrap_or_default()
    }

    fn view(&self, change: impl FnOnce(&mut Look)) {
        if let Ok(mut look) = self.look.lock() {
            change(&mut look);
        }
    }
}

/// The full resolution a view reads past its preview, built one at a time so a repaint never starts a second decode of
/// 0.4 to 1.4 GB; the last job is then asked again sharp, never the job that began the build.
fn build_wholes(building: &Latest<Job>, whole: &Whole, engine: &Shared, asked: &Latest<Job>, canvas: &Mutex<Option<Canvas>>, last: &Mutex<Option<Job>>) {
    // A photo left, or a screen gone, wants no full resolution.
    let wanted =
        |path: &str| canvas.lock().unwrap_or_else(PoisonError::into_inner).is_some() && last.lock().is_ok_and(|l| l.as_ref().is_some_and(|j| *j.path == *path));
    loop {
        let Taken::Value(job) = building.take(None) else {
            continue;
        };
        let reading = Reading::of(&job.settings);
        let held = whole.lock().is_ok_and(|w| w.as_ref().is_some_and(|(p, r, _)| **p == *job.path && *r == reading));
        if held || !wanted(&job.path) {
            continue;
        }
        // LibRaw's half size, the opening's own decode read back from the disk: the phone never demosaics a whole frame.
        let Ok(decoded) = render::decode_for(Path::new(&*job.path), reading.clone(), oni_decode::HALF) else {
            continue;
        };
        let Ok(full) = engine.full(decoded) else {
            continue;
        };
        // Checked under the lock `release` takes, so a photo left while this one built is never kept.
        match whole.lock() {
            Ok(mut w) if wanted(&job.path) => *w = Some((job.path.to_string(), reading, full)),
            _ => continue,
        }
        // A finger still down asks again sharp when it lifts.
        let sharp = last.lock().ok().and_then(|l| l.clone()).filter(|j| !j.coarse);
        if let Some(job) = sharp.filter(|_| !asked.waiting()) {
            asked.put(job);
        }
    }
}

/// The photos of each list decoded into the disk cache in order, behind any decode the hand waits on; a newer list
/// replaces one under way.
fn read_ahead(ahead: &Arc<Latest<Vec<String>>>) {
    oni_engine::decode_gate::in_background();
    let newer = ahead.clone();
    oni_engine::decode_gate::only_while(move || !newer.waiting());
    while let Taken::Value(paths) = ahead.take(None) {
        for path in paths {
            if ahead.waiting() {
                break;
            }
            render::keep(Path::new(&path), &Reading::of(&crate::roll::kept(&path)));
        }
    }
}

impl Painter {
    fn whole(&self, path: &str, reading: &Reading) -> Option<Source> {
        self.whole.lock().ok()?.as_ref().filter(|(p, r, _)| p == path && r == reading).map(|(.., s)| s.clone())
    }

    /// The full resolution built behind the frame, by the one thread that builds it, the latest view replacing one not
    /// yet taken.
    fn build_whole(&self, job: &Job) {
        self.building.put(job.clone());
    }

    /// The job rendered and laid on the window; once it reached the screen, where it laid the photo if that moved.
    fn paint(&mut self, job: &Job) -> Result<Painted, String> {
        if self.canvas.lock().unwrap_or_else(PoisonError::into_inner).is_none() {
            return Ok(Painted::Unseen);
        }
        let reading = Reading::of(&job.settings);
        let whole = self.whole(&job.path, &reading);
        // Compare's share or its split alone moved: the pictures last encoded are laid again, nothing rendered.
        let again = self.encoded.as_ref().filter(|e| e.over && e.job.renders_as(job) && e.whole == whole.is_some()).map(|e| e.laid);
        if let Some(laid) = again
            && let (Some((_, photo, _)), Some((_, over, _))) = (self.targets[0].clone(), self.targets[1].clone())
        {
            let pictures = Pictures { photo: &photo, over: Some((&over, job.blend)), split: job.split };
            return Ok(self.present(pictures, laid)?.map_or(Painted::Unseen, |first| Painted::Laid(None, first)));
        }
        // A hand moving the view lays the last pictures where the photo now lies while they still cover what it shows.
        let kept = self.encoded.as_ref().filter(|e| job.coarse && e.job.shows_as(job) && e.whole == whole.is_some());
        if let Some(&Encoded { over, laid, full, image, .. }) = kept {
            let framing = Framing { full, stage: job.stage, mat: job.mat };
            let drawn = framing.drawn(&job.viewport, job.canvas);
            let (x, y, w, h) = framing.image(&job.viewport);
            let now = (x + job.stage.at.0, y + job.stage.at.1, w, h);
            let shown = (drawn.at.0, drawn.at.1, drawn.size.0, drawn.size.1);
            let over = if over { self.targets[1].clone().map(|(_, o, _)| o) } else { None };
            if let (Some(laid), Some((_, photo, _))) = (restretched(image, laid, now, shown), self.targets[0].clone()) {
                let pictures = Pictures { photo: &photo, over: over.as_ref().map(|o| (o, job.blend)), split: job.split };
                let Some(first) = self.present(pictures, laid)? else {
                    return Ok(Painted::Unseen);
                };
                let moved = self.look.lock().ok().and_then(|mut look| look.photo.is_none_or(|open| open == job.photo).then(|| look.moved()).flatten());
                return Ok(Painted::Laid(moved, first));
            }
        }
        // A hand that keeps the scale renders sharp, so its region is the one its lift lays without a render.
        let held_scale = self.encoded.as_ref().is_some_and(|e| e.job.viewport.scale == job.viewport.scale);
        self.encoded = None;
        let negative = self.negatives.of(&self.engine, &job.path, reading.clone())?;
        let framing = Framing { full: negative.shown(&job.settings), stage: job.stage, mat: job.mat };
        let drawn = framing.drawn(&job.viewport, job.canvas);
        let view = render::View { viewport: framing.engine(&job.viewport, drawn), size: drawn.size, full: whole.clone(), coarse: job.coarse && !held_scale, edit: job.edit };
        let (after, before, placed) = {
            let mut engine = self.engine.lock()?;
            let (after, placed) = engine.resident(&negative, &job.settings, Some(&view))?;
            let before = engine.before(&negative, job.before.as_deref(), Some(&view))?;
            (after, before, placed)
        };
        // The reference whole once it covers the photo, the photo alone while it lies under it; a split keeps both.
        let (photo, over) = match before {
            Some(before) if job.blend >= 1.0 && job.split.is_none() => (before, None),
            before => (after, before.filter(|_| job.blend > 0.0 || job.split.is_some())),
        };
        let photo = self.encoded(0, &photo)?;
        let over = over.map(|o| self.encoded(1, &o)).transpose()?;
        let (at, size) = (drawn.at, drawn.size);
        let laid = placed.map_or((at.0, at.1, size.0, size.1), |p| (at.0 + p.x, at.1 + p.y, p.width, p.height));
        if let Some(p) = &placed {
            let (x, y, w, h) = framing.image(&job.viewport);
            let image = (x + job.stage.at.0, y + job.stage.at.1, w, h);
            self.encoded = Some(Encoded { job: job.clone(), whole: whole.is_some(), over: over.is_some(), laid, full: p.full, image });
        }
        let pictures = Pictures { photo: &photo, over: over.as_ref().map(|o| (o, job.blend)), split: job.split };
        let Some(first) = self.present(pictures, laid)? else {
            return Ok(Painted::Unseen);
        };
        let Some(p) = placed else {
            return Ok(Painted::Laid(None, first));
        };
        let turn = Turn::of(&job.settings);
        // A frame of a photo left still painting tells nothing of the one opened since.
        let moved = self.look.lock().ok().and_then(|mut look| {
            if look.photo.is_some_and(|open| open != job.photo) {
                return None;
            }
            (look.full, look.turn) = (p.full, turn);
            look.moved()
        });
        let preview = f64::from(negative.size().0) / negative.full_width.max(1.0);
        let framing = Framing { full: p.full, ..framing };
        let scale = framing.scale(&job.viewport);
        // Asked as soon as a hand's view reads past the preview, so the full resolution is under way before it lifts.
        if whole.is_none() && viewport::enlarged(scale, preview, p.at_full_resolution) {
            self.build_whole(job);
        }
        Ok(Painted::Laid(moved, first))
    }

    /// `source` encoded for the screen in target `slot`, kept while its size holds.
    fn encoded(&mut self, slot: usize, source: &Source) -> Result<wgpu::Texture, String> {
        let e = source.extent();
        let texture = match &self.targets[slot] {
            Some((_, t, id)) if *id == source.id() => return Ok(t.clone()),
            Some((size, t, _)) if *size == (e.w, e.h) => t.clone(),
            _ => display::Gpu::target(&self.device, e.w, e.h),
        };
        let picture = source.view().ok_or("a resident render is one texture")?;
        self.display.run(&self.device, &self.queue, picture, &Params::new(Screen::Srgb, e.w, e.h, 0), &texture);
        self.targets[slot] = Some(((e.w, e.h), texture.clone(), source.id()));
        Ok(texture)
    }

    /// `pictures` laid at `laid`, `x`, `y`, `w`, `h` in the surface's pixels from its top left, then shown; once shown,
    /// the surface's size if it is the first frame laid on it.
    fn present(&mut self, pictures: Pictures, laid: (f64, f64, f64, f64)) -> Result<Option<Option<(u32, u32)>>, String> {
        let mut held = self.canvas.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(c) = held.as_mut() else {
            return Ok(None);
        };
        if !c.configured {
            c.configure(&self.device)?;
        }
        // wgpu reports a pass it refuses to the device's handler alone, and presents the frame cleared to black.
        let drawn = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        if self.blit.as_ref().is_none_or(|b| b.format != c.config.format) {
            self.blit = Some(Blit::new(&self.device, c.config.format));
        }
        let blit = self.blit.as_mut().ok_or("no blit")?;
        // A surface outdated or lost is configured again once and asked again, as wgpu documents.
        let frame = match c.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                c.configure(&self.device)?;
                c.surface.get_current_texture()
            }
            other => other,
        };
        let frame = match frame {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            // The compositor holds every image while the app is away: wgpu says to skip the frame and ask again later.
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.timed_out = true;
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(None),
            other => return Err(format!("the screen's surface gave no frame: {other:?}")),
        };
        // Laid on the whole surface, which the view's region may not fill.
        let corners = corners(laid, (f64::from(c.config.width), f64::from(c.config.height)));
        let target = frame.texture.create_view(&Default::default());
        self.in_flight = Some(blit.draw(&self.device, &self.queue, &target, Laying { corners, srgb: c.srgb, pictures }));
        if let Some(refused) = pollster::block_on(drawn.pop()) {
            return Err(format!("the screen's surface was left undrawn: {refused}"));
        }
        self.queue.present(frame);
        self.shown.fetch_add(1, Ordering::Relaxed);
        Ok(Some(std::mem::take(&mut c.fresh).then_some((c.config.width, c.config.height))))
    }
}

/// `region`'s RGBA pixels of `size` laid at `laid`, `x`, `y`, `w`, `h` in a square of `side` pixels, each pixel the
/// nearest the region holds, the rest ONI's ground.
fn laid_on_ground(region: &[u8], size: (usize, usize), (x, y, w, h): (f64, f64, f64, f64), side: usize) -> Vec<u8> {
    let ground = (GROUND * 255.0).round() as u8;
    let mut out = Vec::with_capacity(side * side * 4);
    for row in 0..side {
        for column in 0..side {
            let (u, v) = ((column as f64 + 0.5 - x) / w, (row as f64 + 0.5 - y) / h);
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                let (i, j) = (((u * size.0 as f64) as usize).min(size.0 - 1), ((v * size.1 as f64) as usize).min(size.1 - 1));
                out.extend_from_slice(&region[(j * size.0 + i) * 4..][..4]);
            } else {
                out.extend([ground, ground, ground, 255]);
            }
        }
    }
    out
}

/// A panic's own words, as `panic!` and the standard library's asserts lay them.
fn said(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "no words".into())
}

#[cfg(target_os = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}

/// The native window behind a Java `Surface`, one reference taken that `attach` hands to the canvas.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_fr_courtillon_onimobile_roll_Native_window(env: *mut c_void, _class: *mut c_void, surface: *mut c_void) -> i64 {
    // SAFETY: called by the JVM with its own environment and a live Surface.
    unsafe { ANativeWindow_fromSurface(env, surface) as i64 }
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
        config.present_mode = wgpu::PresentMode::Fifo;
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

    /// The window let go, before its surface is destroyed.
    pub fn detach(&self) {
        // The swapchain goes before Android destroys its window, whatever a frame left in the lock.
        *self.screens.canvas.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.screens.canvas.clear_poison();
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
        self.screens.view(|look| look.hand = None);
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

    /// A split of the photo at the seam `seam`, its x in surface pixels, as `gesture` and `on_photo` count them, so it
    /// stands upright however the photo is zoomed, turned or mirrored: left of it Compare's reference by `compare`'s
    /// share, right of it the same share less `after`, 0 to 1, as the photo comes back; none ends the split.
    pub fn split(&self, seam: Option<f64>, after: f64) {
        self.screens.view(|look| look.split = seam.map(|x| (x, after.clamp(0.0, 1.0))));
        self.screens.again(false);
    }

    /// Compare's reference made of the photo with control `id` alone at rest, none back to the photo before any edit;
    /// false, and nothing laid, where that control already stands at rest. No step, no sidecar written.
    pub fn compare_without(&self, id: Option<String>) -> bool {
        let rests = match id.as_deref() {
            None => true,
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

    /// The open photo developed as the screen shows it, Compare left out: a square `side` pixels across centred on the
    /// photo's point `x`, `y`, fractions from its top left, at `magnify` times the scale shown; ONI's ground off the
    /// photo. Read from what is resident, the full resolution only once built, never building it.
    pub fn loupe(&self, x: f64, y: f64, magnify: f64, side: u32) -> Done<Picture> {
        let (look, side) = (self.screens.look(), side.max(1));
        if look.stage.size.0 < 1.0 || look.stage.size.1 < 1.0 {
            return Err(failed(tr("The photo is not on the screen.")));
        }
        let mut st = self.lock();
        let (path, settings) = (st.path()?, st.settings().clone());
        let negative = st.negative()?;
        let full = negative.shown(&settings);
        let scale = magnify * Framing { full, ..look.framing() }.scale(&look.viewport);
        let viewport = Viewport { scale: Some(scale), offset: ((0.5 - x) * full.0 * scale, (0.5 - y) * full.1 * scale) };
        let size = f64::from(side);
        let reading = Reading::of(&settings);
        let whole = self.screens.whole.lock().ok().and_then(|w| w.as_ref().filter(|(p, r, _)| *p == path && *r == reading).map(|(.., s)| s.clone()));
        let view = render::View { viewport, size: (size, size), full: whole, coarse: false, edit: false };
        let (source, placed) = st.engine.lock()?.magnified(&negative, &settings, &view)?;
        drop(st);
        let e = source.extent();
        let picture = source.view().ok_or_else(|| failed(tr("A loupe's region is one texture.")))?;
        let s = &self.screens;
        let target = display::Gpu::target(&s.device, e.w, e.h);
        {
            let mut kernel = s.loupe.lock().unwrap_or_else(PoisonError::into_inner);
            let kernel = kernel.get_or_insert_with(|| display::Gpu::new(&s.device));
            kernel.run(&s.device, &s.queue, picture, &Params::new(Screen::Srgb, e.w, e.h, 0), &target);
        }
        let region = display::read_back(&s.device, &s.queue, &target, e.w, e.h).ok_or_else(|| failed(tr("The loupe could not be read back.")))?;
        let laid = placed.map_or((0.0, 0.0, size, size), |p| (p.x, p.y, p.width, p.height));
        let side = side as usize;
        Ok(Picture::of((laid_on_ground(&region, (e.w as usize, e.h as usize), laid, side), side, side)))
    }

    /// Where the screen point `x`, `y` lies on the photo shown, in fractions from its top left; none off the photo.
    pub fn on_photo(&self, x: f64, y: f64) -> Option<Vec<f64>> {
        self.screens.look().on_photo((x, y)).map(|(fx, fy)| vec![fx, fy])
    }
}

impl Look {
    fn framing(&self) -> Framing {
        Framing { full: self.full, stage: self.stage, mat: self.mat }
    }

    /// The surface of `canvas` pixels with `bands` over its edges: the photo fitted in what is left, a view at rest held
    /// lawful there, a hand's loose one left to it.
    fn stage_on(&mut self, canvas: (f64, f64), bands: Bands) {
        self.canvas = canvas;
        self.bands = bands;
        self.stage = Stage::of(canvas, bands);
        if self.hand.is_none() {
            self.viewport = self.framing().rest(&self.viewport);
        }
    }

    /// Where the photo now lies, when that is not where the watcher was last told.
    fn moved(&mut self) -> Option<Displayed> {
        let now = self.displayed();
        (now.is_some() && now != self.told).then(|| {
            self.told = now;
            now
        })?
    }

    /// The view as the screen lays it; none while the image's size is unknown.
    fn displayed(&self) -> Option<Displayed> {
        (self.full.0 > 0.0).then(|| Displayed::of(&self.viewport, &self.framing(), self.turn))
    }

    /// A pinch of `zoom` about `at` and a drag of `by`, in surface pixels, as the hand feels them: past Fit or near the
    /// stop the scale gives way, past an edge the pan follows a third, and Fit and 100 % hold the scale a moment.
    fn gesture(&mut self, zoom: f64, at: (f64, f64), by: (f64, f64)) -> Felt {
        let framing = self.framing();
        if self.full.0 <= 0.0 {
            return Felt { fitted: true, scale: 0.0, caught: None, bound: false, loose: false };
        }
        let (fit, current) = (framing.fit(), framing.scale(&self.viewport));
        let most = hand::most(fit);
        let mut held = self.hand.unwrap_or_else(|| {
            let raw = hand::raw(current, fit, most);
            Hand { raw, caught: hand::detent(raw, None, fit), bound: false }
        });
        let was = held.caught;
        held.raw = (held.raw * zoom).max(hand::floor(fit));
        held.caught = hand::detent(held.raw, held.caught, fit);
        let to = held.caught.map_or_else(|| hand::shown(held.raw, fit, most), |d| d.scale(fit));
        let anchored = framing.about(&self.viewport, to, self.stage.local(at));
        let limit = framing.limit(to);
        let raw = |shown: f64, by: f64, limit: f64| hand::pan_raw(shown, limit) + by;
        let pulled = (raw(anchored.0, by.0, limit.0), raw(anchored.1, by.1, limit.1));
        let offset = (hand::pan_shown(pulled.0, limit.0, self.reach), hand::pan_shown(pulled.1, limit.1, self.reach));
        self.viewport = Viewport { scale: (held.caught != Some(Detent::Fit)).then_some(to), offset };
        // A pan meets its stop pushed out past its whole overshoot, and stands on it until it moves back in.
        let spent = |pulled: f64, by: f64, limit: f64| {
            let past = pulled.abs() - limit;
            past > 0.0 && past >= self.reach / hand::DRAG - 1e-9 && (held.bound || (by != 0.0 && by.signum() == pulled.signum()))
        };
        let stopped = to >= most || spent(pulled.0, by.0, limit.0) || spent(pulled.1, by.1, limit.1);
        let felt = Felt {
            fitted: self.viewport.is_fitted(),
            scale: to,
            caught: held.caught.filter(|_| held.caught != was),
            bound: stopped && !held.bound,
            loose: framing.rest(&self.viewport) != self.viewport,
        };
        held.bound = stopped;
        self.hand = Some(held);
        felt
    }

    /// The view set whole: `scale` against the full resolution, none fitted, with the photo's point `cx`, `cy` at the
    /// stage's centre; `held` by an animation it may pass where a hand's pinch and pan reach, else it lies lawful.
    fn set(&mut self, scale: Option<f64>, centre: (f64, f64), held: bool) {
        self.hand = None;
        let framing = self.framing();
        if self.full.0 <= 0.0 {
            self.viewport.fit();
            return;
        }
        let fit = framing.fit();
        if !held {
            let lawful = scale.filter(|s| *s > fit).map(|s| s.min(hand::most(fit)));
            self.viewport = framing.rest(&framing.at(lawful, centre));
            return;
        }
        let s = scale.map(|s| s.clamp(hand::least(fit), hand::most(fit)));
        let mut v = framing.at(s, centre);
        let limit = framing.limit(framing.scale(&v));
        let reach = |o: f64, l: f64| o.clamp(-(l + self.reach), l + self.reach);
        v.offset = (reach(v.offset.0, limit.0), reach(v.offset.1, limit.1));
        self.viewport = v;
    }

    /// The view as `set` takes it: its scale, none fitted, and the photo's point at the stage's centre.
    fn view(&self) -> View {
        let (cx, cy) = self.framing().centred(&self.viewport);
        View { scale: self.viewport.scale, cx, cy }
    }

    /// The lawful view the one shown comes to rest at.
    fn rest(&self) -> View {
        let framing = self.framing();
        let rest = framing.rest(&self.viewport);
        let (cx, cy) = framing.centred(&rest);
        View { scale: rest.scale, cx, cy }
    }

    /// The look laid for photo `index` of `full` pixels as its header reads, turned by `turn`: the view kept where the one
    /// shown was zoomed on a frame of the same shape, its scale and centre carried, else fitted.
    fn opened(&mut self, index: u32, full: Option<(f64, f64)>, turn: Turn, keep: bool) {
        let (before, framing) = (self.viewport, self.framing());
        let kept = full.filter(|_| keep && !before.is_fitted() && self.full.0 > 0.0).and_then(|new| {
            let near = |a: f64, b: f64| (a / b - 1.0).abs() <= KEEP_SHAPE;
            let (old, now) = (self.full, Framing { full: new, ..framing });
            near(new.0 / new.1, old.0 / old.1).then(|| {
                let s = framing.scale(&before);
                let s = if near(new.0, old.0) && near(new.1, old.1) { s } else { s / framing.fit() * now.fit() };
                now.rest(&now.at(Some(s), framing.centred(&before)))
            })
        });
        self.viewport = kept.unwrap_or_default();
        (self.full, self.turn, self.photo, self.hand) = (full.unwrap_or_default(), turn, Some(index), None);
    }

    fn toggle(&mut self, at: (f64, f64)) {
        self.hand = None;
        if self.viewport.is_fitted() && self.full.0 > 0.0 {
            self.framing().zoom_to(&mut self.viewport, 1.0, self.stage.local(at));
        } else {
            self.viewport.fit();
        }
    }

    fn on_photo(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let p = self.displayed()?.photo;
        let (fx, fy) = ((x - p.left) / (p.right - p.left), (y - p.top) / (p.bottom - p.top));
        ((0.0..=1.0).contains(&fx) && (0.0..=1.0).contains(&fy)).then_some((fx, fy))
    }
}

/// A view as `set_view` takes it: its scale against the full resolution (1 at 100 %), none fitted, and the photo's point
/// at the stage's centre, in fractions from its top left.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct View {
    pub scale: Option<f64>,
    pub cx: f64,
    pub cy: f64,
}

/// Another photo keeps the loupe where its shape, and to keep its scale its size, lies within 2 % of the one left.
const KEEP_SHAPE: f64 = 0.02;

/// The view's zoom, as the screen's readout says it.
#[derive(uniffi::Record)]
pub struct Zoom {
    pub fitted: bool,
    pub scale: f64,
}

impl Core {
    /// The open photo asked of the screen as its settings now stand.
    pub(crate) fn draw(&self) {
        let (photo, path, settings, edit) = {
            let st = self.lock();
            let Some(i) = st.open else { return };
            let Ok(path) = st.path() else { return };
            (i as u32, path, st.settings().clone(), st.store.holding())
        };
        let look = self.screens.look();
        let before = look.compares().then(|| Arc::new(reference(look.without.as_deref(), &settings)));
        let (without, split) = (look.without.clone(), look.split());
        let (viewport, stage, canvas, mat) = (look.viewport, look.stage, look.canvas, look.mat);
        let (path, settings) = (Arc::from(path), Arc::new(settings));
        self.screens.ask(Job { photo, path, settings, before, without, blend: look.compare as f32, split, viewport, stage, canvas, mat, coarse: false, edit, serial: 0 });
    }

    /// Another photo opened, of `full` pixels as its header reads them cut and turned by `turn`: the loupe kept where
    /// `keep` lets it, else fitted; its first frame awaited, its neighbours decoded ahead into the disk cache.
    pub(crate) fn opened(&self, index: u32, neighbours: Vec<String>, full: Option<(f64, f64)>, turn: Turn, keep: bool) {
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
        self.screens.ahead.put(neighbours);
    }

    /// A roll opened: the view fitted, no photo's size known until one opens.
    pub(crate) fn unlooked(&self) {
        self.screens.view(|look| {
            look.viewport.fit();
            (look.full, look.photo, look.hand, look.told) = ((0.0, 0.0), None, None, None);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the device refuses of `make`, in its own words.
    fn refused(device: &wgpu::Device, make: impl FnOnce()) -> Option<String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        make();
        pollster::block_on(scope.pop()).map(|e| e.to_string())
    }

    #[test]
    fn a_panic_is_told_in_its_own_words() {
        let caught = std::panic::catch_unwind(|| panic!("index {} out of range", 7)).unwrap_err();
        assert_eq!(said(caught.as_ref()), "index 7 out of range");
        let fixed = std::panic::catch_unwind(|| panic!("plain")).unwrap_err();
        assert_eq!(said(fixed.as_ref()), "plain");
        // Twin: a payload of neither kind says it has none.
        let other = std::panic::catch_unwind(|| std::panic::panic_any(7_u8)).unwrap_err();
        assert_eq!(said(other.as_ref()), "no words");
    }

    /// A look of an image of `full` pixels on a surface of `canvas` pixels with `inset` over one edge.
    fn looking(full: (f64, f64), canvas: (f64, f64), inset: Bands) -> Look {
        let mut look = Look { full, ..Look::default() };
        look.stage_on(canvas, inset);
        look
    }

    #[test]
    fn a_photo_is_fitted_whole_in_the_stage_a_band_leaves_on_any_edge() {
        // Upright, a 3:2 frame under a sheet 1000 px tall: 1080 wide, centred in the 1000 px above it.
        let upright = looking((6000.0, 4000.0), (1080.0, 2000.0), Bands { bottom: 1000.0, ..Bands::default() }).displayed().unwrap();
        assert_eq!(upright.photo, Bounds { left: 0.0, top: 140.0, right: 1080.0, bottom: 860.0 });
        assert_eq!(upright.stage, Bounds { left: 0.0, top: 0.0, right: 1080.0, bottom: 1000.0 });
        // On its side, a 2:3 frame beside a panel down the left: centred in the 1600 px right of it.
        let beside = looking((4000.0, 6000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() }).displayed().unwrap();
        assert_eq!(beside.photo, Bounds { left: 1240.0, top: 0.0, right: 1960.0, bottom: 1080.0 });
        assert_eq!((beside.scale, beside.fit, beside.fitted), (0.18, 0.18, true));
        // Twin: the stage laid from the surface's corner puts the frame under the panel's edge.
        let cornered = Displayed::of(
            &Viewport::default(),
            &Framing { full: (4000.0, 6000.0), stage: Stage { at: (0.0, 0.0), size: (1600.0, 1080.0) }, mat: Mat::default() },
            Turn::default(),
        );
        assert_ne!(cornered.photo, beside.photo);
        assert_eq!(Stage::of((1080.0, 2000.0), Bands { bottom: 2500.0, ..Bands::default() }).size, (1080.0, 1.0), "a band past the surface leaves a pixel");
    }

    const MAT: Mat = Mat { left: 40.0, top: 120.0, right: 40.0, bottom: 200.0, release: 2.0, bias: 0.4, panorama: 3.0 };

    /// A look of an image of `full` pixels on an upright 1080 by 2000 surface, `inset` over its foot, inside `MAT`.
    fn matted(full: (f64, f64), inset: f64) -> Look {
        let mut look = Look { full, mat: MAT, ..Look::default() };
        look.stage_on((1080.0, 2000.0), Bands { bottom: inset, ..Bands::default() });
        look
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_photo_is_fitted_inside_the_mat_its_height_to_spare_split_by_the_bias() {
        // A 3:2 frame fitted by its width in the 1000 px the mat leaves across: 667 px tall, 1680 px of room.
        let at = matted((6000.0, 4000.0), 0.0).displayed().unwrap();
        assert!(close(at.fit, 1000.0 / 6000.0) && at.fitted);
        assert!(close(at.photo.left, 40.0) && close(at.photo.right, 1040.0));
        let spare = 1680.0 - 4000.0 * at.fit;
        assert!(close(at.photo.top, 120.0 + 0.4 * spare), "{:?}", at.photo);
        assert!(close(2000.0 - 200.0 - at.photo.bottom, 0.6 * spare));
        // Twin: centred, as a frame with no bias lies, the gap above is a half of the room, not 0.4.
        assert!(!close(at.photo.top, 120.0 + 0.5 * spare));
    }

    #[test]
    fn a_photo_fitted_by_its_height_or_wider_than_the_panorama_is_centred() {
        // A 1:2 frame fitted by its height: the mat's top and foot, centred across.
        let tall = matted((2000.0, 4000.0), 0.0).displayed().unwrap();
        assert!(close(tall.photo.top, 120.0) && close(tall.photo.bottom, 1800.0), "{:?}", tall.photo);
        assert!(close(tall.photo.left - 40.0, 1040.0 - tall.photo.right));
        // A 4:1 panorama has room above and below, shared evenly.
        let wide = matted((8000.0, 2000.0), 0.0).displayed().unwrap();
        assert!(close(wide.photo.top - 120.0, 1800.0 - wide.photo.bottom), "{:?}", wide.photo);
        // Twin: a 3:1 panorama, at the limit, still takes the bias.
        let three = matted((6000.0, 2000.0), 0.0).displayed().unwrap();
        assert!(!close(three.photo.top - 120.0, 1800.0 - three.photo.bottom));
    }

    #[test]
    fn the_mat_melts_with_the_zoom_to_none_at_its_release() {
        let mut look = matted((2000.0, 4000.0), 0.0);
        let fit = look.displayed().unwrap().fit;
        let region = |look: &Look| look.framing().region(look.framing().melted(look.framing().scale(&look.viewport)));
        assert_eq!(region(&look), (40.0, 120.0, 1000.0, 1680.0), "the whole mat at fit");
        look.set(Some(1.5 * fit), (0.5, 0.5), false);
        let (x, y, w, h) = region(&look);
        assert!(close(x, 20.0) && close(y, 60.0) && close(w, 1040.0) && close(h, 1840.0), "half at the midpoint: {:?}", (x, y, w, h));
        look.set(Some(2.0 * fit), (0.5, 0.5), false);
        assert_eq!(region(&look), (0.0, 0.0, 1080.0, 2000.0), "none at its release");
        look.set(Some(3.0 * fit), (0.5, 0.5), false);
        assert_eq!(region(&look), (0.0, 0.0, 1080.0, 2000.0), "none past it");
        // Twin: a mat that never melted would still hold the photo's pan inside its region at release.
        let kept = Framing { mat: Mat { release: 1e9, ..MAT }, ..look.framing() };
        assert!(kept.region(kept.melted(2.0 * fit)).0 > 39.0);
    }

    #[test]
    fn a_band_over_the_foot_leaves_the_mat_s_foot_above_it() {
        let at = matted((4000.0, 5000.0), 700.0).displayed().unwrap();
        assert_eq!(at.stage.bottom, 1300.0);
        assert!(at.stage.bottom - at.photo.bottom >= 200.0 - 1e-6, "{:?}", at.photo);
        assert!(at.photo.top >= 120.0 - 1e-6);
        // Twin: the mat laid on the surface rather than the stage leaves the photo under the band.
        let surface = Framing { stage: Stage::of((1080.0, 2000.0), Bands { bottom: 0.0, ..Bands::default() }), ..matted((4000.0, 5000.0), 700.0).framing() };
        assert!(surface.image(&Viewport::default()).1 + surface.image(&Viewport::default()).3 > 1300.0);
    }

    #[test]
    fn a_double_tap_back_to_fit_lays_the_mat_again_and_a_pinch_holds_its_point() {
        let mut look = matted((6000.0, 4000.0), 300.0);
        let fitted = look.displayed().unwrap();
        let tap = (700.0, 600.0);
        let under = look.on_photo(tap).unwrap();
        look.toggle(tap);
        let after = look.on_photo(tap).unwrap();
        assert!(close(after.0, under.0) && close(after.1, under.1), "{under:?} {after:?}");
        look.gesture(1.3, (500.0, 900.0), (0.0, 0.0));
        look.gesture(1.0, (0.0, 0.0), (-80.0, 40.0));
        look.toggle(tap);
        assert_eq!(look.displayed().unwrap(), fitted);
        // Twin: a pinch about the surface's point rather than the stage's walks the point away on a stage set aside.
        let mut aside = Look { full: (6000.0, 4000.0), mat: MAT, ..Look::default() };
        aside.stage_on((2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
        let tap = (1500.0, 500.0);
        let under = aside.on_photo(tap).unwrap();
        let mut astray = aside.clone();
        aside.gesture(2.0, tap, (0.0, 0.0));
        let framing = astray.framing();
        framing.zoom_to(&mut astray.viewport, 2.0 * framing.fit(), tap);
        let (held, walked) = (aside.on_photo(tap).unwrap(), astray.on_photo(tap).unwrap());
        assert!(close(held.0, under.0) && close(held.1, under.1), "{under:?} {held:?}");
        assert!((walked.0 - under.0).abs() > 0.05);
    }

    #[test]
    fn the_engine_lays_the_photo_where_displayed_says() {
        let mut look = matted((6000.0, 4000.0), 300.0);
        let check = |look: &Look| {
            let framing = look.framing();
            let shown = look.displayed().unwrap();
            let over = framing.drawn(&look.viewport, look.canvas);
            let (x, y, w, h) = framing.engine(&look.viewport, over).placement(framing.full, over.size).image;
            let at = over.at;
            let laid = Bounds { left: at.0 + x, top: at.1 + y, right: at.0 + x + w, bottom: at.1 + y + h };
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
            assert!(
                near(laid.left, shown.photo.left)
                    && near(laid.top, shown.photo.top)
                    && near(laid.right, shown.photo.right)
                    && near(laid.bottom, shown.photo.bottom),
                "{laid:?} {:?}",
                shown.photo
            );
            laid
        };
        let fitted = check(&look);
        look.set(Some(0.4), (0.2, 0.7), false);
        check(&look);
        look.gesture(1.0, (0.0, 0.0), (5000.0, -5000.0));
        check(&look);
        // Twin: the engine's own fitted view ignores the mat and lays the photo wider.
        let framing = look.framing();
        let bare = Viewport::default().placement(framing.full, framing.stage.size).image;
        assert!(bare.2 > fitted.right - fitted.left + 1.0);
    }

    #[test]
    fn a_photo_laid_beside_an_inset_lands_on_the_stage_of_the_surface() {
        let stage = Stage::of((1080.0, 2000.0), Bands { top: 1000.0, ..Bands::default() });
        let (at, size) = (stage.at, stage.size);
        assert_eq!(corners((at.0, at.1, size.0, size.1), (1080.0, 2000.0)), [-1.0, 0.0, 1.0, -1.0]);
        // Twin: laid against the stage instead of the surface, the photo would stretch over the band.
        assert_eq!(corners((at.0, at.1, size.0, size.1), size), [-1.0, -1.0, 1.0, -3.0]);
    }

    #[test]
    fn a_zoomed_photo_is_rendered_under_the_bands_and_a_fitted_one_in_the_stage() {
        let mut look = looking((4000.0, 6000.0), (1080.0, 2000.0), Bands { top: 200.0, bottom: 600.0, ..Bands::default() });
        let rows = |look: &Look, over: Stage| {
            let framing = look.framing();
            let p = framing.engine(&look.viewport, over).placement(framing.full, over.size);
            let top = over.at.1 + p.image.1 + p.visible.1;
            (top, top + p.visible.3)
        };
        let fitted = look.framing().drawn(&look.viewport, look.canvas);
        assert_eq!(fitted, look.stage, "a fitted photo is rendered over the stage alone");
        let (top, bottom) = rows(&look, fitted);
        assert!(top >= 200.0 - 1e-6 && bottom <= 1400.0 + 1e-6, "{top} {bottom}");
        // Twin: the stage's view rendered over the whole surface centres the photo there, past the foot's band.
        let framing = look.framing();
        let astray = framing.engine(&look.viewport, look.stage).placement(framing.full, look.canvas).image;
        assert!(astray.1 + astray.3 > 1400.0 + 1.0, "{astray:?}");
        look.set(Some(0.5), (0.5, 0.5), false);
        let zoomed = look.framing().drawn(&look.viewport, look.canvas);
        assert_eq!(zoomed, Stage { at: (0.0, 0.0), size: (1080.0, 2000.0) });
        let (top, bottom) = rows(&look, zoomed);
        assert!(top <= 1e-6 && bottom >= 2000.0 - 1e-6, "the band rows are covered: {top} {bottom}");
        // Twin: rendered over the stage alone, as fitted, the zoomed photo stops at the bands.
        let (top, bottom) = rows(&look, look.stage);
        assert!(top >= 200.0 - 1e-6 && bottom <= 1400.0 + 1e-6, "{top} {bottom}");
    }

    #[test]
    fn a_view_set_lays_the_point_asked_at_the_stage_centre() {
        let mut look = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
        look.set(Some(1.0), (0.3, 0.6), false);
        let shown = look.displayed().unwrap();
        let point =
            |s: &Displayed, (fx, fy): (f64, f64)| (s.photo.left + fx * (s.photo.right - s.photo.left), s.photo.top + fy * (s.photo.bottom - s.photo.top));
        assert_eq!(point(&shown, (0.3, 0.6)), (1600.0, 540.0));
        assert_eq!((shown.scale, shown.fitted), (1.0, false), "on 100 %, not an ulp beside it");
        // Twin: the offset signed the other way lays the point as far on the other side.
        let mirrored = Displayed::of(&Viewport { scale: Some(1.0), offset: (-1200.0, 400.0) }, &look.framing(), look.turn);
        assert_ne!(point(&mirrored, (0.3, 0.6)), (1600.0, 540.0));
        // A scale no larger than fitted fits, and a point past the edge is held where a pan reaches.
        look.set(Some(0.1), (0.3, 0.6), false);
        assert!(look.viewport.is_fitted());
        look.set(Some(1.0), (1.0, 1.0), false);
        let corner = look.displayed().unwrap().photo;
        assert_eq!((corner.right, corner.bottom), (2400.0, 1080.0));
    }

    #[test]
    fn a_double_tap_holds_the_point_under_it_on_a_stage_set_aside() {
        let mut look = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
        let tap = (1500.0, 500.0);
        let under = look.on_photo(tap).unwrap();
        assert_eq!(look.on_photo((400.0, 500.0)), None, "the band beside the stage is off the fitted photo");
        look.toggle(tap);
        assert_eq!(look.viewport.scale, Some(1.0));
        let after = look.on_photo(tap).unwrap();
        assert!((after.0 - under.0).abs() < 1e-9 && (after.1 - under.1).abs() < 1e-9, "{under:?} {after:?}");
        // Twin: zoomed about the surface's point, not the stage's, the tapped point walks away.
        let mut astray = looking((6000.0, 4000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() });
        astray.viewport.zoom_to(1.0, tap, astray.full, astray.stage.size);
        assert!((astray.on_photo(tap).unwrap().0 - under.0).abs() > 0.05);
        look.toggle(tap);
        assert!(look.viewport.is_fitted());
    }

    #[test]
    fn four_bands_leave_the_photo_fitted_whole_in_what_is_left() {
        let bands = Bands { left: 100.0, top: 200.0, right: 50.0, bottom: 600.0 };
        let look = looking((6000.0, 4000.0), (1080.0, 2000.0), bands);
        assert_eq!((look.stage.at, look.stage.size), ((100.0, 200.0), (930.0, 1200.0)));
        let p = look.displayed().unwrap().photo;
        assert!(close(p.left, 100.0) && close(p.right, 1030.0), "{p:?}");
        assert!(p.top > 200.0 && p.bottom < 1400.0 && close(p.top - 200.0, 1400.0 - p.bottom), "{p:?}");
        // Twin: bands wider and taller than the canvas leave a pixel each way.
        assert_eq!(Stage::of((1080.0, 2000.0), Bands { left: 700.0, top: 1500.0, right: 700.0, bottom: 900.0 }).size, (1.0, 1.0));
    }

    #[test]
    fn where_the_photo_lies_is_told_once_each_time_a_band_moves_it() {
        let mut look = looking((6000.0, 4000.0), (1080.0, 2000.0), Bands::default());
        assert!(look.moved().is_some());
        assert_eq!(look.moved(), None, "told once");
        let below = Bands { bottom: 700.0, ..Bands::default() };
        look.stage_on((1080.0, 2000.0), below);
        assert_eq!(look.moved(), look.displayed(), "a band moves the photo");
        // Twin: the same bands again move nothing.
        look.stage_on((1080.0, 2000.0), below);
        assert_eq!(look.moved(), None);
        look.stage_on((1080.0, 2000.0), Bands { left: 120.0, ..below });
        assert!(look.moved().is_some());
    }

    #[test]
    fn the_watcher_is_told_where_the_photo_lies_on_each_band_change() {
        let Some((root, core)) = crate::roll::tests::roll("bands", 1, None) else { return crate::skipped("SKIPPED the bands: no device") };
        struct Told(Arc<Mutex<Vec<Displayed>>>);
        impl Watcher for Told {
            fn landed(&self, _: u32) {}
            fn presented(&self, _: u32, _: u32) {}
            fn displayed(&self, at: Displayed) {
                self.0.lock().unwrap().push(at);
            }
            fn refused(&self, _: String) {}
        }
        let told: Arc<Mutex<Vec<Displayed>>> = Arc::default();
        core.watch(Box::new(Told(told.clone())));
        core.screens.view(|look| look.full = (640.0, 480.0));
        core.stage(1080, 2000);
        let below = Bands { bottom: 600.0, ..Bands::default() };
        core.inset(below, true);
        core.inset(below, true);
        core.inset(Bands { left: 100.0, ..below }, true);
        let told = told.lock().unwrap().clone();
        assert_eq!(told.len(), 3, "the stage, then each band that moved the photo: {told:?}");
        assert_eq!(told.last().copied(), core.displayed());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A photo of 6000 by 4000 on a surface 1080 across: Fit is 0.18.
    fn pinched() -> Look {
        looking((6000.0, 4000.0), (1080.0, 2000.0), Bands::default())
    }

    /// The hand's raw scale taken to `raw` about the stage's centre.
    fn pinch_to(look: &mut Look, raw: f64) -> Felt {
        let from = look.hand.map_or(0.18, |h| h.raw);
        look.gesture(raw / from, (540.0, 1000.0), (0.0, 0.0))
    }

    #[test]
    fn a_pinch_below_fit_gives_way_and_rests_fitted() {
        let mut look = pinched();
        let felt = pinch_to(&mut look, 0.09);
        let give = 0.18 * (1.0 - 0.15 * (1.0 - (-1.5f64).exp()));
        assert!(close(felt.scale, give) && felt.loose && !felt.fitted, "{felt:?}");
        assert_eq!(look.rest().scale, None, "it rests fitted");
        // Twin: a plain ratio would show half of Fit.
        assert!((felt.scale - 0.09).abs() > 0.01);
    }

    #[test]
    fn a_pinch_is_caught_by_100_percent_within_4_and_let_go_past_6() {
        let mut look = pinched();
        let felt = |f: Felt| (f.caught, (f.scale * 1e6).round() / 1e6);
        assert_eq!(felt(pinch_to(&mut look, 0.5)), (None, 0.5));
        assert_eq!(felt(pinch_to(&mut look, 0.95)), (None, 0.95), "5 % off catches nothing");
        assert_eq!(felt(pinch_to(&mut look, 0.97)), (Some(Detent::Hundred), 1.0));
        assert_eq!(felt(pinch_to(&mut look, 1.05)), (None, 1.0), "held, told once");
        assert_eq!(felt(pinch_to(&mut look, 1.07)), (None, 1.07), "let go past 6 %");
        assert_eq!(felt(pinch_to(&mut look, 1.05)), (None, 1.05), "not caught again outside 4 %");
        assert_eq!(felt(pinch_to(&mut look, 1.03)), (Some(Detent::Hundred), 1.0));
        // Twin: back to Fit, Fit catches and the view is fitted.
        let fit = pinch_to(&mut look, 0.185);
        assert_eq!((fit.caught, fit.fitted), (Some(Detent::Fit), true));
    }

    #[test]
    fn the_ceiling_is_told_once_as_it_is_met() {
        let mut look = pinched();
        let met = pinch_to(&mut look, 18.0);
        assert!(met.bound && met.scale == 4.0, "{met:?}");
        assert!(!pinch_to(&mut look, 20.0).bound, "told once");
        assert!(!pinch_to(&mut look, 2.0).bound);
        // Twin: left and met again, it is told again.
        assert!(pinch_to(&mut look, 18.0).bound);
    }

    #[test]
    fn a_pan_past_an_edge_follows_a_third_and_rests_on_the_edge() {
        let mut look = pinched();
        look.reach = 48.0;
        look.set(Some(1.0), (0.0, 0.5), false);
        let limit = look.framing().limit(1.0);
        let at = (540.0, 1000.0);
        let first = look.gesture(1.0, at, (30.0, 0.0));
        assert!(!first.bound && first.loose);
        assert!(close(look.viewport.offset.0, limit.0 + 10.0), "a third of 30 past the edge");
        let stop = look.gesture(1.0, at, (1000.0, 0.0));
        assert!(stop.bound && close(look.viewport.offset.0, limit.0 + 48.0));
        assert!(!look.gesture(1.0, at, (10.0, 0.0)).bound, "told once");
        // Its rest lays the edge on the stage's, the scale kept.
        let rest = look.rest();
        look.set(rest.scale, (rest.cx, rest.cy), false);
        assert_eq!(look.viewport.scale, Some(1.0));
        assert!(close(look.viewport.offset.0, limit.0));
        // Twin: a pan within the edges is lawful, its rest itself.
        look.gesture(1.0, at, (-500.0, 0.0));
        let (view, rest) = (look.view(), look.rest());
        assert!(close(view.cx, rest.cx) && close(view.cy, rest.cy) && view.scale == rest.scale);
    }

    #[test]
    fn a_view_held_by_an_animation_passes_where_a_hand_reaches_and_rests_lawful() {
        let mut look = pinched();
        look.reach = 48.0;
        look.set(Some(0.1), (0.5, 0.5), true);
        assert!(close(look.viewport.scale.unwrap(), hand::least(0.18)), "held at the least a pinch shows");
        assert_eq!(look.rest().scale, None);
        look.set(Some(9.0), (0.5, 0.5), true);
        assert_eq!(look.viewport.scale, Some(4.0), "no deeper than the stop");
        // Twin: unheld, a scale below Fit is fitted at once.
        look.set(Some(0.1), (0.5, 0.5), false);
        assert!(look.viewport.is_fitted());
    }

    #[test]
    fn another_photo_keeps_the_loupe_by_its_shape_and_its_scale_by_its_size() {
        let zoomed = || {
            let mut look = pinched();
            look.photo = Some(0);
            look.set(Some(1.0), (0.3, 0.6), false);
            look
        };
        let centred = |look: &Look| look.framing().centred(&look.viewport);
        let turn = Turn::default();
        let mut same = zoomed();
        same.opened(1, Some((6060.0, 4040.0)), turn, true);
        let c = centred(&same);
        assert_eq!(same.viewport.scale, Some(1.0), "a size within 2 % keeps the scale");
        assert!(close(c.0, 0.3) && close(c.1, 0.6), "{c:?}");
        let mut half = zoomed();
        half.opened(1, Some((3000.0, 2000.0)), turn, true);
        assert!(close(half.viewport.scale.unwrap(), 2.0), "the same scale against Fit");
        assert!(close(centred(&half).0, 0.3));
        // Twin: another shape, a fitted view, a base awaited or a size unread each open fitted.
        let mut other = zoomed();
        other.opened(1, Some((4000.0, 6000.0)), turn, true);
        assert!(other.viewport.is_fitted());
        let mut fitted = pinched();
        fitted.opened(1, Some((6000.0, 4000.0)), turn, true);
        assert!(fitted.viewport.is_fitted());
        let mut awaited = zoomed();
        awaited.opened(1, Some((6000.0, 4000.0)), turn, false);
        assert!(awaited.viewport.is_fitted());
        let mut unread = zoomed();
        unread.opened(1, None, turn, true);
        assert!(unread.viewport.is_fitted() && unread.displayed().is_none());
    }

    #[test]
    fn a_photo_opened_is_displayed_at_once_where_its_frame_lays_it() {
        let Some((root, core)) = crate::roll::tests::prepared("seeded") else { return crate::skipped("SKIPPED the seed: no device") };
        core.stage(1080, 2000);
        assert_eq!(core.displayed(), None, "no photo open");
        core.open_photo(1).expect("a prepared photo");
        let seeded = core.displayed().expect("laid from the header before any frame");
        let full = {
            let mut st = core.lock();
            let s = st.settings().clone();
            st.negative().expect("the negative").shown(&s)
        };
        let look = core.screens.look();
        assert_eq!(seeded, Displayed::of(&look.viewport, &Framing { full, ..look.framing() }, look.turn));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Compare's reference crossfades over the photo on the screen's codes: a quarter of white over black is code 64.
    #[test]
    fn the_reference_crossfades_over_the_photo_by_its_share() {
        let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the crossfade: no device") };
        let (device, queue) = (&gpu.device, &gpu.queue);
        // A picture of one grey, cleared as a pass's target: the encoded targets take no copy.
        let filled = |grey: f64| {
            let t = display::Gpu::target(device, 4, 4);
            let mut encoder = device.create_command_encoder(&Default::default());
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: grey, g: grey, b: grey, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }));
            queue.submit([encoder.finish()]);
            t
        };
        let (photo, reference) = (filled(0.0), filled(1.0));
        let mut blit = Blit::new(device, wgpu::TextureFormat::Rgba8Unorm);
        let mut laid = |over: Option<(&wgpu::Texture, f32)>| {
            let target = display::Gpu::target(device, 4, 4);
            let laying = Laying { corners: [-1.0, 1.0, 1.0, -1.0], srgb: false, pictures: Pictures { photo: &photo, over, split: None } };
            blit.draw(device, queue, &target.create_view(&Default::default()), laying);
            display::read_back(device, queue, &target, 4, 4).expect("the target read back")[0]
        };
        assert_eq!(laid(Some((&reference, 0.25))), 64);
        assert_eq!(laid(Some((&reference, 1.0))), 255);
        assert_eq!(laid(Some((&reference, 0.0))), 0);
        // Twin: the photo laid alone, its reference left out, stays black.
        assert_ne!(laid(None), 64);
        // Another picture laid on the same blit is bound anew, never the last one's kept bindings.
        let target = display::Gpu::target(device, 4, 4);
        let laying = Laying { corners: [-1.0, 1.0, 1.0, -1.0], srgb: false, pictures: Pictures { photo: &reference, over: None, split: None } };
        blit.draw(device, queue, &target.create_view(&Default::default()), laying);
        assert_eq!(display::read_back(device, queue, &target, 4, 4).expect("the target read back")[0], 255);
    }

    /// The split's seam and return ride in the uniform's last two floats; with no split, no pixel lies left of a seam.
    #[test]
    fn a_split_lays_its_seam_and_return_in_the_uniform() {
        let corners = [-1.0, 1.0, 1.0, -1.0];
        assert_eq!(uniform(corners, true, 0.7, Some((540.0, 0.25))), [-1.0, 1.0, 1.0, -1.0, 1.0, 0.7, 540.0, 0.25]);
        let off = uniform(corners, false, 0.7, None);
        assert_eq!(off[4..], [0.0, 0.7, NO_SEAM, 0.0]);
        // Twin: a seam of zero would put the whole photo right of it, fading it back by a stale return.
        assert_ne!(off[6], 0.0);
    }

    /// A job moving Compare's share or its split alone lays the pictures already encoded; any other change renders.
    #[test]
    fn a_seam_moved_asks_no_new_render() {
        let job = Job {
            photo: 0,
            path: "P.tif".into(),
            settings: Arc::default(),
            before: Some(Arc::default()),
            without: None,
            blend: 1.0,
            split: Some((300.0, 0.0)),
            viewport: Viewport::default(),
            stage: Stage::default(),
            canvas: (0.0, 0.0),
            mat: Mat::default(),
            coarse: false,
            edit: false,
            serial: 0,
        };
        let moved = Job { split: Some((420.0, 0.6)), blend: 0.8, ..job.clone() };
        assert!(job.renders_as(&moved));
        // Twin: an edit under the finger renders again.
        let mut edited = moved.clone();
        Arc::make_mut(&mut edited.settings).gains.stops[0] += 0.1;
        assert!(!job.renders_as(&edited));
        assert!(!job.renders_as(&Job { without: Some("lighting.exposure".into()), ..moved }));
    }

    /// A hand's frame lays the last pictures moved and scaled with the photo while they cover what it shows, at most
    /// `MAX_STRETCH` either way; past that, or leaving a bare edge, it renders.
    #[test]
    fn a_pinch_lays_the_last_pictures_until_they_no_longer_serve() {
        let (was, laid, shown) = ((0.0, 0.0, 2000.0, 1000.0), (400.0, 100.0, 1200.0, 900.0), (0.0, 0.0, 1000.0, 1000.0));
        // Zoomed in by a fifth about the screen's corner: the pictures grow with the photo and still cover the screen.
        assert_eq!(restretched(was, laid, (-600.0, -150.0, 2400.0, 1200.0), shown), Some((-120.0, -30.0, 1440.0, 1080.0)));
        // Twin: zoomed past MAX_STRETCH, a render is asked.
        assert_eq!(restretched(was, laid, (-1000.0, -200.0, 3200.0, 1600.0), shown), None);
        // Twin: panned so far the screen's left edge shows past the pictures, a render is asked.
        assert_eq!(restretched(was, laid, (100.0, 0.0, 2000.0, 1000.0), shown), None);
        // A photo smaller than the screen needs covering only where it lies.
        assert!(restretched((0.0, 0.0, 800.0, 600.0), (0.0, 0.0, 800.0, 600.0), (100.0, 100.0, 800.0, 600.0), shown).is_some());
    }

    /// Left of the seam the reference by Compare's share, right of it less the return, the seam white between dark edges.
    #[test]
    fn a_split_shows_the_reference_left_of_its_seam() {
        let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the split: no device") };
        let (device, queue) = (&gpu.device, &gpu.queue);
        let filled = |grey: f64| {
            let t = display::Gpu::target(device, 8, 1);
            let mut encoder = device.create_command_encoder(&Default::default());
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: grey, g: grey, b: grey, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }));
            queue.submit([encoder.finish()]);
            t
        };
        let (photo, reference) = (filled(0.0), filled(1.0));
        let mut blit = Blit::new(device, wgpu::TextureFormat::Rgba8Unorm);
        let mut laid = |split: Option<(f32, f32)>| {
            let target = display::Gpu::target(device, 8, 1);
            let pictures = Pictures { photo: &photo, over: Some((&reference, 1.0)), split };
            blit.draw(device, queue, &target.create_view(&Default::default()), Laying { corners: [-1.0, 1.0, 1.0, -1.0], srgb: false, pictures });
            let rgba = display::read_back(device, queue, &target, 8, 1).expect("the target read back");
            (0..8).map(|x| rgba[x * 4]).collect::<Vec<u8>>()
        };
        let split = laid(Some((4.5, 0.5)));
        assert_eq!(split[0], 255, "left: the reference whole");
        assert!(split[7].abs_diff(128) <= 1, "right: half come back, {split:?}");
        assert!(split[4].abs_diff(230) <= 1, "the seam: white at 80 % over the right, {split:?}");
        assert!(split[3].abs_diff(166) <= 1, "its edge: black at 35 % over the left, {split:?}");
        // Twin: no split lays the reference whole on every pixel.
        assert_eq!(laid(None), vec![255; 8]);
    }

    #[test]
    fn a_mirror_or_a_half_turn_of_a_square_photo_is_a_new_displayed() {
        let look = looking((4000.0, 4000.0), (1080.0, 2000.0), Bands { bottom: 0.0, ..Bands::default() });
        let plain = Displayed::of(&look.viewport, &look.framing(), Turn::default());
        let mut s = PipelineSettings::default();
        s.geometry.mirrored = true;
        s.geometry.quarter_turns = 6;
        let turned = Displayed::of(&look.viewport, &look.framing(), Turn::of(&s));
        assert_eq!((turned.quarters, turned.mirrored), (2, true));
        assert_ne!(plain, turned);
        // Twin: the bounds alone, which the change test read before, do not move.
        assert_eq!((plain.photo, plain.stage), (turned.photo, turned.stage));
    }

    /// A loupe's centre is the screen's render at that point; past the photo's edge it shows the ground.
    #[test]
    fn a_loupe_shows_the_render_at_its_point_and_the_ground_past_the_photo() {
        let Some((root, core)) = crate::roll::tests::roll("loupe", 1, None) else { return crate::skipped("SKIPPED the loupe: no device") };
        crate::roll::tests::opened(&core, &root);
        core.screens.view(|look| look.stage_on((640.0, 480.0), Bands { bottom: 0.0, ..Bands::default() }));
        let main = core.render(64, false).expect("a render");
        let pixel = |p: &Picture, x: usize, y: usize| p.rgba[(y * p.width as usize + x) * 4..][..3].to_vec();
        let (x, y) = (0.3, 0.6);
        let loupe = core.loupe(x, y, 2.0, 33).expect("a loupe");
        assert_eq!((loupe.width, loupe.height), (33, 33));
        let at = pixel(&main, (x * f64::from(main.width)) as usize, (y * f64::from(main.height)) as usize);
        let centre = pixel(&loupe, 16, 16);
        assert!(at.iter().zip(&centre).all(|(a, c)| a.abs_diff(*c) <= 6), "{at:?} {centre:?}");
        // Twin: centred on the photo's corner, the loupe's far corner lies off the photo, on the ground.
        let corner = core.loupe(0.0, 0.0, 2.0, 33).expect("a loupe");
        let ground = (GROUND * 255.0).round() as u8;
        assert_eq!(pixel(&corner, 0, 0), vec![ground; 3]);
        assert_ne!(pixel(&corner, 32, 32), vec![ground; 3]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_blit_is_valid_on_every_format_a_surface_offers() {
        let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the blit: no device") };
        use wgpu::TextureFormat as F;
        for f in [F::Rgba8Unorm, F::Bgra8Unorm, F::Rgba8UnormSrgb, F::Bgra8UnormSrgb] {
            assert_eq!(refused(&gpu.device, || drop(Blit::new(&gpu.device, f))), None, "{f:?}");
        }
        // Twin: WGSL reserves `smooth`, and a shader the device refuses leaves the frame cleared to black.
        let named = BLIT.replace("filtered", "smooth");
        let source = wgpu::ShaderSource::Wgsl(named.into());
        let seen = refused(&gpu.device, || drop(gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source })));
        assert!(seen.is_some_and(|e| e.contains("reserved")));
    }
}
