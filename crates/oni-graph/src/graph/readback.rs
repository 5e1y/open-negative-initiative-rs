//! Pixels copied out of the GPU: a render's pieces read back, each once its own submission has run.

use super::*;

/// Waits for `slice`, copied by submission `index`, to map for reading: on that submission alone, in `ran`'s slices, so a
/// window presents meanwhile, then on the mapping itself, which another thread's poll may be the one to deliver.
pub fn mapped(device: &wgpu::Device, index: &wgpu::SubmissionIndex, slice: &wgpu::BufferSlice<'_>) -> Result<(), Error> {
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    ran(device, index)?;
    rx.recv().map_err(|e| Error::Lost(e.to_string()))?.map_err(|e| Error::Lost(e.to_string()))
}

/// A piece whose copy out is submitted: its rectangle, the buffer it lands in and its submission.
pub(super) type Submitted = (Rect, wgpu::Buffer, wgpu::SubmissionIndex);

/// A readback row, padded to the 256 bytes a texture-to-buffer copy requires.
pub(super) fn padded_row(width: u32) -> u64 {
    (width as u64 * BYTES_PER_PIXEL).div_ceil(256) * 256
}

impl Graph {
    /// The pixels of `whole` from its pieces once each has landed, then the pool's end of a render.
    pub(super) fn collected(&mut self, whole: Rect, pieces: Vec<Submitted>) -> Result<Vec<f32>, Error> {
        let out = self.landed(whole, pieces)?;
        self.ended();
        Ok(out)
    }

    /// The pixels of `whole` from its pieces once each has landed, the render they belong to still under way.
    pub(super) fn landed(&mut self, whole: Rect, pieces: Vec<Submitted>) -> Result<Vec<f32>, Error> {
        let mut out = vec![0.0f32; whole.area() as usize * 4];
        for piece in pieces {
            self.copied(piece, whole, bytemuck::cast_slice_mut(&mut out))?;
        }
        Ok(out)
    }

    /// A buffer `texture`'s `piece` is copied into by `encoder`, its rows padded as a copy requires.
    pub(super) fn read_into(&self, encoder: &mut wgpu::CommandEncoder, texture: &FloatTexture, rect: Rect, piece: Rect) -> wgpu::Buffer {
        let row = padded_row(piece.w);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: row * piece.h as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: texture.texture(),
                mip_level: 0,
                origin: wgpu::Origin3d { x: (piece.x - rect.x) as u32, y: (piece.y - rect.y) as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32), rows_per_image: None },
            },
            wgpu::Extent3d { width: piece.w, height: piece.h, depth_or_array_layers: 1 },
        );
        readback
    }

    /// A submitted piece's rows, once mapped, at their place in `out`, the bytes of `whole` row-major.
    pub(super) fn copied(&self, (piece, readback, index): Submitted, whole: Rect, out: &mut [u8]) -> Result<(), Error> {
        let row = padded_row(piece.w) as usize;
        let slice = readback.slice(..);
        mapped(&self.device, &index, &slice)?;
        {
            let mapped = slice.get_mapped_range().map_err(|e| Error::Lost(e.to_string()))?;
            let width = piece.w as usize * BYTES_PER_PIXEL as usize;
            for y in 0..piece.h as usize {
                let at = (piece.y - whole.y) as usize + y;
                let first = (at * whole.w as usize + (piece.x - whole.x) as usize) * BYTES_PER_PIXEL as usize;
                out[first..first + width].copy_from_slice(&mapped[y * row..y * row + width]);
            }
        }
        readback.unmap();
        Ok(())
    }
}
