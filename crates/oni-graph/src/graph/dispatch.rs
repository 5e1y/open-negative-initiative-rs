//! One stage on the GPU: its bind group layout and pipeline, cached by kind and arity, then the pass.

use super::*;

pub(super) fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

pub(super) fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// The buffer every dispatch's uniforms are staged in, in turn, and the tables a dispatch of many reads.
pub(super) fn ring(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: UNIFORM_RING,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Graph {
    /// One stage over `output_rect`; `input` and each of `aux` is (texture, rectangle it covers, extent).
    pub(super) fn dispatch(
        &mut self,
        pass: &mut wgpu::ComputePass<'_>,
        stage: &dyn Stage,
        input: (&FloatTexture, Rect, Rect),
        aux: &[(&FloatTexture, Rect, Rect)],
        output: (&FloatTexture, [i32; 2]),
        output_rect: Rect,
    ) {
        let (output, out_at) = output;
        let (texture, input_rect, input_extent) = input;
        let frame = Frame {
            out_origin: [output_rect.x, output_rect.y],
            in_origin: [input_rect.x, input_rect.y],
            in_min: [input_extent.x, input_extent.y],
            in_max: [input_extent.right(), input_extent.bottom()],
            out_size: [output_rect.w, output_rect.h],
            in_size: [input_rect.w, input_rect.h],
            out_at,
            pad: [0; 2],
        };
        let mut params = stage.params();
        // A uniform binding holds at least 16 bytes, in 16-byte steps.
        params.resize(params.len().div_ceil(16).max(1) * 16, 0);
        let mut frames = [AuxFrame::default(); MAX_AUX];
        for (f, (_, rect, extent)) in frames.iter_mut().zip(aux) {
            *f = AuxFrame { in_origin: [rect.x, rect.y], in_min: [extent.x, extent.y], in_max: [extent.right(), extent.bottom()], in_size: [rect.w as i32, rect.h as i32] };
        }
        let (frame, params, frames) = if aux.is_empty() {
            let [frame, params] = self.uniforms([bytemuck::bytes_of(&frame), &params]);
            (frame, params, None)
        } else {
            let [frame, params, frames] = self.uniforms([bytemuck::bytes_of(&frame), &params, bytemuck::bytes_of(&frames)]);
            (frame, params, Some(frames))
        };
        let buffer = &self.uniforms.buffer.clone();
        let bound = |(offset, size): (u64, u64)| wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset, size: wgpu::BufferSize::new(size) });
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: bound(frame) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(texture.view()) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(output.view()) },
            wgpu::BindGroupEntry { binding: 3, resource: bound(params) },
        ];
        if let Some(frames) = frames {
            entries.push(wgpu::BindGroupEntry { binding: 4, resource: bound(frames) });
            for (k, (t, _, _)) in aux.iter().enumerate() {
                entries.push(wgpu::BindGroupEntry { binding: 5 + k as u32, resource: wgpu::BindingResource::TextureView(t.view()) });
            }
        }
        let pipeline = self.pipeline(stage, aux.len());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(stage.name()),
            layout: &self.layouts[&aux.len()].group,
            entries: &entries,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(output_rect.w.div_ceil(8), output_rect.h.div_ceil(8), 1);
        self.dispatches += 1;
        self.pixels += output_rect.area();
    }

    /// One dispatch's blocks staged as one, each at an aligned place: a ring renewed between two of
    /// them would leave the first in the buffer the dispatch no longer binds.
    pub(super) fn uniforms<const N: usize>(&mut self, blocks: [&[u8]; N]) -> [(u64, u64); N] {
        let align = self.uniforms.align;
        let mut places = [(0u64, 0u64); N];
        let mut end = 0u64;
        for (place, block) in places.iter_mut().zip(blocks) {
            *place = (end.div_ceil(align) * align, (block.len() as u64).div_ceil(16).max(1) * 16);
            end = place.0 + place.1;
        }
        let at = self.reserved(end);
        let from = (at - self.uniforms.staged_from) as usize;
        for (place, block) in places.iter().zip(blocks) {
            self.uniforms.staged[from + place.0 as usize..][..block.len()].copy_from_slice(block);
        }
        places.map(|(offset, size)| (at + offset, size))
    }

    /// `bytes` staged at the ring's next aligned place; its offset and size there.
    pub(super) fn uniform(&mut self, bytes: &[u8]) -> (u64, u64) {
        self.uniforms([bytes])[0]
    }

    /// `size` zeroed bytes at the ring's next aligned place, in the buffer the next dispatch binds.
    fn reserved(&mut self, size: u64) -> u64 {
        if self.uniforms.at + size > UNIFORM_RING {
            self.flush_uniforms();
            self.uniforms.at = 0;
            self.uniforms.staged_from = 0;
            self.uniforms.wrapped = true;
        }
        // One submission staging past the whole ring goes on in a fresh one: its first dispatches still read the old.
        if self.uniforms.wrapped && self.uniforms.at + size > self.uniforms.first {
            self.flush_uniforms();
            let u = &mut self.uniforms;
            u.buffer = ring(&self.device);
            (u.at, u.staged_from, u.first, u.wrapped) = (0, 0, 0, false);
        }
        let u = &mut self.uniforms;
        let at = u.at;
        u.staged.resize((at - u.staged_from + size) as usize, 0);
        u.at = (at + size).div_ceil(u.align) * u.align;
        at
    }

    /// Hands `encoder` to the queue, the uniforms it reads first, through the graph's door when it has one;
    /// the submission's index, which a readback waits on.
    pub(super) fn submit(&mut self, encoder: wgpu::CommandEncoder) -> wgpu::SubmissionIndex {
        let door = self.door.clone().filter(|d| d.enter());
        self.flush_uniforms();
        (self.uniforms.first, self.uniforms.wrapped) = (self.uniforms.at, false);
        let index = self.queue.submit([encoder.finish()]);
        self.last = Some(index.clone());
        if let Some(d) = door {
            d.leave();
        }
        index
    }

    /// The uniforms staged since the last submission copied into the ring, before the next one reads them.
    pub(super) fn flush_uniforms(&mut self) {
        let u = &mut self.uniforms;
        if !u.staged.is_empty() {
            self.queue.write_buffer(&u.buffer, u.staged_from, &u.staged);
            u.staged.clear();
        }
        u.staged_from = u.at;
    }

    pub(super) fn layout(&mut self, arity: usize) -> &Layout {
        let device = &self.device;
        self.layouts.entry(arity).or_insert_with(|| {
            let mut entries = vec![
                uniform_entry(0),
                texture_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: crate::texture::FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                uniform_entry(3),
            ];
            if arity > 0 {
                entries.push(uniform_entry(4));
                entries.extend((0..arity).map(|k| texture_entry(5 + k as u32)));
            }
            let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("stage"), entries: &entries });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("stage"),
                bind_group_layouts: &[Some(&group)],
                immediate_size: 0,
            });
            Layout { group, pipeline }
        })
    }

    pub(super) fn pipeline(&mut self, stage: &dyn Stage, arity: usize) -> wgpu::ComputePipeline {
        // A shader is a static text: its address and length name it without reading it each dispatch.
        let key = (stage.shader().as_ptr() as usize, stage.shader().len(), arity);
        if let Some(p) = self.pipelines.get(&key) {
            return p.clone();
        }
        let source = format!("{PRELUDE}\n{}\n{}", aux_prelude(arity), stage.shader());
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(stage.name()),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layout = self.layout(arity).pipeline.clone();
        let layout = &layout;
        let pipeline = self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(stage.name()),
            layout: Some(layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        self.pipelines.insert(key, pipeline.clone());
        pipeline
    }
}
