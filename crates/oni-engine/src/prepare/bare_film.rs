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
    /// Each channel's density under the decode's white there, at its roll's exposure.
    pub tone: [f32; 3],
    /// Whether it may be laid with no hand confirming it.
    pub sure: bool,
}

/// Those of `photos` a roll's base is looked for on, spread evenly over it.
pub fn sample<T>(photos: &[T]) -> impl Iterator<Item = &T> {
    let n = photos.len().min(SAMPLE);
    (0..n).map(move |i| &photos[(2 * i + 1) * photos.len() / (2 * n)])
}

/// None of the photos could be read: nothing is known of their film.
#[derive(Clone, Copy, Debug)]
pub struct Unread;

/// The film whose lamp a photo in `mode` is read past; none for one that holds no negative.
fn film(mode: ConversionMode) -> Option<Film> {
    match mode {
        ConversionMode::Negative => Some(Film::Colour),
        ConversionMode::Monochrome => Some(Film::Silver),
        _ => None,
    }
}

fn scan<'a>(d: &'a crate::render::Decoded, s: &PipelineSettings) -> Scan<'a> {
    Scan { width: d.linear.width, height: d.linear.height, pixels: &d.linear.pixels, stops: s.capture_stops }
}

/// The bare film of `photos`, one roll's or a photo alone, each on the settings it is decoded under; none where none shows.
pub fn shown(photos: &[(String, PipelineSettings)]) -> Result<Option<Shown>, Unread> {
    let Some(film) = photos.first().and_then(|p| film(p.1.mode)) else { return Ok(None) };
    let read = crate::across::each(photos, |(path, s)| copies::of(Path::new(path), Reading::of(s)).ok());
    let read: Vec<_> = photos.iter().zip(&read).filter_map(|(p, d)| Some((p, d.as_ref()?))).collect();
    if read.is_empty() {
        return Err(Unread);
    }
    let scans: Vec<Scan> = read.iter().map(|((_, s), d)| scan(d, s)).collect();
    Ok(find(&scans, film).map(|found| Shown {
        path: read[found.scan].0.0.clone(),
        at: Point::new(found.at[0], found.at[1]),
        tone: found.tone,
        sure: found.sure,
    }))
}

/// The stops of each of `paths` past the exposure most of them share, as their own bare film tells it on the settings `on`
/// gives; none where a few of them tell the same light, the roll then read no further.
pub fn apart(paths: &[String], on: impl Fn(&str) -> Option<PipelineSettings> + Sync) -> Vec<f32> {
    let even = vec![0.0; paths.len()];
    // A photo of three passes takes its light from three files.
    if paths.iter().any(|p| oni_library::rgb_passes::named_by(p).is_some()) {
        return even;
    }
    let tone = |path: &str| {
        let photo = (path.to_string(), on(path)?);
        shown(&[photo]).ok().flatten().filter(|s| s.sure).map(|s| s.tone)
    };
    let few: Vec<&String> = sample(paths).collect();
    if oni_measure::bare_film::alike(&crate::across::each(&few, |p| tone(p))) {
        return even;
    }
    oni_measure::bare_film::stops(&crate::across::each(paths, |p| tone(p)))
}

/// Where the photo at `path` holds bare film of `tone`, its roll's, in fractions of its scan; none where it shows none.
pub fn held(path: &str, s: &PipelineSettings, tone: [f32; 3]) -> Result<Option<Point>, Unread> {
    let Some(film) = film(s.mode) else { return Ok(None) };
    let read = copies::of(Path::new(path), Reading::of(s)).map_err(|_| Unread)?;
    Ok(oni_measure::bare_film::held(&scan(&read, s), film, tone).map(|at| Point::new(at[0], at[1])))
}
