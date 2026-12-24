//! A film's bare base found with no hand: on a few of a roll's photos, or on a photo alone, read on their reduced copies.

use crate::render::{Reading, copies};
use oni_measure::bare_film::{Film, Scan, find};
use oni_settings::cg::Point;
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::Path;

/// The photos of a roll its base is looked for on: enough to share one tone, few enough to be read as Prepare is pressed.
const SAMPLE: usize = 6;

/// Where a film's bare base shows, for a pick to read it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub path: String,
    /// In fractions of the scan from its top left.
    pub at: Point,
    /// Whether it may be laid with no hand confirming it.
    pub sure: bool,
}

/// Those of `photos` a roll's base is looked for on, spread evenly over it.
pub fn sample<T>(photos: &[T]) -> impl Iterator<Item = &T> {
    let n = photos.len().min(SAMPLE);
    (0..n).map(move |i| &photos[(2 * i + 1) * photos.len() / (2 * n)])
}

/// The bare film of `photos`, one roll's or a photo alone, each on the settings it is decoded under; none where none reads.
pub fn shown(photos: &[(String, PipelineSettings)]) -> Option<Shown> {
    let film = match photos.first()?.1.mode {
        ConversionMode::Negative => Film::Colour,
        ConversionMode::Monochrome => Film::Silver,
        _ => return None,
    };
    let read = crate::across::each(photos, |(path, s)| copies::of(Path::new(path), Reading::of(s)).ok());
    let read: Vec<_> = photos.iter().zip(&read).filter_map(|(p, d)| Some((p, d.as_ref()?))).collect();
    let scans: Vec<Scan> = read
        .iter()
        .map(|((_, s), d)| Scan { width: d.linear.width, height: d.linear.height, pixels: &d.linear.pixels, stops: s.capture_stops })
        .collect();
    let found = find(&scans, film)?;
    Some(Shown { path: read[found.scan].0.0.clone(), at: Point::new(found.at[0], found.at[1]), sure: found.sure })
}
