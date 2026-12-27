//! Sources: pixels uploaded once in tiles of at most `TEXTURE_SIDE`, then read by every chain.

use ::half::slice::HalfFloatSliceExt;
use super::*;

impl Source {
    pub fn extent(&self) -> Rect {
        self.0.extent
    }

    pub fn tiles(&self) -> usize {
        self.0.tiles.len()
    }

    /// Unique for the run: two sources with one id hold the same pixels.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// What a recipe reading it keys on: the recipe it was evaluated from, so the same recipe evaluated again keys
    /// alike and what was made of the first is found again; its id for pixels uploaded.
    pub(super) fn identity(&self, hasher: &mut impl Hasher) {
        match self.0.recipe {
            Some(recipe) => ("recipe", recipe).hash(hasher),
            None => ("source", self.0.id).hash(hasher),
        }
    }

    /// The one texture covering the whole extent, its texel (0, 0) at the extent's corner; none when tiled.
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        match self.0.tiles.as_slice() {
            [(_, texture)] => Some(texture.view()),
            _ => None,
        }
    }

    pub fn precision(&self) -> Precision {
        self.0.tiles.first().map_or(Precision::Full, |(_, t)| t.precision())
    }
}

impl Graph {
    /// Lays `pixels` (row-major, `width` per row) on the GPU, in tiles past the texture side.
    pub fn upload(&mut self, width: u32, height: u32, pixels: &[[f32; 4]]) -> Result<Source, Error> {
        self.upload_at(Rect::new(0, 0, width, height), pixels)
    }

    /// As `upload`, the pixels covering `extent` wherever it lies.
    pub fn upload_at(&mut self, extent: Rect, pixels: &[[f32; 4]]) -> Result<Source, Error> {
        self.laid_through(extent, pixels, Precision::Full)
    }

    /// As `upload`, held in half floats when one texture takes it whole.
    pub fn upload_half(&mut self, width: u32, height: u32, pixels: &[[f32; 4]]) -> Result<Source, Error> {
        self.laid_through(Rect::new(0, 0, width, height), pixels, Precision::Half)
    }

    fn laid_through(&mut self, extent: Rect, pixels: &[[f32; 4]], precision: Precision) -> Result<Source, Error> {
        let (gpu, pool) = ((&self.device, &self.queue), &mut self.pool);
        laid(gpu, self.max_side, extent, &Pixels::Held(pixels), precision, |w, h, p| pool.create_owned(w, h, p))
    }

    /// What lays pixels beside the graph, from any thread.
    pub fn uploader(&self) -> Uploader {
        Uploader { device: self.device.clone(), queue: self.queue.clone(), max_side: self.max_side, meter: self.pool.meter.clone() }
    }
}

/// Lays pixels on the GPU without the graph, so a decode's upload of a few hundred MB holds no lock
/// a render waits on; its textures are a source's own, never pooled.
#[derive(Clone)]
pub struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    max_side: u32,
    meter: Arc<Meter>,
}

impl Uploader {
    /// As `Graph::upload_half`: a decode is held in half floats.
    pub fn upload(&self, width: u32, height: u32, pixels: &[[f32; 4]]) -> Result<Source, Error> {
        self.uploaded(width, height, &Pixels::Held(pixels))
    }

    /// `upload` of a picture never held whole: `rows` writes those from one on into the run it is given.
    pub fn upload_rows(&self, width: u32, height: u32, rows: &dyn Fn(usize, &mut [[f32; 4]])) -> Result<Source, Error> {
        self.uploaded(width, height, &Pixels::Made(rows))
    }

    fn uploaded(&self, width: u32, height: u32, pixels: &Pixels) -> Result<Source, Error> {
        let make = |w, h, p| crate::texture::made(&self.device, &self.meter, w, h, false, p);
        laid((&self.device, &self.queue), self.max_side, Rect::new(0, 0, width, height), pixels, Precision::Half, make)
    }
}

/// The pixels of an upload, row-major: held whole, or made a band at a time.
enum Pixels<'a> {
    Held(&'a [[f32; 4]]),
    Made(&'a dyn Fn(usize, &mut [[f32; 4]])),
}

impl Pixels<'_> {
    /// `rows` rows `width` long from `from` on, made into `room`.
    fn band<'b>(&'b self, width: usize, from: usize, rows: usize, room: &'b mut Vec<[f32; 4]>) -> &'b [[f32; 4]] {
        match self {
            Pixels::Held(all) => &all[from * width..(from + rows) * width],
            Pixels::Made(make) => {
                room.resize(rows * width, [0.0; 4]);
                make(from, room);
                room
            }
        }
    }
}

/// The values a thread is worth starting for: under them one turns them all in a millisecond.
const HALVED_ALONE: usize = 1 << 20;

/// `floats` in half floats, `into` their room kept from one band to the next: a photo's 24 million, on every core.
fn halved(floats: &[f32], into: &mut Vec<::half::f16>) {
    into.resize(floats.len(), ::half::f16::ZERO);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(floats.len().div_ceil(HALVED_ALONE)).max(1);
    let share = floats.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (from, to) in floats.chunks(share).zip(into.chunks_mut(share)) {
            scope.spawn(move || to.convert_from_f32_slice(from));
        }
    });
}

/// `pixels` written over `extent` in tiles of at most `max_side`, each a texture `make` gives; in half
/// floats when asked and one tile holds them, as only like formats copy across tiles.
fn laid(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    max_side: u32,
    extent: Rect,
    pixels: &Pixels,
    asked: Precision,
    mut make: impl FnMut(u32, u32, Precision) -> FloatTexture,
) -> Result<Source, Error> {
    if let Pixels::Held(all) = pixels
        && all.len() as u64 != extent.area()
    {
        return Err(Error::Size { expected: extent.area(), got: all.len() });
    }
    if extent.is_empty() {
        return Err(Error::RegionOutside { region: extent, extent });
    }
    let precision = if extent.w <= max_side && extent.h <= max_side { asked } else { Precision::Full };
    let row = extent.w as u64 * BYTES_PER_PIXEL;
    let (mut halves, mut room): (Vec<::half::f16>, Vec<[f32; 4]>) = Default::default();
    let mut under_way = std::collections::VecDeque::new();
    let mut tiles = Vec::new();
    for ty in (0..extent.h).step_by(max_side as usize) {
        for tx in (0..extent.w).step_by(max_side as usize) {
            let (w, h) = (max_side.min(extent.w - tx), max_side.min(extent.h - ty));
            let texture = make(w, h, precision);
            let band = (UPLOAD_BAND_BYTES / row).max(1) as u32;
            for by in (0..h).step_by(band as usize) {
                let rows = band.min(h - by);
                // Written ahead of the GPU, a photo's bands all stand in staging memory, its own weight again: two may.
                if by > 0 || !tiles.is_empty() {
                    under_way.push_back(queue.submit([]));
                }
                if under_way.len() > 1 && let Some(taken) = under_way.pop_front() {
                    ran(device, &taken)?;
                }
                let bytes: &[u8] = bytemuck::cast_slice(pixels.band(extent.w as usize, (ty + by) as usize, rows as usize, &mut room));
                let at = wgpu::TexelCopyTextureInfo { texture: texture.texture(), mip_level: 0, origin: wgpu::Origin3d { x: 0, y: by, z: 0 }, aspect: wgpu::TextureAspect::All };
                let size = wgpu::Extent3d { width: w, height: rows, depth_or_array_layers: 1 };
                if precision == Precision::Half {
                    // One tile: the band's rows are whole and contiguous.
                    halved(bytemuck::cast_slice(bytes), &mut halves);
                    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 8), rows_per_image: None };
                    queue.write_texture(at, bytemuck::cast_slice(halves.reinterpret_cast()), layout, size);
                    continue;
                }
                let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32), rows_per_image: None };
                queue.write_texture(at, &bytes[(tx as u64 * BYTES_PER_PIXEL) as usize..], layout, size);
            }
            tiles.push((Rect::new(extent.x + tx as i32, extent.y + ty as i32, w, h), texture));
        }
    }
    // The last bands leave the staging memory now, not with the next render.
    if !under_way.is_empty() {
        queue.submit([]);
    }
    let id = SOURCE_IDS.fetch_add(1, Ordering::Relaxed);
    Ok(Source(Arc::new(SourceInner { id, recipe: None, extent, tiles })))
}

impl Graph {
    /// Each source read back whole, row-major, every copy in one submission and one wait: many small
    /// pictures pay one round trip to the GPU, not one each.
    pub fn read_back(&mut self, sources: &[&Source]) -> Result<Vec<Vec<[f32; 4]>>, Error> {
        let mut parts = Vec::new();
        let mut size = 0u64;
        for (i, s) in sources.iter().enumerate() {
            for (rect, texture) in &s.0.tiles {
                parts.push((i, *rect, texture, size));
                size += readback::padded_row(rect.w) * rect.h as u64;
            }
        }
        let mut out: Vec<Vec<[f32; 4]>> = sources.iter().map(|s| vec![[0.0; 4]; s.extent().area() as usize]).collect();
        if size == 0 {
            return Ok(out);
        }
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (_, rect, texture, offset) in &parts {
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: texture.texture(), mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout { offset: *offset, bytes_per_row: Some(readback::padded_row(rect.w) as u32), rows_per_image: None },
                },
                wgpu::Extent3d { width: rect.w, height: rect.h, depth_or_array_layers: 1 },
            );
        }
        let index = self.submit(encoder);
        let slice = readback.slice(..);
        readback::mapped(&self.device, &index, &slice)?;
        {
            let mapped = slice.get_mapped_range().map_err(|e| Error::Lost(e.to_string()))?;
            for (i, rect, _, offset) in &parts {
                let (extent, row) = (sources[*i].extent(), readback::padded_row(rect.w) as usize);
                let width = rect.w as usize * BYTES_PER_PIXEL as usize;
                for y in 0..rect.h as usize {
                    let first = ((rect.y - extent.y) as usize + y) * extent.w as usize + (rect.x - extent.x) as usize;
                    let target: &mut [u8] = bytemuck::cast_slice_mut(&mut out[*i][first..first + rect.w as usize]);
                    let at = *offset as usize + y * row;
                    target.copy_from_slice(&mapped[at..at + width]);
                }
            }
        }
        readback.unmap();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A band turned on every core is each value rounded alone, past a thread's own share and at its edges.
    #[test]
    fn a_band_in_half_floats_is_each_value_rounded_alone() {
        let floats: Vec<f32> = (0..HALVED_ALONE * 2 + 13).map(|i| (i as f32 * 0.618).sin() * 1.7 + 1e-6 * i as f32).collect();
        let mut band = vec![::half::f16::ONE; 5];
        halved(&floats, &mut band);
        assert_eq!(band.len(), floats.len());
        assert!(band.iter().zip(&floats).all(|(h, &v)| h.to_bits() == ::half::f16::from_f32(v).to_bits()));
        // Twin: a value read one place over is another.
        assert!(band.iter().zip(&floats[1..]).any(|(h, &v)| h.to_bits() != ::half::f16::from_f32(v).to_bits()));
    }
}
