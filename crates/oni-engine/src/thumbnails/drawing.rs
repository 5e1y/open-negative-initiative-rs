//! A tile drawn: the photo's own sidecar developed at `SIDE` through the per-pixel pipeline, as the gallery of every
//! front end draws it, and kept as a JPEG saying what it depicts.

use crate::display::{Params, Screen};
use crate::render::{self, Previews, Shared};
use crate::timing::{self, Kind};
use oni_i18n::tr;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The photo through the per-pixel pipeline on `settings`, `side` on its long side, in linear light,
/// and the pipeline's own time.
pub fn developed(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings, side: usize) -> Result<(render::Linear, Duration), String> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let reading = render::Reading::of(settings);
    let known = previews.lock().expect("previews").get(path, &reading);
    let negative = match known {
        Some(n) => n,
        None => {
            // A RAW read at half size, a third of the second: kept for the editor only when it was read whole.
            let decoded = render::decode_for(Path::new(path), reading.clone(), render::PREVIEW_SIDE)?;
            let halved = mosaic && decoded.full_width > decoded.linear.width as f64;
            let n = Arc::new(engine.prepare(decoded)?);
            if !halved {
                previews.lock().expect("previews").insert(path.to_string(), reading, n.clone());
            }
            n
        }
    };
    let mut guard = engine.lock().map_err(|_| tr("the render engine failed earlier"))?;
    let started = Instant::now();
    let linear = guard.render(&negative, &settings.per_pixel_only(), Some(side))?;
    Ok((linear, started.elapsed()))
}

/// A tile's JPEG to keep, none when its file is kept as it stands, and its RGBA pixels.
pub type Drawn = (Option<Vec<u8>>, (Vec<u8>, usize, usize));

/// The photo's own sidecar through the per-pixel pipeline at `SIDE`, as an sRGB JPEG saying what it depicts, and its tile
/// read back from it; nothing drawn when the file `key` names already depicts the photo as it reads, that file's tile read.
pub fn drawn(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, screen: Screen, seed: u32, (support, key): (&Path, &str)) -> Result<Drawn, String> {
    let asked = Instant::now();
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).map_err(|e| e.to_string())?.settings;
    if super::depicted(support, key).is_some_and(|held| super::current(&held, &settings))
        && let Some(tile) = super::load(support, key, screen)
    {
        return Ok((None, tile));
    }
    let made = |jpeg: Vec<u8>, depicts: String, pipeline: Duration| -> Result<Drawn, String> {
        let jpeg = super::stamped(&jpeg, &depicts);
        let tile = super::decoded(&jpeg, screen).ok_or(tr("the thumbnail cannot be read back"))?;
        super::DRAWN.fetch_add(1, Ordering::Relaxed);
        timing::render(Kind::Thumbnail, &crate::anonymity::token(path), pipeline, asked.elapsed());
        Ok((Some(jpeg), tile))
    };
    // The scan as the file holds it until the frame is converted.
    if !crate::scans::is_converted(&settings)
        && let Some(jpeg) = crate::scans::scan(Path::new(path))
    {
        return made(jpeg, super::of_scan(), Duration::ZERO);
    }
    let (linear, pipeline) = developed(engine, previews, path, &settings, super::SIDE)?;
    let (w, h) = (linear.width, linear.height);
    let srgb = render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, seed), 1);
    let jpeg = super::jpeg(&srgb, w, h).ok_or(tr("the thumbnail cannot be encoded"))?;
    made(jpeg, super::of_look(&settings), pipeline)
}

