//! The scalar references, each written beside its kernel under `kernel/`, gathered here by name.

pub use crate::kernel::affine::affine;
pub use crate::kernel::color_matrix::color_matrix;
pub use crate::kernel::compositing::blend_with_mask;
pub use crate::kernel::curves::curves;
pub use crate::kernel::detail::{detail_rows, detail};
pub use crate::kernel::exposure_adjust::exposure_adjust;
pub use crate::kernel::reciprocal::reciprocal;
pub use crate::kernel::flat_field::flat_field;
pub use crate::kernel::gaussian::gaussian;
pub use crate::kernel::grain::{grain, grain_field, grain_on};
pub use crate::kernel::halation::{halation, halation_laid, halation_tail};
pub use crate::kernel::grid::Grid;
pub use crate::kernel::finish::finish;
pub use crate::kernel::inversion::inversion;
pub use crate::kernel::negative::negative;
pub use crate::kernel::orient::orient;
pub use crate::kernel::output_clip::{output_clip, output_ended};
pub use crate::kernel::paper::paper;
pub use crate::kernel::saturation_curve::saturation_curve;
pub use crate::kernel::shoulder::shoulder;
pub use crate::kernel::stage47::{stage47, windowed};
pub use crate::kernel::stroke_mask::stroke_mask;
pub use crate::kernel::texture::{texture_moments, texture_coeff, texture};
pub use crate::kernel::vignette::vignette;
pub use crate::kernel::neutral_negative::{neutral_dyes, neutral_negative, screen_code};
pub use crate::kernel::virtual_negative::{virtual_development, virtual_dyes, virtual_exposure, virtual_negative};
pub use crate::kernel::warp::warp;
