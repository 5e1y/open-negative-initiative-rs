//! The overlay scroller over a scrolled surface's edge: its knob, the strip that takes the pointer, and its timing.

use super::Colour;

use std::time::Duration;

/// The knob's thickness at rest and widened under the hand, its inset from the edge, and its shortest length.
pub const SCROLL_KNOB: f32 = 6.0;
pub const SCROLL_KNOB_WIDE: f32 = 10.0;
pub const SCROLL_INSET: f32 = 3.0;
pub const SCROLL_KNOB_MIN: f32 = 24.0;
/// The edge strip taking the pointer, what a page by its track keeps of the one before, and the overflow it ignores.
pub const SCROLL_REACH: f32 = 17.0;
pub const SCROLL_PAGE_KEEP: f32 = 10.0;
pub const SCROLL_SLACK: f32 = 1.0;
/// The knob's ink, white over the dark appearance's surfaces and black over the light one's.
pub const SCROLL_INK: Colour = Colour::new(0xffffff77, 0x00000077);
/// How long the knob stays lit after a scroll, and how long it takes to fade or widen.
pub const SCROLL_LINGER: Duration = Duration::from_millis(800);
pub const SCROLL_FADE: Duration = Duration::from_millis(250);
/// A press held on the track pages again after the first wait, then at each repeat.
pub const SCROLL_REPEAT_DELAY: Duration = Duration::from_millis(400);
pub const SCROLL_REPEAT: Duration = Duration::from_millis(75);
