//! A render made a band at a time, kept on the GPU or read back: its stages hold a band's pixels, never the frame's.

use super::readback::Submitted;
use super::*;

impl Graph {
    /// `materialise` in bands of at most `most` pixels, the same pixels to the bit: only what one band reads of its
    /// inputs stands on the GPU beside the result. Past one texture it is made as `materialise` makes it.
    pub fn materialise_banded(&mut self, image: &Image, most: u64) -> Result<Source, Error> {
        let image = &image.readable();
        let region = image.extent();
        let bands = bands(region, most);
        let mut made: Option<FloatTexture> = None;
        for &band in &bands {
            let plan = Plan::new(image, band, None)?;
            if bands.len() == 1 || !self.fits(&plan) {
                drop(plan);
                return self.materialise(image);
            }
            let whole = made.get_or_insert_with(|| self.pool.create_owned(region.w, region.h, Precision::Full)).clone();
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let (texture, rect) = self.evaluate(&mut encoder, plan, None, false);
            self.copy(&mut encoder, &texture, rect, &whole, region, band);
            self.submit(encoder);
            self.pool.release(texture);
            // A band takes the textures of the one before, which the render's end alone lets go.
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        self.ended();
        let whole = made.ok_or(Error::RegionOutside { region, extent: region })?;
        let id = SOURCE_IDS.fetch_add(1, Ordering::Relaxed);
        let recipe = Some(super::rendering::recipe_key(image, region, Precision::Full));
        Ok(Source(Arc::new(SourceInner { id, recipe, extent: region, tiles: vec![(region, whole)] })))
    }

    /// Each of `bands` of `image`, evaluated in pieces of at most `most` pixels, handed as flat RGBA rows to `each` with its
    /// index while the GPU evaluates the next, so a copy out never leaves it idle; `each` returning false stops it.
    pub fn render_bands(&mut self, image: &Image, bands: &[Rect], most: u64, mut each: impl FnMut(usize, Vec<f32>) -> bool) -> Result<(), Error> {
        let image = &image.readable();
        let extent = image.extent();
        let mut previous: Option<(usize, Rect, Vec<Submitted>)> = None;
        for (k, band) in bands.iter().enumerate() {
            if band.is_empty() || !extent.contains(band) {
                return Err(Error::RegionOutside { region: *band, extent });
            }
            let mut pieces = Vec::new();
            self.submit_piece(image, *band, most, &mut pieces)?;
            if let Some((j, whole, pieces)) = previous.replace((k, *band, pieces)) {
                let pixels = self.landed(whole, pieces)?;
                // One render however many bands: each takes the textures of the one before, which only its end lets go.
                let _ = self.device.poll(wgpu::PollType::Poll);
                if !each(j, pixels) {
                    self.ended();
                    return Ok(());
                }
            }
        }
        if let Some((j, whole, pieces)) = previous {
            let pixels = self.collected(whole, pieces)?;
            each(j, pixels);
        }
        Ok(())
    }

    /// `piece` evaluated and its copy out submitted, halved until it holds `most` pixels and every node fits one texture.
    fn submit_piece(&mut self, image: &Image, piece: Rect, most: u64, into: &mut Vec<Submitted>) -> Result<(), Error> {
        let plan = Plan::new(image, piece, None)?;
        if !self.fits(&plan) || piece.area() > most.max(1) {
            drop(plan);
            let (a, b) = if piece.w >= piece.h && piece.w > 1 {
                let half = piece.w / 2;
                (Rect::new(piece.x, piece.y, half, piece.h), Rect::new(piece.x + half as i32, piece.y, piece.w - half, piece.h))
            } else if piece.h > 1 {
                let half = piece.h / 2;
                (Rect::new(piece.x, piece.y, piece.w, half), Rect::new(piece.x, piece.y + half as i32, piece.w, piece.h - half))
            } else {
                return Err(Error::TooLarge);
            };
            self.submit_piece(image, a, most, into)?;
            return self.submit_piece(image, b, most, into);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let (texture, rect) = self.evaluate(&mut encoder, plan, None, false);
        let readback = self.read_into(&mut encoder, &texture, rect, piece);
        let index = self.submit(encoder);
        self.pool.release(texture);
        into.push((piece, readback, index));
        Ok(())
    }
}

/// `region` cut in bands of whole rows, at most `most` pixels each and never under one row.
pub(super) fn bands(region: Rect, most: u64) -> Vec<Rect> {
    let rows = ((most / u64::from(region.w.max(1))) as u32).clamp(1, region.h.max(1));
    (0..region.h.div_ceil(rows)).map(|i| Rect::new(region.x, region.y + (i * rows) as i32, region.w, rows.min(region.h - i * rows))).collect()
}
