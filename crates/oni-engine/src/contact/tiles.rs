//! A frame decoded into a tile's source.

use super::*;

/// A frame on `settings` decoded at half size and reduced so its crop spans a tile, laid on the GPU
/// while `wanted` still holds once the decode is done.
pub(crate) fn tile_decoded(engine: &Shared, path: &str, settings: &PipelineSettings, wanted: impl Fn() -> bool) -> Result<Negative, String> {
    let mut decoded = render::decode_for(Path::new(path), render::Reading::of(settings), oni_decode::HALF)?;
    if !wanted() {
        return Err(String::new());
    }
    let side = source_side(settings, (decoded.linear.width, decoded.linear.height));
    decoded.linear = reduced(decoded.linear, side);
    engine.prepare(decoded)
}
