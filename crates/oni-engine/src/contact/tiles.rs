//! A frame decoded into a tile's source.

use super::*;

/// A frame decoded at half size, reduced so its crop spans a tile and laid on the GPU, unless the group
/// `id` was left meanwhile; a RAW's half decode is the editor's, kept on disk, which the balance's copy reads.
pub fn tile_source(engine: &Shared, path: &str, id: &Asked) -> Result<Arc<Negative>, String> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).map_err(|e| e.to_string())?.settings;
    tile_decoded(engine, path, &settings, || id.current()).map(Arc::new)
}

/// A frame on `settings` decoded at half size and reduced so its crop spans a tile, laid on the GPU
/// while `wanted` still holds once the decode is done.
pub fn tile_decoded(engine: &Shared, path: &str, settings: &PipelineSettings, wanted: impl Fn() -> bool) -> Result<Negative, String> {
    let mut decoded = render::decode_for(Path::new(path), render::Reading::of(settings), oni_decode::HALF)?;
    if !wanted() {
        return Err(String::new());
    }
    let side = source_side(settings, (decoded.linear.width, decoded.linear.height));
    decoded.linear = reduced(decoded.linear, side);
    engine.prepare(decoded)
}

/// The frame's settings as its sidecar holds them: whether it reads as a slide, the key its kept
/// preview is found by, and its crop.
pub fn settings_of(path: &str) -> Option<PipelineSettings> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    oni_settings::sidecar::read(Path::new(path), mosaic).ok().map(|l| l.settings)
}
