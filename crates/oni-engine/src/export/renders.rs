//! The export's renders: the frame decoded whole, rendered unproofed at full resolution and read back
//! in bands, the estimate's sample, and one frame written.

use super::{BAND_PIXELS, PIECE_PIXELS, STREAMED_PIXELS, Target, band_rows};
use crate::render::{Decoded, Engine, Held, Negative, Shared};
use oni_export::{Failure, Image, Strip};
use oni_graph::Image as Recipe;
use oni_pipeline::Request;
use oni_settings::PipelineSettings;
use std::collections::VecDeque;
use std::path::Path;
use std::thread::ScopedJoinHandle;

/// `RawDecode.linear(source)` at full resolution, the export's own decode.
pub fn full_decode(path: &Path, reading: crate::render::Reading) -> Result<Decoded, Failure> {
    crate::render::decode_full(path, reading).map_err(|_| Failure::Decode)
}

/// `Pipeline.apply` at full resolution and unproofed on an engine already held, with the masks and the
/// patches on disk alone, read back in bands of rows; the decode held in half floats, as the canvas holds it.
#[cfg(test)]
pub(crate) fn render_full(engine: &mut Engine, decoded: Decoded, settings: &PipelineSettings) -> Result<Image, Failure> {
    let l = decoded.linear;
    let source = engine.parts().0.upload_half(l.width as u32, l.height as u32, &l.pixels).map_err(|_| Failure::Render)?;
    drop(l.pixels);
    rendered(engine, (source, decoded.seed), settings)
}

/// `Pipeline.apply` at full resolution and unproofed, with the canvas's masks and every stroke's patch,
/// made first when not on disk, read back in bands of rows; the decode laid beside the engine, so
/// another frame renders meanwhile.
pub fn render_full_beside(engine: &Shared, decoded: Decoded, settings: &PipelineSettings) -> Result<Image, Failure> {
    render_held(engine, decoded.into(), settings)
}

/// `render_full_beside` of a decode held as its file gives it.
pub(super) fn render_held(engine: &Shared, held: Held, settings: &PipelineSettings) -> Result<Image, Failure> {
    let (source, seed) = (engine.upload_held(&held.frame).map_err(|_| Failure::Render)?, held.seed);
    drop(held);
    heal(engine, &source, settings)?;
    let mut engine = engine.lock().map_err(|_| Failure::Render)?;
    rendered(&mut engine, (source, seed), settings)
}

/// Bands compressed at once: a render ahead of them waits, or every band of the photo stands in floats.
const COMPRESSING: usize = 4;

/// The file's bytes from a decode laid on the GPU: one `oni_export::streamed_rows` admits is compressed band by band,
/// each on a thread of its own while the next renders, then joined; `read()` once the GPU is done with it.
pub fn file_beside(
    engine: &Shared,
    scan: (oni_graph::Source, [u32; 2]),
    settings: &PipelineSettings,
    export: &oni_export::Settings,
    metadata: &oni_export::ExifMetadata,
    read: impl FnOnce(),
) -> Result<Vec<u8>, Failure> {
    let (source, seed) = scan;
    heal(engine, &source, settings)?;
    let paper = &settings.paper_correction;
    std::thread::scope(|scope| {
        let mut held = engine.lock().map_err(|_| Failure::Render)?;
        let image = held.unproofed(&source, seed, settings, &Request::default()).map_err(|_| Failure::Render)?;
        let e = image.extent();
        let (w, h) = (e.w as usize, e.h as usize);
        let (graph, _) = held.parts();
        let Some(rows) = oni_export::streamed_rows(export, w, h, band_rows(w, STREAMED_PIXELS)) else {
            let full = read_back(graph, &image);
            drop((image, source));
            graph.purge();
            drop(held);
            read();
            return oni_export::file_bytes(full?, paper, export, metadata);
        };
        // What idles is the recipe's own plates' and earlier renders', of other sizes than a band's.
        graph.purge();
        let bands: Vec<oni_graph::Rect> = (0..h).step_by(rows).map(|top| oni_graph::Rect::new(e.x, e.y + top as i32, e.w, rows.min(h - top) as u32)).collect();
        let (mut strips, mut compressing, mut refused) = (Vec::new(), VecDeque::new(), None);
        let mut kept = |one: ScopedJoinHandle<Result<Strip, Failure>>| match one.join().unwrap_or(Err(Failure::Render)) {
            Ok(strip) => strips.push(strip),
            Err(e) => refused = refused.or(Some(e)),
        };
        let rendered = graph.render_bands(&image, &bands, PIECE_PIXELS, |k, pixels| {
            if compressing.len() == COMPRESSING {
                compressing.pop_front().map(&mut kept);
            }
            compressing.push_back(scope.spawn(move || {
                let band = Image { width: w, height: pixels.len() / (w * 4), pixels };
                oni_export::strip_bytes(band, rows, k == 0, paper, export, metadata)
            }));
            true
        });
        drop((image, source));
        graph.purge();
        drop(held);
        read();
        compressing.into_iter().for_each(kept);
        rendered.map_err(|_| Failure::Render)?;
        refused.map_or(Ok(()), Err)?;
        oni_export::streamed::joined(strips, (w, h), export, metadata)
    })
}

/// Every stroke of `settings` given its patch on `full`, the frame's whole decode: a render lays only
/// the patches on disk, and one that cannot be made fails the file rather than leave its speck.
pub fn heal(engine: &Shared, full: &oni_graph::Source, settings: &PipelineSettings) -> Result<(), Failure> {
    let Some(caches) = engine.lock().map_err(|_| Failure::Render)?.caches.clone() else { return Ok(()) };
    let (mut made, mut failed) = (0, None);
    crate::heal::ensure(
        engine,
        full,
        &caches,
        &mut Default::default(),
        || Some(settings.clone()),
        |one| match one {
            Ok(_) => made += 1,
            Err((_, e)) => failed = Some(e),
        },
    );
    if made > 0 {
        crate::timing::line(&format!("export: {made} dust patches generated"));
    }
    match failed {
        Some(e) => {
            crate::timing::line(&format!("export: a dust patch not generated: {e}"));
            Err(Failure::Dust)
        }
        None => Ok(()),
    }
}

/// `heal` for a render that reads a reduced decode, a contact sheet's: the frame decoded whole only
/// when one of its strokes has no patch on disk.
pub(crate) fn heal_ahead(engine: &Shared, target: &Target) -> Result<(), Failure> {
    let Some(caches) = engine.lock().map_err(|_| Failure::Render)?.caches.clone() else { return Ok(()) };
    if crate::heal::pending(&caches, &target.settings, &Default::default()).is_empty() {
        return Ok(());
    }
    let held = crate::render::held_full(&target.path, crate::render::Reading::of(&target.settings), &|| {}).map_err(|_| Failure::Decode)?;
    let full = engine.upload_held(&held.frame).map_err(|_| Failure::Render)?;
    drop(held);
    heal(engine, &full, &target.settings)
}

/// The full render of a decode laid on the GPU, with its photo's grain seed.
fn rendered(engine: &mut Engine, scan: (oni_graph::Source, [u32; 2]), settings: &PipelineSettings) -> Result<Image, Failure> {
    let (source, seed) = scan;
    let image = engine.unproofed(&source, seed, settings, &Request::default()).map_err(|_| Failure::Render)?;
    let (graph, _) = engine.parts();
    let out = read_back(graph, &image);
    drop(source);
    graph.purge();
    out
}

fn read_back(graph: &mut oni_graph::Graph, image: &Recipe) -> Result<Image, Failure> {
    let e = image.extent();
    let mut pixels = Vec::with_capacity(e.area() as usize * 4);
    let step = band_rows(e.w as usize, BAND_PIXELS) as u32;
    for top in (0..e.h).step_by(step as usize) {
        let band = oni_graph::Rect::new(e.x, e.y + top as i32, e.w, step.min(e.h - top));
        let rows = graph.render(image, band, None).map_err(|_| Failure::Render)?;
        pixels.extend(rows.into_iter().flatten());
    }
    Ok(Image { width: e.w as usize, height: e.h as usize, pixels })
}

/// A sheet laid on the GPU read back in bands of rows, then let go.
pub(crate) fn read_laid(engine: &mut Engine, sheet: oni_graph::Source) -> Result<Image, Failure> {
    let (graph, _) = engine.parts();
    let out = read_back(graph, &Recipe::new(&sheet));
    drop(sheet);
    graph.purge();
    out
}

/// The sample the estimate weighs: `Pipeline.apply` unproofed on the editor's reduced decode at `scale` of the full frame,
/// the file's, never past what that decode holds; no texture idles beside it, nor beside the photo laid whole after it.
pub fn sample(engine: &Shared, negative: &Negative, settings: &PipelineSettings, scale: f64) -> Option<Image> {
    let (w, _) = negative.size();
    let request = Request { scale: (scale * negative.full_width / f64::from(w.max(1))).min(1.0), full_width: Some(negative.full_width), ..Request::default() };
    let mut engine = engine.lock().ok()?;
    engine.purge();
    let image = engine.unproofed(&negative.preview, negative.seed, settings, &request).ok()?;
    let out = read_back(engine.parts().0, &image).ok();
    engine.purge();
    out
}
