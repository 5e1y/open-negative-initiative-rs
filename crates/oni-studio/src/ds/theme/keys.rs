//! A key's tokens: the keycap's relief and how the hand sinks it, the keys' heights, and their legends' room.

use super::Colour;

/// A keycap's socket line round its face: black on the dark ground, a light shade on the light one.
pub const SOCKET: Colour = Colour::new(0x070707ff, 0x00000026);
/// The light a keycap is shaded by: its azimuth and elevation in degrees, and the ambient on the dark ground and on the
/// light one, where a white cap's walls shade softly.
pub const KEY_LIGHT: (f32, f32) = (100.0, 40.0);
pub const KEY_AMBIENT: (f32, f32) = (0.18, 0.45);
/// A keycap's walls leaning out by their runs (top, foot, sides) over its rise, its foot lit half way to its face, and
/// its face dished this deep, a small cap's 0.525 of the large one's 3.
pub const KEY_RUNS: (f32, f32, f32) = (8.0, 12.0, 8.0);
pub const KEY_RISE: f32 = 6.0;
pub const KEY_FOOT_LIFT: f32 = 0.5;
pub const KEY_DISH: f32 = 1.575;
/// A keycap's cast shadow on the light ground at a key's scale, its opacity, drop and blur, a press flattening it; none
/// on the dark ground, where it vanishes.
pub const KEY_SHADOW: (f32, f32, f32) = (0.1, 2.0, 4.0);
pub const KEY_RING: f32 = 1.0;
pub const KEY_WALL: f32 = 3.0;
pub const KEY_FOOT: f32 = 4.0;
pub const KEY_RADIUS: f32 = 8.0;
/// A keycap's height with no glyph, and how far the hand sinks it: a quarter under the pointer, its socket's ring then
/// `KEY_HOVER_INSET` wider; the whole way pressed, `KEY_PRESS_INSET` wider and its face `KEY_TRAVEL` lower.
pub const CAP_HEIGHT: f32 = 40.0;
pub const KEY_HOVER_DEPTH: f32 = 0.25;
pub const KEY_TRAVEL: f32 = 1.0;
/// The same points on every side, so a wide cap sinks as a square one does, never by a share of its size.
pub const KEY_HOVER_INSET: f32 = 1.0;
pub const KEY_PRESS_INSET: f32 = 2.0;
/// A small keycap's walls, a slider's knob and its `−` and `+`: its lit top and its foot.
pub const SMALL_WALL: f32 = 2.0;
pub const SMALL_FOOT: f32 = 3.0;
/// A keycap's legend from its edges: a word alone, and a word under its glyph in the bar.
pub const CAP_PAD: f32 = 16.0;
pub const BAR_CAP_PAD: f32 = 12.0;
/// A key's height: regular, and on a brand screen.
pub const KEY: f32 = 28.0;
pub const KEY_LARGE: f32 = 32.0;
/// A mini key: a row's, a block head's or the canvas's.
pub const MINI_KEY: f32 = 24.0;
/// A key of the history column, square on no face, and its tag's corner; the column holds one between its insets past
/// its rule.
pub const STEP_KEY: f32 = 32.0;
pub const TAG_RADIUS: f32 = 4.0;
pub const HISTORY_WIDTH: f32 = super::RULE + STEP_KEY + 2.0 * super::SPACE_SM;
/// The cross on a tag's corner that removes what it names: its disc and its glyph.
pub const CROSS_DISC: f32 = 16.0;
pub const CROSS_GLYPH: f32 = 8.0;
/// The ring round the control holding the keyboard: its stroke, and how far out from the control's edge it reaches,
/// a gap of `SPACE_XXS` inside it.
pub const FOCUS_WIDTH: f32 = 2.0;
pub const FOCUS_REACH: f32 = super::SPACE_XXS + FOCUS_WIDTH;
/// A field's edge while it holds the keyboard, inside the ring.
pub const FIELD_RIM: Colour = Colour::new(0xffffff66, 0x00000066);
