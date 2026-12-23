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

/// A tile's decode averaged down on its own thread to this many tiles' side before the GPU takes it: a 47 MP photo's
/// tile then holds the GPU 8 ms, not 70, which a canvas render would wait behind; the tile moves under half a level.
const SOURCE_TILES: usize = 3;

/// The photo through the per-pixel pipeline on `settings`, `side` on its long side, in linear light,
/// and the pipeline's own time.
pub fn developed(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings, side: usize) -> Result<(render::Linear, Duration), String> {
    let reading = render::Reading::of(settings);
    let known = previews.lock().expect("previews").get(path, &reading);
    let negative = match known {
        Some(n) => n,
        None => {
            let source = (side * SOURCE_TILES) as f64;
            // A copy is drawn from as it is: averaged down once more, by less than two, its grain would show in the tile.
            let decoded = if source <= render::copies::SIDE && render::copies::kept() {
                render::copies::of(Path::new(path), reading.clone())?
            } else {
                let mut decoded = render::decode_for(Path::new(path), reading.clone(), render::PREVIEW_SIDE)?;
                decoded.linear = render::shrunk(&decoded.linear, source);
                decoded
            };
            let n = Arc::new(engine.prepare(decoded)?);
            previews.lock().expect("previews").insert(path.to_string(), reading, n.clone());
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
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).map_err(|e| e.to_string())?.settings;
    drawn_on(engine, previews, path, (&settings, super::SIDE), screen, seed, (support, key))
}

/// `drawn` on `settings` rather than what the photo's own sidecar holds, `side` on its long side: a key of its own for each.
pub fn drawn_on(
    engine: &Shared,
    previews: &Arc<Mutex<Previews>>,
    path: &str,
    (settings, side): (&oni_settings::PipelineSettings, usize),
    screen: Screen,
    seed: u32,
    (support, key): (&Path, &str),
) -> Result<Drawn, String> {
    let asked = Instant::now();
    if super::depicted(support, key).is_some_and(|held| super::current(&held, settings))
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
    if !crate::scans::is_converted(settings)
        && let Some(jpeg) = crate::scans::scan(Path::new(path))
    {
        return made(jpeg, super::of_scan(), Duration::ZERO);
    }
    let (linear, pipeline) = developed(engine, previews, path, settings, side)?;
    let (w, h) = (linear.width, linear.height);
    let srgb = render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, seed), 1);
    let jpeg = super::jpeg(&srgb, w, h).ok_or(tr("the thumbnail cannot be encoded"))?;
    made(jpeg, super::of_look(settings), pipeline)
}

/// What a picture's room asks of its render: the side its whole frame renders at, from its crop's size and its frame's
/// long side.
pub type Sizing<'a> = &'a dyn Fn((f64, f64), f64) -> usize;

/// A picture's RGBA bytes on its screen, its width and its height.
pub type Rgba = (Vec<u8>, usize, usize);

/// The render an export writes of `settings`, whatever the frame's conversion, as RGBA on `screen` at the side `side` asks.
pub fn pictured(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings, side: Sizing, screen: Screen) -> Result<Rgba, String> {
    let negative = preview(engine, previews, path, settings)?;
    let at = sized(&negative, settings, side);
    let linear = engine.lock().map_err(|_| tr("the render engine failed earlier"))?.render(&negative, settings, Some(at))?;
    Ok(on_screen(&linear, screen))
}

/// The frame as Prepare shows it on `settings`: its scan healed, evened, flat-fielded and framed, never inverted, as RGBA on
/// `screen` at the side `side` asks.
pub fn framed(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings, side: Sizing, screen: Screen) -> Result<Rgba, String> {
    let negative = preview(engine, previews, path, settings)?;
    let at = sized(&negative, settings, side);
    let linear = engine.lock().map_err(|_| tr("the render engine failed earlier"))?.framed(&negative, settings, at)?;
    Ok(on_screen(&linear, screen))
}

/// A print of the year's story, `side` on its long side, as RGBA on `screen`: a converted photo as its sidecar develops
/// it, else the scan as its file holds it; none for a file neither reads.
pub fn print(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, side: usize, screen: Screen) -> Option<Rgba> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).ok()?.settings;
    if crate::scans::is_converted(&settings) {
        return developed(engine, previews, path, &settings, side).ok().map(|(linear, _)| on_screen(&linear, screen));
    }
    crate::preview::preview(Path::new(path), side, screen, &settings.geometry)
}

/// `path`'s preview read as `settings` read it, decoded once for each reading `previews` keeps.
fn preview(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings) -> Result<Arc<render::Negative>, String> {
    let reading = render::Reading::of(settings);
    if let Some(n) = previews.lock().expect("previews").get(path, &reading) {
        return Ok(n);
    }
    let n = Arc::new(engine.prepare(render::decode_for(Path::new(path), reading.clone(), render::PREVIEW_SIDE)?)?);
    previews.lock().expect("previews").insert(path.to_string(), reading, n.clone());
    Ok(n)
}

/// The side `side` asks of `negative`'s whole frame for its crop on `settings`.
fn sized(negative: &render::Negative, settings: &oni_settings::PipelineSettings, side: Sizing) -> usize {
    let full = negative.full();
    side(crate::export::cropped_size(full, settings), full.0.max(full.1))
}

fn on_screen(linear: &render::Linear, screen: Screen) -> Rgba {
    let (w, h) = (linear.width, linear.height);
    (render::encoded(linear, &Params::new(screen, w as u32, h as u32, 0), 1), w, h)
}

#[cfg(test)]
mod tests {
    use super::SOURCE_TILES;
    use crate::display::{Params, Screen};
    use crate::render::{self, Decoded, Device, Engine, Reading};
    use crate::thumbnails::SIDE;
    use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};

    /// The mean distance of two tiles in 8-bit sRGB levels.
    fn levels_apart(a: &render::Linear, b: &render::Linear) -> f64 {
        assert_eq!((a.width, a.height), (b.width, b.height));
        let srgb = |l: &render::Linear| render::encoded(l, &Params::new(Screen::Srgb, l.width as u32, l.height as u32, 0), 1);
        let (a, b) = (srgb(a), srgb(b));
        let d: u64 = a.chunks(4).zip(b.chunks(4)).flat_map(|(p, q)| (0..3).map(move |c| u64::from(p[c].abs_diff(q[c])))).sum();
        d as f64 / (a.len() / 4 * 3) as f64
    }

    /// A tile drawn from its decode averaged down to `SOURCE_TILES` tiles reads within a level of one drawn from the
    /// preview, a negative's and a digital photo's; twin: one drawn from a source a tile long does not.
    #[test]
    fn a_tile_from_its_reduced_decode_reads_as_one_from_the_preview() {
        let Some(roll) = oni_fixtures::raw_dir("a_tile_from_its_reduced_decode_reads_as_one_from_the_preview") else { return };
        let path = roll.join("DSC_6432.NEF");
        let Ok(device) = Device::open() else { return eprintln!("no adapter: the tiles are not compared") };
        let engine = Engine::shared(&device);
        let digital = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("kodak-portra-800"));
        for s in [PipelineSettings::rest(ConversionMode::Negative, true), digital] {
            let Ok(decoded) = render::decode_for(&path, Reading::of(&s), render::PREVIEW_SIDE) else { return eprintln!("SKIPPED: no {}", path.display()) };
            let tile = |side: Option<usize>| {
                let linear = side.map_or_else(|| decoded.linear.clone(), |side| render::shrunk(&decoded.linear, side as f64));
                let n = engine.prepare(Decoded { linear, full_width: decoded.full_width, undeclared: None, seed: decoded.seed }).expect("prepared");
                engine.lock().expect("engine").render(&n, &s.per_pixel_only(), Some(SIDE)).expect("a tile")
            };
            let preview = tile(None);
            let (kept, short) = (levels_apart(&preview, &tile(Some(SIDE * SOURCE_TILES))), levels_apart(&preview, &tile(Some(SIDE))));
            println!("{:?}: {kept:.2} levels from the preview's tile, {short:.2} from a tile-long source", s.mode);
            assert!(kept < 1.0, "{kept:.2} levels apart");
            assert!(short > 1.0, "twin: a source a tile long reads {short:.2} levels apart");
        }
    }

    /// Prepare's picture shows a negative as its scan holds it, its dark half darker, where the render an export writes
    /// inverts it; twin: that render shows the dark half lighter.
    #[test]
    fn a_framed_picture_is_never_inverted_and_the_written_render_is() {
        use super::{Rgba, framed, pictured};
        let Ok(device) = Device::open() else { return eprintln!("no adapter: the pictures are not compared") };
        let dir = std::env::temp_dir().join(format!("oni-framed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let path = dir.join("halves.tif");
        oni_fixtures::tiff::pixels_tiff(&path, 96, 64, |x, _| if x < 48 { [0.15; 3] } else { [0.6; 3] });
        let (engine, previews) = (Engine::shared(&device), std::sync::Arc::new(std::sync::Mutex::new(render::Previews::default())));
        let negative = PipelineSettings::rest(ConversionMode::Negative, false);
        let side = |_: (f64, f64), long: f64| long as usize;
        // The green level's mean over the left and the right thirds.
        let halves = |(rgba, w, h): Rgba| {
            let green = |x: usize, y: usize| f64::from(rgba[(y * w + x) * 4 + 1]);
            let mean = |xs: std::ops::Range<usize>| (0..h).flat_map(|y| xs.clone().map(move |x| green(x, y))).sum::<f64>() / (h * xs.len()) as f64;
            (mean(0..w / 3), mean(w - w / 3..w))
        };
        let path = path.to_string_lossy();
        let (dark, light) = halves(framed(&engine, &previews, &path, &negative, &side, Screen::Srgb).expect("framed"));
        assert!(dark + 40.0 < light, "the scan's dark half stays dark: {dark:.0} against {light:.0}");
        let (dark, light) = halves(pictured(&engine, &previews, &path, &negative, &side, Screen::Srgb).expect("rendered"));
        assert!(dark > light, "the written render inverts the negative: {dark:.0} against {light:.0}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
