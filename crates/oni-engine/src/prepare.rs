//! Prepare the Roll without its window: its model, the roll's measure and what it lays, the same in every shell.

pub mod autos;
pub mod bare_film;
pub mod captures;
pub mod film_read;
pub mod lights;
pub mod model;
pub mod passes;
pub mod roll_measure;
pub mod slides;
pub mod spreads;
pub mod strips;
pub mod trace;
pub mod window_found;

pub use model::*;

use oni_i18n::tr;
use oni_library::capture::CaptureExposure;
use oni_library::rgb_passes;
use oni_measure::{key, roll};
use oni_settings::cg::Rect;
use oni_settings::dyes::dye_set;
use oni_settings::frame::{FlatField, RgbPasses};
use oni_settings::sidecar;
use oni_settings::{ConversionMode, PipelineSettings};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// What a Prepare writes: each frame's path, its settings before and after.
pub type Written = Vec<oni_core::store::roll::WrittenFrame>;

/// A frame as Prepare the Roll shows and measures it: its whole scan, whatever its crop.
pub fn uncropped(s: &PipelineSettings) -> PipelineSettings {
    let mut out = s.clone();
    out.geometry.crop = Rect::UNIT;
    out.geometry.angle = 0.0;
    out
}

pub fn mosaic(path: &str) -> bool {
    oni_decode::decodes_via_mosaic(Path::new(path))
}

/// The settings a frame of a negative's roll is read from, its RGB passes aside: on the roll's film, window and mask,
/// read through its stock's curve, as the base picked on it in the editor later is.
pub(crate) fn measuring_start(
    before: &PipelineSettings,
    film: ConversionMode,
    window: Rect,
    mask: Option<&FlatField>,
    stops: f32,
    stock: Option<&str>,
) -> PipelineSettings {
    let mut start = roll::start(before, film, window, mask, stops);
    start.inverted_source = false;
    dyed(&mut start, stock);
    start
}

/// The reading a frame on `before` is decoded under once its roll is prepared on `film`.
pub fn reading_on(before: &PipelineSettings, film: ConversionMode) -> oni_settings::Reading {
    oni_settings::Reading::of(&roll::start(before, film, Rect::UNIT, None, 0.0))
}

/// A frame the roll card counts as needing no measure: measured with its roll, a slide or a digital photo.
pub(crate) fn measured_or_slide(s: &oni_settings::PipelineSettings) -> bool {
    s.roll_reference.is_some() || !s.mode.is_measured()
}

/// Whether the frame at `path` opens with no Prepare: measured with its roll, a slide, a digital photo or a contact
/// sheet, or a sidecar no write reaches or no read understands, which no Prepare could mark.
pub fn prepared(path: &str) -> bool {
    let path = std::path::Path::new(path);
    let read = oni_settings::sidecar::read(path, oni_decode::decodes_via_mosaic(path));
    read.map_or(true, |l| !l.writable || stands(&l.settings))
}

/// Whether a frame on `s` opens with no Prepare.
pub fn stands(s: &PipelineSettings) -> bool {
    measured_or_slide(s) || s.sheet.is_some()
}

/// The scanned stock a roll's stock names written on a frame; a black-and-white stock and a slide's leave it alone.
pub fn dyed(settings: &mut PipelineSettings, stock: Option<&str>) {
    if let Some(set) = stock.and_then(dye_set) {
        settings.dye_set = set;
    }
}
