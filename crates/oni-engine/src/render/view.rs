//! What the canvas asks: the view, and where the picture lands.

use super::*;

/// What the canvas shows: the viewport over its drawable surface, and the frame's full-resolution
/// pixels once built, which a zoom past the preview's ratio reads instead of a stretched preview.
#[derive(Clone)]
pub struct View {
    pub viewport: crate::viewport::Viewport,
    /// The canvas, in drawable pixels.
    pub size: (f64, f64),
    pub full: Option<Source>,
    /// A hand is moving the view: it is rendered lighter, the sharp render following once it stops.
    pub coarse: bool,
    /// A hand is moving a control: the visible part alone is rendered, the region a pan keeps left as it stood.
    pub edit: bool,
}

/// Where a render sits on the canvas, in drawable pixels, and what it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The displayed image's size in full-resolution pixels, which the viewport reasons on.
    pub full: (f64, f64),
    /// The render holds the whole image, so its histogram is the picture's.
    pub whole: bool,
    pub at_full_resolution: bool,
}
