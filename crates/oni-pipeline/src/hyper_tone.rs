//! The map Hyper-Tone, Shadows and Highlights read: a photo's surroundings read once on its whole frame at a small size, then laid on a render at any
//! size and place, so the screen, a zoom and an export hold the same light.

use super::*;
use oni_render::Stage47;
use oni_settings::cg;
use oni_settings::frame::Geometry;
use oni_settings::geometry::clear_of_margin;

/// The long side of the frame the map is drawn on.
const SIDE: f64 = 320.0;
/// The reduced frames and what their maps are made of kept, four a photo at 1 MB each at most: the canvas's, its
/// original's and a few tiles'.
const KEPT: usize = 16;
/// The pixels drawn at a time off a full frame, so an export never holds it whole beside its own render.
const BAND: u64 = 20_000;

/// Where the film's picture lies on `frame`, what `g` shows of its scan; the whole frame where no window says.
fn picture(g: &Geometry, frame: Rect) -> stages::Picture {
    let Some(window) = g.measure_window else { return stages::Picture::whole(frame) };
    // A window counts its rows from the bottom, a frame from the top.
    let on = |area: cg::Rect| {
        let a = g.seen_in_crop(area);
        let (x, y) = (|v: f64| f64::from(frame.x) + v * f64::from(frame.w), |v: f64| f64::from(frame.y) + (1.0 - v) * f64::from(frame.h));
        [x(a.x), y(a.y + a.height), x(a.x + a.width), y(a.y)]
    };
    let [x0, y0, x1, y1] = on(clear_of_margin(window)).map(|v| v.round() as i32);
    stages::Picture { read: Rect::from_corners(x0, y0, x1.max(x0 + 1), y1.max(y0 + 1)).nearest_in(&frame), edges: on(window).map(|v| v as f32) }
}

impl Pipeline {
    /// `framed` read by `k` and shown, Shadows, Highlights and Hyper-Tone laid on its shares where `s` holds one: its map drawn on `reduced`, the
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
        let (map, frame, picture) = self.surrounded(graph, &k, &s.geometry, SIDE * scale / f64::from(framed.extent().w.max(framed.extent().h).max(1)), reduced)?;
        Ok(stages::hyper_toned(framed, &k, &h, (&map, frame, &picture)))
    }

    /// The map of `k`'s shares on the picture `g` shows of its frame, reduced to `at`, and their mean, that frame's extent and
    /// its picture: a slide of Lighting draws them again off the frame kept.
    fn surrounded(
        &mut self,
        graph: &mut Graph,
        k: &Stage47,
        g: &Geometry,
        at: f64,
        reduced: impl FnOnce(&mut Self, &mut Graph, f64) -> Result<Image>,
    ) -> Result<([Image; 2], Rect, stages::Picture)> {
        let small = reduced(self, graph, at)?;
        let small = self.surrounding(graph, small)?;
        let (frame, picture) = (small.extent(), picture(g, small.extent()));
        let moments = self.surrounding(graph, stages::hyper_moments(Image::new(&small), &picture, k))?;
        let [map, mean] = stages::hyper_map(Image::new(&moments), &picture);
        let drawn = [Image::new(&self.surrounding(graph, map)?), Image::new(&self.surrounding(graph, mean)?)];
        Ok((drawn, frame, picture))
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
