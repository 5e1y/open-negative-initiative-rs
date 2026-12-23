//! How far a photo's film spreads each layer, read on the photo over its bare film (`oni_spreads`): what a photo says alone,
//! and what a whole roll's say together. Kept beside its reduced copy as its lights are.

use super::lights::{Kind, kept_with};
use crate::render::copies;
use oni_measure::truncate::Stage;
use oni_measure::window::{integral, measurement_windows};
use oni_settings::PipelineSettings;
use oni_settings::axis::graduation;
use oni_settings::cg::Rect;
use oni_settings::frame::Spreads;
use oni_spreads::{Method, Picture, Readings};

/// 1 KB a photo: some four thousand photos.
const CAP: u64 = 4_000_000;

/// The readings of the photo at `path` over `black`, on what `start` gives for `window`, else for the one found on its
/// scan, given its `lights`, both shares of the axis at `start`'s gains; none where the photo cannot be read.
pub fn of(path: &str, window: Option<Rect>, start: impl FnOnce(Rect) -> PipelineSettings, black: [f32; 3], lights: [f32; 3]) -> Option<Readings> {
    let on = format!("{black:?} ");
    let kind = Kind { ending: "spreads", cap: CAP, on: &on };
    kept_with(copies::folder().as_deref(), &kind, path, window, start, |path, start| {
        let picture = picture(path, start, black)?;
        Some(oni_spreads::read(&picture, [0, 1, 2].map(|c| f64::from((lights[c] - black[c]) * graduation::span()))))
    })
}

/// The photo inside its window as its levels are handed it, its densities over `black`.
fn picture(path: &str, start: &PipelineSettings, black: [f32; 3]) -> Option<Picture> {
    let plane = crate::measuring::measurer()?.with(path, start, |r, copy| r.plane(copy, start, Stage::Levels))?;
    let window = measurement_windows(&plane.extent(), start).first().copied().unwrap_or(plane.extent());
    let (w, h, pixels) = plane.bitmap(&integral(&window));
    let densities = pixels.iter().map(|p| [0, 1, 2].map(|c| (p[c] - black[c]) * graduation::span())).collect();
    Some(Picture::held(w, h, densities))
}

/// What each choice of whites hears in `readings`, a photo's or a roll's (`oni_spreads::over_roll`).
pub fn heard(readings: &Readings) -> Spreads {
    let of = |m: Method| m.of(readings).map(|r| r.map(|v| v.exp() as f32));
    Spreads { camps: of(Method::Camps), regards: of(Method::Regards), jury: of(Method::Jury) }
}
