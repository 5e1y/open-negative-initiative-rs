//! Where a photo's picture lies on its scan, read off its preview: on its edges, inside the holder, the perforations and
//! the film's bare border, whatever the film and its format, then agreed on by the roll it was scanned with.

use super::lights::{Kind, kept_beside};
use crate::across::each;
use crate::display::Screen;
use crate::render::copies;
use agree::Read;
use oni_settings::cg::Rect;
use oni_settings::frame::Geometry;
use oni_settings::geometry::placing;
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::Path;
use std::sync::Arc;

mod agree;
mod network;
mod picture;
#[cfg(test)]
mod tests;

/// The side the preview is read at: a thousandth of the picture holds half a pixel.
const SIDE: usize = 640;
/// The share of a roll's photos whose picture holds the roll's window, one misread leaving it whole.
const HELD: f64 = 0.9;
/// 150 bytes a photo: some five thousand photos.
const CAP: u64 = 750_000;
const FOUND: Kind = Kind { ending: "window", cap: CAP, on: "" };

/// The photos one camera scanned in one holder, a photo alone being none, and their film's format where a hand said it:
/// its long side over its short one.
#[derive(Clone, Default)]
pub struct Scanned {
    pub photos: Arc<Vec<String>>,
    pub format: Option<f32>,
}

impl Scanned {
    /// The window the photo at `path` is measured in, on its picture's edges, a share of its scan turned as `geometry` turns
    /// it: put right by the pictures already found on its roll, none of which is read for it.
    pub fn window(&self, path: &str, geometry: &Geometry) -> Rect {
        self.window_in(copies::folder().as_deref(), path, geometry)
    }

    /// `window`, the readings kept in `dir`.
    fn window_in(&self, dir: Option<&Path>, path: &str, geometry: &Geometry) -> Rect {
        let Some(own) = read(dir, path, geometry, self.format) else { return geometry.crop };
        let others = self.photos.iter().filter(|p| *p != path && geometry.angle == 0.0);
        let reads: Vec<Read> = std::iter::once(own).chain(others.filter_map(|p| kept(dir, p, self.format))).collect();
        laid(agree::agreed(&reads)[0], geometry)
    }

    /// The windows of `photos`, each turned as its geometry says: every picture of the roll found, then agreed on.
    pub fn windows(&self, photos: &[(String, Geometry)]) -> Vec<Rect> {
        let dir = copies::folder();
        let found = each(photos, |(p, g)| read(dir.as_deref(), p, g, self.format));
        // A straightened scan is read as it is shown, in a frame of its own: it speaks for itself alone.
        let together: Vec<usize> = (0..photos.len()).filter(|&i| photos[i].1.angle == 0.0 && found[i].is_some()).collect();
        let agreed = agree::agreed(&together.iter().filter_map(|&i| found[i]).collect::<Vec<_>>());
        let mut sides: Vec<Option<[f64; 4]>> = found.iter().map(|r| r.map(|r| r.sides)).collect();
        together.iter().zip(agreed).for_each(|(&i, r)| sides[i] = Some(r));
        photos.iter().zip(sides).map(|((_, g), r)| r.map_or(g.crop, |r| laid(r, g))).collect()
    }

    /// The photo's picture found and kept, ahead of whoever asks its window.
    pub fn ahead(&self, path: &str) {
        read(copies::folder().as_deref(), path, &Geometry::default(), self.format);
    }
}

/// The window a whole roll is measured in, the one the pictures of its `windows` hold; none on no photo.
pub fn shared(windows: &[Rect]) -> Option<Rect> {
    let deepest = |of: fn(&Rect) -> f64| {
        let mut all: Vec<f64> = windows.iter().map(of).collect();
        all.sort_by(f64::total_cmp);
        all.get((HELD * (all.len().max(1) - 1) as f64).round() as usize).copied()
    };
    let (left, low) = (deepest(|r| r.x)?, deepest(|r| r.y)?);
    let (right, high) = (deepest(|r| 1.0 - r.x - r.width)?, deepest(|r| 1.0 - r.y - r.height)?);
    Some(Rect { x: left, y: low, width: 1.0 - left - right, height: 1.0 - low - high })
}

/// How the photo is read: as its scan stands whatever its turns, a straightened one alone as it is shown.
fn framing(geometry: &Geometry) -> Geometry {
    if geometry.angle == 0.0 { Geometry::default() } else { Geometry { crop: Rect::UNIT, measure_window: None, ..*geometry } }
}

/// What a reading of `path` holds for: its file, how it is framed, the format told and the finding's code.
fn print(path: &str, framing: &Geometry, format: Option<f32>) -> Option<String> {
    let start = PipelineSettings { geometry: *framing, ..PipelineSettings::rest(ConversionMode::Negative, false) };
    let facts = crate::measuring::facts(path, &start)?;
    Some(oni_measure::key::roll_fingerprint(&start, &format!("window {format:?} {framing:?}{facts}")))
}

/// The picture found on the photo at `path`, kept in `dir`, beside its reduced copy; none for a file no reader takes.
fn read(dir: Option<&Path>, path: &str, geometry: &Geometry, format: Option<f32>) -> Option<Read> {
    let framing = framing(geometry);
    let (sides, shape) = kept_beside(dir, &FOUND, path, print(path, &framing, format), || {
        let scan = scan(Path::new(path), &framing)?;
        Some((picture::found(&scan, format), scan.w as f64 / scan.h as f64))
    })?;
    Some(Read { sides, shape })
}

/// The picture found before on the photo at `path`, its scan as it stands; none where none was.
fn kept(dir: Option<&Path>, path: &str, format: Option<f32>) -> Option<Read> {
    let (sides, shape) = kept_beside(dir, &FOUND, path, print(path, &Geometry::default(), format), || None)?;
    Some(Read { sides, shape })
}

/// The photo at `path` framed as `framing` says, `SIDE` long.
fn scan(path: &Path, framing: &Geometry) -> Option<picture::Scan> {
    let (rgba, w, h) = crate::preview::preview(path, SIDE, Screen::Srgb, framing)?;
    let pixels = rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.0)).collect();
    let scan = picture::Scan { pixels, w, h };
    // A camera's own JPEG comes at an eighth of its size or a quarter, never smaller than asked.
    let k = SIDE as f64 / w.max(h) as f64;
    Some(if k < 1.0 { scan.reduced(((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1)) } else { scan })
}

/// `sides`, found on the scan as it stands, on the photo as `geometry` turns it, its origin at the lower left; a straightened
/// scan's stay where they were read.
fn laid([left, top, right, bottom]: [f64; 4], geometry: &Geometry) -> Rect {
    let turns = if geometry.angle == 0.0 { *geometry } else { Geometry::default() };
    // A point `p` of the photo shown reads the scan at `a·p + b`: turned back, `aᵀ·(p − b)`, on a photo a unit wide.
    let ([a, b, c, d], _, _) = placing::orientation(&turns, (1.0, 1.0));
    let [a, b, c, d] = [a, b, c, d].map(f64::from);
    let from = [if a + b < 0.0 { 1.0 } else { 0.0 }, if c + d < 0.0 { 1.0 } else { 0.0 }];
    let shown = |x: f64, y: f64| (a * (x - from[0]) + c * (y - from[1]), b * (x - from[0]) + d * (y - from[1]));
    let (one, two) = (shown(left, top), shown(right, bottom));
    let (x, y) = (one.0.min(two.0), one.1.min(two.1));
    let (width, height) = ((one.0 - two.0).abs(), (one.1 - two.1).abs());
    Rect { x, y: 1.0 - y - height, width, height }
}
