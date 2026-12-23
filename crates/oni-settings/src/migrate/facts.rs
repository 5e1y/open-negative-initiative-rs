//! What a migration may ask of the original, each answer sought only when a step needs it.

use super::{M3, Refusal};
use crate::geometry::Size;
use crate::settings::PipelineSettings;
use crate::sidecar::ExifMetadata;

/// What the file beside a sidecar says, asked only when a step needs it: asking reads the original.
pub struct Facts<'a> {
    /// Whether the file decodes through the RAW engine's mosaic, which only formats under 15 ask.
    pub mosaic: Mosaic<'a>,
    /// The retired camera matrix of the original's decode, `Ok(None)` for a camera without one.
    pub matrix: &'a dyn Fn() -> Result<Option<M3>, Refusal>,
    /// The matrix the original's own channels, each balanced, are carried into the working space through, its rows summing
    /// to one; `Ok(None)` for a file no mosaic decodes.
    pub decode: &'a dyn Fn() -> Result<Option<M3>, Refusal>,
    /// The whole decode's size for these settings.
    pub scan: &'a dyn Fn(&PipelineSettings) -> Result<Size, Refusal>,
    /// The scan's own EXIF facts as an export reads them, `None` when the original cannot say now.
    pub exif: &'a dyn Fn() -> Option<ExifMetadata>,
}

/// How a file decodes: known by the caller, or asked of the original when a step needs it.
#[derive(Clone, Copy)]
pub enum Mosaic<'a> {
    Known(bool),
    Asked(&'a dyn Fn() -> Result<bool, Refusal>),
}

impl Mosaic<'_> {
    pub fn get(&self) -> Result<bool, Refusal> {
        match self {
            Mosaic::Known(m) => Ok(*m),
            Mosaic::Asked(ask) => ask(),
        }
    }
}

impl Facts<'static> {
    /// A file that answers nothing beyond how it decodes: a camera's former matrix stays unknown.
    pub fn bare(mosaic: bool) -> Facts<'static> {
        Facts { mosaic: Mosaic::Known(mosaic), matrix: &|| Err(Refusal::MatrixUnknown), decode: &|| Err(Refusal::CameraUnknown), scan: &|_| Err(Refusal::ScanUnknown), exif: &|| None }
    }
}
