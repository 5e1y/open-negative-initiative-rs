//! Crop, a pane opened from its key in the bar: the frame on the photo shown whole, its ratios, Straighten's dial, the
//! turns and mirrors, and the measuring window; Done keeps them, Cancel puts back the framing it opened on.

pub mod board;
pub mod choices;
pub mod dial;
pub mod frame;
pub mod window;

use crate::studio::Studio;
use gpui::{Context, Div, div, prelude::*};
use oni_params::Tab;

/// Crop on the open photo.
#[derive(Default)]
pub struct Crop {
    /// The measuring window's frame on the photo in place of the crop's.
    pub window: bool,
    /// The measuring window Copy Window took, for Paste Window.
    pub copied_window: Option<oni_settings::cg::Rect>,
    /// Where the hand took Straighten's dial and the angle it held then.
    pub dial: Option<(gpui::Pixels, f32)>,
    /// The ratio and its way up the hand last chose, and the photo it chose them on.
    pub remembered: Option<(oni_settings::geometry::Framing, String)>,
}

impl Studio {
    /// The pane: Copy and Paste Crop over the size kept, Aspect Ratio, the parameters' blocks (Straighten), Rotate &
    /// Mirror and the measuring window.
    pub fn crop_pane(&self, cx: &Context<Self>) -> Div {
        let params = oni_params::blocks(Tab::Crop).into_iter().filter_map(|b| self.block(Tab::Crop, b, cx));
        let blocks = [self.crop_board(cx).into_any_element(), self.ratio_block(cx)].into_iter().chain(params).chain([self.turns_block(cx), self.window_block(cx)]);
        div().flex().flex_col().children(crate::editor::panel::ruled(blocks))
    }
}
