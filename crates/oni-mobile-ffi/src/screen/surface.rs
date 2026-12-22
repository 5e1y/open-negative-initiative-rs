//! The window's surface and the kernel that lays an encoded picture on it.

use super::*;

/// The window's surface and the reference to the window it holds, dropped after the surface.
pub(super) struct Canvas {
    pub(super) surface: wgpu::Surface<'static>,
    pub(super) config: wgpu::SurfaceConfiguration,
    /// The surface encodes sRGB itself, so the blit hands it linear light.
    pub(super) srgb: bool,
    /// Configured by the render thread alone, the only one drawing on it, so the interface never waits on the GPU.
    pub(super) configured: bool,
    /// No frame has been laid on it yet.
    pub(super) fresh: bool,
    pub(super) _window: Window,
}

impl Canvas {
    /// The surface configured as `config` says, or why wgpu refused it.
    pub(super) fn configure(&mut self, device: &wgpu::Device) -> Result<(), String> {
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
pub(super) struct Window(pub(super) NonNull<c_void>);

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

// Named here: no crate the engine depends on links the library that holds them.
#[cfg(target_os = "android")]
#[link(name = "android")]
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

/// Lays an encoded picture on the surface at its place, filtered, the rest on the ground.
pub(super) struct Blit {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub(super) format: wgpu::TextureFormat,
    /// The uniform, written each frame, and the bindings of the last two pictures laid: a pan lays the same ones again.
    block: wgpu::Buffer,
    pub(super) bound: Option<(wgpu::Texture, wgpu::Texture, wgpu::BindGroup)>,
}

pub(super) const BLIT: &str = r#"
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
pub(super) struct Laying<'a> {
    pub(super) corners: [f32; 4],
    pub(super) srgb: bool,
    pub(super) pictures: Pictures<'a>,
}

/// No seam: every pixel lies right of one this far left, and the photo there is never brought back.
pub(super) const NO_SEAM: f32 = -1.0e9;

/// The blit's uniform: the corners, the sRGB flag, the reference's share, the split's seam and how far right of it the
/// photo has come back.
pub(super) fn uniform(corners: [f32; 4], srgb: bool, blend: f32, split: Option<(f32, f32)>) -> [f32; 8] {
    let [x0, y0, x1, y1] = corners;
    let (seam, after) = split.unwrap_or((NO_SEAM, 0.0));
    [x0, y0, x1, y1, if srgb { 1.0 } else { 0.0 }, blend.clamp(0.0, 1.0), seam, after.clamp(0.0, 1.0)]
}

impl Blit {
    /// `laying` drawn on `target`, the rest of it on the ground.
    pub(super) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, target: &wgpu::TextureView, laying: Laying) -> wgpu::SubmissionIndex {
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

    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blit {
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
            cache: oni_graph::kernels_of(device),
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
