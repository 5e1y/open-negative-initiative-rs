//! A scratch's patches: its repair made once along its whole path, on the decoded scan before anything is laid, then
//! cut to its parts, so two parts that overlap hold the same pixels.

use oni_measure::scratch::{Band, repaired};
use oni_pipeline::corrections::{self, Area};
use oni_settings::frame::{Correction, Scratch};

/// The film read either side of a path for its tone, in pixels of the scan.
const BESIDE: f64 = 14.0;
/// The least light a logarithm is taken of: a decode holds none on its blackest pixels.
const LEAST: f32 = 1e-6;

/// A part of a scratch, where its patch lies on the scan, and the patch.
pub struct Part {
    pub correction: Correction,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

/// The pixels of the scan, left, top, width and height, a repair of `scratch` reads on a scan of `size`: each part's
/// patch and the film beside the path. None for a path of fewer than two points, or one a damaged sidecar lays off the
/// scan or measures against a base no light gives.
pub fn window(scratch: &Scratch, size: (f64, f64)) -> Option<[u32; 4]> {
    let on = |p: &oni_settings::cg::Point| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
    if !scratch.path.iter().all(on) || !scratch.base.iter().all(|b| b.is_finite() && *b > 0.0) {
        return None;
    }
    let extent: Area = [0.0, 0.0, size.0, size.1];
    let mut bounds: Option<[f64; 4]> = None;
    for part in scratch.parts() {
        let [x, y, w, h] = corrections::patch_rect(&part, extent);
        let at = [x - BESIDE, y - BESIDE, x + w + BESIDE, y + h + BESIDE];
        let b = bounds.unwrap_or(at);
        bounds = Some([b[0].min(at[0]), b[1].min(at[1]), b[2].max(at[2]), b[3].max(at[3])]);
    }
    let [x0, y0, x1, y1] = bounds?;
    let (x0, y0) = (x0.max(0.0).floor(), y0.max(0.0).floor());
    let (x1, y1) = (x1.min(size.0).ceil(), y1.min(size.1).ceil());
    (x1 > x0 && y1 > y0).then_some([x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
}

/// `scratch` repaired on `pixels`, its `window` of a scan of `size`, as its parts' patches. None when the film along it
/// cannot be measured on any channel; a channel that cannot alone stays as scanned.
pub fn patches(scratch: &Scratch, size: (f64, f64), window: [u32; 4], mut pixels: Vec<[f32; 4]>) -> Option<Vec<Part>> {
    let [left, top, width, height] = window.map(|v| v as usize);
    let path: Vec<(f64, f64)> = scratch.path.iter().map(|p| (p.x * size.0 - left as f64, p.y * size.1 - top as f64)).collect();
    let (first, last) = (*path.first()?, *path.last()?);
    // A scratch across the film is read turned: its path has one place in each line it runs through.
    let turned = (last.1 - first.1).abs() > (last.0 - first.0).abs();
    let (long, across) = if turned { (height, width) } else { (width, height) };
    let mut along: Vec<(f64, f64)> = path.iter().map(|&(x, y)| if turned { (y, x) } else { (x, y) }).collect();
    if first_after_last(&along) {
        along.reverse();
    }
    if along.windows(2).any(|w| w[1].0 <= w[0].0) {
        return None;
    }
    let (from, to) = (along[0].0.max(0.0).floor() as usize, (along[along.len() - 1].0.ceil() as usize).min(long));
    let index = |i: usize, j: usize| if turned { i * width + j } else { j * width + i };
    // Pixel `i` has its middle at `i + 0.5`, and the repair counts rows from the first's middle.
    let centres: Vec<f64> = (from..to).map(|i| place(&along, i as f64 + 0.5) - 0.5).collect();
    // An end of the path short of the scan's own lies within the film.
    let (offset, length) = if turned { (top, size.1) } else { (left, size.0) };
    let open = [offset + from > 0, ((offset + to) as f64) < length];
    let mut any = false;
    for c in 0..3 {
        let log = (0..across).flat_map(|j| (from..to).map(move |i| (i, j))).map(|(i, j)| f64::from(pixels[index(i, j)][c].max(LEAST)).ln()).collect();
        let band = Band { width: to - from, log };
        let Some(out) = repaired(&band, &centres, f64::from(scratch.base[c].max(LEAST)).ln(), open) else { continue };
        any = true;
        for (k, (was, now)) in band.log.iter().zip(&out).enumerate().filter(|(_, (was, now))| was != now) {
            let pixel = &mut pixels[index(from + k % band.width, k / band.width)][c];
            *pixel *= (now - was).exp() as f32;
        }
    }
    if !any {
        return None;
    }
    let cut = |correction: Correction| {
        let [x, y, w, h] = corrections::patch_rect(&correction, [0.0, 0.0, size.0, size.1]).map(|v| v as usize);
        let rows = (y - top..y - top + h).flat_map(|r| pixels[r * width + x - left..r * width + x - left + w].iter().copied());
        Part { width: w as u32, height: h as u32, pixels: rows.collect(), correction }
    };
    Some(scratch.parts().map(cut).collect())
}

fn first_after_last(along: &[(f64, f64)]) -> bool {
    along.first().map(|p| p.0) > along.last().map(|p| p.0)
}

/// Where the path, in order, lies at `at` along it: straight between two of its points, level past its ends.
fn place(along: &[(f64, f64)], at: f64) -> f64 {
    let next = along.partition_point(|p| p.0 <= at);
    if next == 0 || next == along.len() {
        return along[next.saturating_sub(1)].1;
    }
    let (a, b) = (along[next - 1], along[next]);
    a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
}

#[cfg(test)]
mod tests;
