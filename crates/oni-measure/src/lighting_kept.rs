//! Auto White Point on a frame Prepare the Roll already read: its three shares before Lighting's points kept from the
//! roll's measure, then carried onto the settings the roll writes through the chain's own map of each channel, read on
//! a ramp of scan values, so the frame is neither decoded nor rendered again.

use crate::lighting::{before_points, code, in_bands, medians, white_on, windows};
use crate::reader::{Copy, Reader};
use crate::truncate::Stage;
use oni_settings::PipelineSettings;
use oni_settings::frame::{FlatField, Geometry};

/// A share kept as `u16` steps of `STEP` above `FLOOR`, from one window under the black to three over: about 5 MB a
/// 2000 px frame, so a roll's readings wait for its reference without holding its copies.
const FLOOR: f32 = -1.0;
const STEP: f32 = 1.0 / 16384.0;
/// A pixel outside the picture.
const HOLE: u16 = u16::MAX;

/// The ramp's scan values, spaced evenly in density from a near-opaque film to past the brightest light, as many as a
/// channel's map needs to be read by straight segments within a thousandth of a stop.
const RAMP: usize = 4096;
const DARKEST: f32 = 1e-5;
const BRIGHTEST: f32 = 8.0;

/// A frame read before its points on the settings it was measured on: each window's pixels, each channel's share.
pub struct Kept {
    settings: PipelineSettings,
    windows: Vec<(usize, usize, Vec<[u16; 3]>)>,
}

fn stepped(share: f32) -> u16 {
    ((share - FLOOR) / STEP).round().clamp(0.0, f32::from(HOLE - 1)) as u16
}

fn share(step: u16) -> f32 {
    FLOOR + f32::from(step) * STEP
}

/// The frame on `copy` read before its points on `s`, each channel's share in its measuring windows.
pub fn kept(r: &mut Reader, copy: Copy, s: &PipelineSettings) -> Option<Kept> {
    let settings = before_points(s);
    let windows = windows(r, copy, &settings)?
        .into_iter()
        .map(|(w, h, pixels)| (w, h, pixels.iter().map(|p| if p[3] > 0.5 { [0, 1, 2].map(|c| stepped(code(p[c]))) } else { [HOLE; 3] }).collect()))
        .collect();
    Some(Kept { settings, windows })
}

/// The White point on `s`, read on the frame `kept` holds, each channel carried onto `s` before its points.
pub fn white_point(r: &mut Reader, kept: &Kept, s: &PipelineSettings) -> Option<f32> {
    let unpointed = before_points(s);
    let maps = Maps::between(ramp(r, &kept.settings)?, ramp(r, &unpointed)?);
    let shares = kept
        .windows
        .iter()
        .flat_map(|(w, h, pixels)| {
            let top = in_bands(*h, &|ys| {
                pixels[ys.start * w..ys.end * w].iter().map(|p| (p[0] != HOLE).then(|| (0..3).map(|c| maps.at(c, share(p[c]))).fold(f32::MIN, f32::max))).collect()
            });
            medians(*w, *h, &top)
        })
        .collect();
    white_on(shares)
}

/// Each channel's share on `s` along the ramp, the frame's place-bound steps left out: they lie the same under
/// every setting the map is read between, so what is left depends on the settings alone.
fn ramp(r: &mut Reader, s: &PipelineSettings) -> Option<Vec<[f32; 3]>> {
    let pixels: Vec<[f32; 4]> = (0..RAMP)
        .map(|i| {
            let v = (DARKEST.ln() + (BRIGHTEST / DARKEST).ln() * i as f32 / (RAMP - 1) as f32).exp();
            [v, v, v, 1.0]
        })
        .collect();
    let source = r.graph.upload(RAMP as u32, 1, &pixels).ok()?;
    let plain = PipelineSettings { geometry: Geometry::default(), flat_field: FlatField::default(), corrections: Default::default(), ..s.clone() };
    let image = r.image(Copy { source: &source, full_width: None }, &plain, Stage::ManualCurves)?;
    let read = r.graph.render(&image, image.extent(), None).ok()?;
    (read.len() == RAMP).then(|| read.iter().map(|p| [0, 1, 2].map(|c| code(p[c]))).collect())
}

/// Each channel's share on the settings read from, mapped to its share on the settings carried onto: both ramps read
/// at the same scan values, sorted by the first, straight between nodes and on past either end.
struct Maps([Vec<(f32, f32)>; 3]);

impl Maps {
    fn between(from: Vec<[f32; 3]>, to: Vec<[f32; 3]>) -> Maps {
        Maps(std::array::from_fn(|c| {
            let mut nodes: Vec<(f32, f32)> = from.iter().zip(&to).map(|(f, t)| (f[c], t[c])).filter(|(f, t)| f.is_finite() && t.is_finite()).collect();
            nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
            nodes.dedup_by(|a, b| a.0 == b.0);
            nodes
        }))
    }

    fn at(&self, c: usize, share: f32) -> f32 {
        let nodes = &self.0[c];
        if nodes.len() < 2 {
            return nodes.first().map_or(share, |n| n.1);
        }
        let i = nodes.partition_point(|n| n.0 < share).clamp(1, nodes.len() - 1);
        let ((x0, y0), (x1, y1)) = (nodes[i - 1], nodes[i]);
        y0 + (share - x0) * (y1 - y0) / (x1 - x0)
    }
}
