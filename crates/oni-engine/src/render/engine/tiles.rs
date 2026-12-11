//! Many small renders laid on one sheet, as Edit Together's grid asks, kept on the GPU for the canvas.

use super::*;

/// A tile of a laid sheet: a frame rendered on its settings, or a picture already shown (a thumbnail
/// standing in while its frame decodes), only scaled.
pub enum Laid<'a> {
    Frame(&'a Negative, &'a PipelineSettings),
    Shown(&'a Source),
}

impl Engine {
    /// Each tile at `side` on its longest side, laid at the place `place` gives its size on one clear
    /// sheet of `size`, which stays on the GPU.
    pub(crate) fn render_laid(&mut self, tiles: &[Laid], side: usize, place: &dyn Fn(usize, (u32, u32)) -> (i32, i32), size: (u32, u32)) -> Result<Source, String> {
        let mut images = Vec::with_capacity(tiles.len());
        for tile in tiles {
            let (negative, settings) = match tile {
                Laid::Frame(negative, settings) => (*negative, *settings),
                Laid::Shown(picture) => {
                    let e = picture.extent();
                    images.push(Image::new(picture).lanczos(side as f64 / f64::from(e.w.max(e.h))));
                    continue;
                }
            };
            // Its crop spans `side` on its longest side however tight it is: a tile is the frame as framed.
            let (w, h) = negative.size();
            let (cw, ch) = crate::export::cropped_size((w as f64, h as f64), settings);
            let request = Request { scale: side as f64 / cw.max(ch).max(1.0), full_width: Some(negative.full_width), ..Request::default() };
            self.read_custom(settings);
            let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
            let image = self.pipeline.image(&mut self.graph, &negative.preview, settings, &request, &inputs).map_err(|e| e.to_string())?;
            images.push(self.proof.laid(&mut self.graph, image, settings)?);
        }
        let placed: Vec<(&Image, (i32, i32))> = images.iter().enumerate().map(|(i, image)| (image, place(i, (image.extent().w, image.extent().h)))).collect();
        self.graph.laid_out(&placed, size).map_err(|e| e.to_string())
    }

}

