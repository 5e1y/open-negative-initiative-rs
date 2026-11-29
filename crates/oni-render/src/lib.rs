//! The render core: each GPU kernel beside the scalar reference that judges it.

pub mod cpu;
mod kernel;
mod prelude;
pub mod wgsl;

pub use kernel::affine::Affine;
pub use kernel::warp::Warp;
pub use kernel::color_cube::ColorCube;
pub use kernel::projection::Projection;
pub use kernel::color_matrix::ColorMatrix;
pub use kernel::curves::{LUT_SIZE, Curves};
pub use kernel::detail::{Detail, BLUR_FLOOR, detail_reach};
pub use kernel::dye_amounts::{DYE_DAMPING, DYE_FLOOR, DYE_HIGH, DYE_LOW, DYE_STEPS, DyeAmounts};
pub use kernel::exposure_adjust::ExposureAdjust;
pub use kernel::reciprocal::Reciprocal;
pub use kernel::finish::{COMPRESSION_THRESHOLD, COMPRESSION_WIDTH, Finish, compressed, compressed_light};
pub use kernel::output_clip::Ends;
pub use kernel::flat_field::FlatField;
pub use kernel::gaussian::Gaussian;
pub use kernel::grain::{GRAIN_CELLS, GRAIN_CLOUD, GRAIN_STEP, Grain, GrainedNegative};
pub use kernel::halation::{HALATION_COLOUR, HALATION_TAIL, Halation};
pub use kernel::held_black::HeldBlack;
pub use kernel::negative::{LIGHTNESS_HIGH, LIGHTNESS_LOW, LIGHTNESS_NODES, NEGATIVE_CURVE_NODES, NEGATIVE_STEPS, Development, Negative};
pub use kernel::neutral_negative::{NEUTRAL_NODES, NeutralNegative};
pub use kernel::orient::Orient;
pub use kernel::paper::{PAPER_CURVE_NODES, Paper, fade, lifted, share, viewed};
pub use kernel::saturation_curve::SaturationCurve;
pub use kernel::shoulder::{Bend, SHOULDER_END, SHOULDER_LEFT, SHOULDER_LOWERING, SHOULDER_RIGHT, Shoulder, shouldered};
pub use kernel::scanner::{ScannerDensity, ScannerOutput, ScannerEncode};
pub use kernel::spectrogram::Spectrogram;
pub use kernel::stage47::{Packed, Shown, Stage47};
pub use kernel::stroke_mask::StrokeMask;
pub use kernel::texture::{TextureCoeff, Texture};
pub use kernel::vignette::{VIGNETTE_MIDPOINT, Vignette};
pub use kernel::virtual_negative::VirtualNegative;
pub use prelude::{LUMA, uniform};

/// An image as Core Image holds one: rows top first, `origin` its extent's lower-left corner in
/// Core Image's frame, whose y runs up. Kernels that read coordinates read them in that frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub origin: [f32; 2],
    pub pixels: Vec<[f32; 4]>,
}

impl Image {
    /// An image at the origin; panics when `pixels` does not hold `width * height`.
    pub fn new(width: usize, height: usize, pixels: Vec<[f32; 4]>) -> Self {
        assert_eq!(pixels.len(), width * height, "{width}x{height} needs {} pixels", width * height);
        Self { width, height, origin: [0.0; 2], pixels }
    }

    pub fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.pixels[y * self.width + x]
    }

    /// Core Image's coordinate of the centre of pixel (`x`, `y`).
    pub fn ci_coord(&self, x: usize, y: usize) -> [f32; 2] {
        [self.origin[0] + x as f32 + 0.5, self.origin[1] + (self.height - 1 - y) as f32 + 0.5]
    }

    /// The same shape around other pixels.
    pub fn with_pixels(&self, pixels: Vec<[f32; 4]>) -> Self {
        Self { pixels, ..self.clone_shape() }
    }

    fn clone_shape(&self) -> Self {
        Self { width: self.width, height: self.height, origin: self.origin, pixels: Vec::new() }
    }
}
