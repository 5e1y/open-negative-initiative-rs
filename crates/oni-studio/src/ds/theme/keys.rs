//! A key's tokens: the keycap's relief and how the hand sinks it, the keys' heights, and their legends' room.

/// A keycap's socket line round its face.
pub const SOCKET: u32 = 0x070707ff;
/// A keycap lit from above: its top wall, its dished face from top to foot and its other walls, each a share of
/// the cap's colour; the walls take the face in by their widths, past a ring of the socket.
pub const KEY_TOP_WALL: f32 = 1.27;
pub const KEY_FACE: (f32, f32) = (0.89, 1.11);
pub const KEY_WALLS: f32 = 0.77;
pub const KEY_RING: f32 = 1.0;
pub const KEY_WALL: f32 = 3.0;
pub const KEY_FOOT: f32 = 4.0;
pub const KEY_RADIUS: f32 = 8.0;
/// A keycap's height with no glyph, and how far the hand sinks it: a quarter under the pointer, the whole way pressed,
/// its face then `KEY_TRAVEL` lower and shrunk toward `KEY_PRESSED` of its size.
pub const CAP_HEIGHT: f32 = 40.0;
pub const KEY_HOVER_DEPTH: f32 = 0.25;
pub const KEY_TRAVEL: f32 = 1.0;
pub const KEY_PRESSED: f32 = 0.95;
/// A small keycap's walls, a slider's knob and its `−` and `+`: its lit top and its foot.
pub const SMALL_WALL: f32 = 2.0;
pub const SMALL_FOOT: f32 = 3.0;
/// A keycap's legend from its edges: a word alone, and a word under its glyph in the bar.
pub const CAP_PAD: f32 = 16.0;
pub const BAR_CAP_PAD: f32 = 12.0;
/// A key's height: within a line of words, regular, and on a brand screen.
pub const KEY_SMALL: f32 = 22.0;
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
