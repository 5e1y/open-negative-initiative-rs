//! The canvas's render loop: asking a render, landing it, the full-resolution region, zoom, compare.

use super::*;

mod asking;
mod navigation;
mod landing;
mod compare;
mod gamut;
mod pace;
mod plots;
mod placeholder;
mod resizing;
pub(in crate::app) use asking::Healing;
pub use landing::{before_frame, renders_waiting};
pub(in crate::app) use landing::landed;
pub(in crate::app) use resizing::resizing;

/// What the canvas asked of the open frame and was given: each frame opened has its own, and Edit
/// Together closing resets it, so nothing of one frame's renders stands under the next.
#[derive(Default)]
pub(in crate::app) struct Requests {
    pub rendered: u64,
    pub requested: u64,
    /// The levels' and manual curves' input distributions last read, and the focus each was drawn with.
    pub inputs: Option<render::InputHistograms>,
    pub inputs_drawn: Option<(Option<usize>, Option<usize>)>,
    /// What the last render request showed, so a navigation alone asks again, and whether it measured zones.
    pub requested_view: Option<(Viewport, (f64, f64), bool, bool, bool, bool, bool)>,
    /// The settings the last render was asked with, so a crop moved while framing renders nothing.
    pub requested_live: Option<oni_settings::PipelineSettings>,
    /// Runs from the hand's last move of the view for `SETTLE`: the view renders lighter while it runs.
    pub hand: slint::Timer,
    /// The picture's histogram last counted, and the output and saturation plots on screen at the last
    /// ask: a render with neither counts nothing.
    pub histogram: Option<oni_measure::histogram::Histogram>,
    pub plots: [bool; 2],
    /// The levels' and the curves' plots on screen at the last ask, whose distributions alone are read.
    pub input_plots: [bool; 2],
    /// The picture the histogram counts next and the count in flight.
    pub count: super::canvas_gpu::Counting,
}

/// Compare Before/After: the split, a fraction of the canvas's width, none while off.
#[derive(Default)]
pub(in crate::app) struct Compare {
    pub split: Option<f32>,
}

