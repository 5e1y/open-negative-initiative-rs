//! Hyper-Tone's map: a photo's surroundings read once on its whole frame at a small size, then laid on a render at any
//! size and place, so the screen, a zoom and an export hold the same light.

use super::*;
use oni_render::Stage47;

/// The long side of the frame the map is drawn on.
const SIDE: f64 = 320.0;
/// The reduced frames and maps kept, 1 MB each: the canvas's, its original's and a few tiles'.
const KEPT: usize = 8;
/// The pixels drawn at a time off a full frame, so an export never holds it whole beside its own render.
const BAND: u64 = 20_000;

impl Pipeline {
    /// `framed` read by `k` and shown, Hyper-Tone laid on its shares where `s` holds one: its map drawn on `reduced`, the
    /// same frame at the scale it is handed, off the full one's.
    pub(super) fn shown(
        &mut self,
        graph: &mut Graph,
        framed: Image,
        s: &PipelineSettings,
        (scale, measuring): (f64, bool),
        reduced: impl FnOnce(&mut Self, &mut Graph, f64) -> Result<Image>,
    ) -> Result<Image> {
        let k = conversion::stage47(s);
        let Some(h) = conversion::hyper_tone(s, &k).filter(|_| !measuring) else { return Ok(stages::converted(framed, &k)) };
        let map = self.surrounded(graph, &k, SIDE * scale / f64::from(framed.extent().w.max(framed.extent().h).max(1)), reduced)?;
        Ok(stages::hyper_toned(framed, &k, &h, &map))
    }

    /// The map of `k`'s shares on the frame reduced to `at`: a slide of Lighting draws it again off the frame kept.
    fn surrounded(&mut self, graph: &mut Graph, k: &Stage47, at: f64, reduced: impl FnOnce(&mut Self, &mut Graph, f64) -> Result<Image>) -> Result<Image> {
        let small = reduced(self, graph, at)?;
        let small = self.surrounding(graph, small)?;
        self.surrounding(graph, stages::hyper_map(Image::new(&small), k))
            .map(|map| Image::new(&map))
    }

    /// `image` drawn, or as it was kept.
    fn surrounding(&mut self, graph: &mut Graph, image: Image) -> Result<Source> {
        let key = image.key();
        let made = match self.surroundings.iter().position(|(kept, _)| *kept == key) {
            Some(i) => self.surroundings.remove(i).1,
            None if image.reduces() => graph.materialise_banded(&image, BAND)?,
            None => graph.materialise(&image)?,
        };
        if self.surroundings.len() == KEPT {
            self.surroundings.remove(0);
        }
        self.surroundings.push((key, made.clone()));
        Ok(made)
    }
}
