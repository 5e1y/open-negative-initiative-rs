//! The enlarger at its rest on a negative Lighting has moved (`crate::negative`): the print's pick, the bare film as
//! Lighting develops it, laid on pure black and the window's white on pure white.

use super::printing::{luma, shares_of};
use super::*;
use oni_render::{Paper, Stage47};
use oni_settings::PipelineSettings;

/// `p`'s print of `pick` and the light `white` laid on pure black and pure white.
pub fn laid(p: &Paper, pick: V3, white: V3) -> Paper {
    let white = if p.luma { [luma(white); 3] } else { white };
    Paper { pick: p.printed(pick), white, ..*p }
}

/// `at_rest`, the enlarger's light at its time through the paper's `filtration`, its pick the bare film as Lighting
/// develops it, read through the window as every pixel is, so it prints where the rest prints it whatever Lighting moves.
pub(super) fn lit(at_rest: &Paper, white: V3, s: &PipelineSettings, k: &Stage47, filtration: Option<V3>) -> Printing {
    let pick = shares_of(s, k, k.negative.as_ref().map_or([0.0; 3], |n| n.redeveloped([0.0; 3])));
    Printing { paper: laid(at_rest, pick, white), filtration }
}
