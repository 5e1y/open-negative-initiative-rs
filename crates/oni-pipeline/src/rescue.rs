//! The laboratory's recipe on a ruined negative (`oni_rescue`): its map drawn once on the whole scan at a small size, then
//! laid on the scan at any size, before any crop or turn, so neither moves it.

use super::*;
use crate::stages::Rescued;
use oni_rescue::{Densities, LIGHT, Recipe, SIDE};
use oni_settings::axis::{density_axis, graduation};
use oni_settings::cg::Point;
use oni_settings::frame::{Geometry, RollReference};
use oni_settings::geometry::proposal;

/// What a map was drawn from: the scan at its size, the recipe, the window's gains and black, and where the picture lies.
pub(crate) type Key = (u64, Recipe, [[u32; 3]; 2], [usize; 4]);

/// The maps kept, 9 MB each: each recipe's, as their pictures are drawn side by side, and none.
const KEPT: usize = Recipe::ALL.len();

/// The recipe's kernel on the window of `r`, `amount` of it laid.
fn kernel(s: &PipelineSettings, r: &RollReference, amount: f32) -> oni_render::Rescue {
    let ceiling = s.density_ceiling;
    let black = r.black.map(|b| graduation::value(b, s.mode));
    oni_render::Rescue {
        gain: r.stops.map(f32::exp2),
        pedestal: density_axis::pedestal(ceiling),
        log_guard: density_axis::log_guard(ceiling),
        black,
        span: [0, 1, 2].map(|c| graduation::value(r.white[c], s.mode) - black[c]),
        light: LIGHT,
        amount,
    }
}

/// Where the picture lies on its scan of `w` by `h`: the measuring window, whatever the turn, else clear of the edges.
fn seen(g: &Geometry, (w, h): (usize, usize)) -> [usize; 4] {
    let size = (w as f64, h as f64);
    let window = g.measure_window.unwrap_or_else(|| proposal(oni_settings::cg::Rect::UNIT, false));
    let upright = Geometry { quarter_turns: g.quarter_turns, mirrored: g.mirrored, mirrored_vertically: g.mirrored_vertically, ..Geometry::default() };
    let placing = upright.placing(size);
    // A window counts its rows from the bottom, a placing from the top.
    let corner = |x: f64, y: f64| placing.on_scan(Point::new(window.x + x * window.width, 1.0 - window.y - y * window.height));
    let (a, b) = (corner(0.0, 0.0), corner(1.0, 1.0));
    let along = |a: f64, b: f64, n: usize| {
        let at = |v: f64| ((v * n as f64).round().max(0.0) as usize).min(n);
        let (low, high) = (at(a.min(b)), at(a.max(b)));
        // A window too small to read a picture in reads the whole.
        if high - low < 16 { (0, n) } else { (low, high) }
    };
    let ((x0, x1), (y0, y1)) = (along(a.x, b.x, w), along(a.y, b.y, h));
    [x0, y0, x1, y1]
}

impl Pipeline {
    /// `evened`, a scan at `scale` of its full frame, drawn by its recipe; as it is where `s` lays none.
    pub(super) fn rescued(&mut self, graph: &mut Graph, evened: Image, s: &PipelineSettings, scale: f64, inputs: &Inputs) -> Result<Image> {
        let Some((rescue, r)) = s.rescued() else { return Ok(evened) };
        let extent = evened.extent();
        let whole = match inputs.plate {
            Some(p) => {
                let at = f64::from(p.extent().w) * scale / f64::from(extent.w.max(1));
                self.evened(graph, Image::new(p), s, at, inputs)?
            }
            None => evened.clone(),
        };
        let long = f64::from(whole.extent().w.max(whole.extent().h));
        let small = if long > SIDE as f64 { whole.lanczos(SIDE as f64 / long) } else { whole };
        let k = kernel(s, r, rescue.amount);
        let e = small.extent();
        let seen = seen(&s.geometry, (e.w as usize, e.h as usize));
        let key = (small.key(), rescue.recipe, [r.stops, r.black].map(|v| v.map(f32::to_bits)), seen);
        let map = match self.rescues.iter().position(|(kept, _)| *kept == key) {
            Some(i) => self.rescues.remove(i).1,
            None => {
                let light = graph.render(&small, e, None)?;
                let v = light.iter().map(|p| k.densities([p[0], p[1], p[2]])).collect();
                let map = oni_rescue::map(rescue.recipe, &Densities { w: e.w as usize, h: e.h as usize, seen, v });
                graph.upload(e.w, e.h, &map.v)?
            }
        };
        if self.rescues.len() == KEPT {
            self.rescues.remove(0);
        }
        self.rescues.push((key, map.clone()));
        let to = [f64::from(e.w) / f64::from(extent.w.max(1)), f64::from(e.h) / f64::from(extent.h.max(1))].map(|v| v as f32);
        let place = [[to[0], 0.0, -to[0] * extent.x as f32], [0.0, to[1], -to[1] * extent.y as f32]];
        Ok(evened.then_reading(Rescued { k, place, drawn: map.extent() }, &[Image::new(&map)]))
    }
}
