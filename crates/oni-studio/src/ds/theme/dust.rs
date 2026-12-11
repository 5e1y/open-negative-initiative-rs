//! De-dust's tokens: a correction's tile of the dust it covers in the pane, and its mark on the canvas.

/// A tile's least side, and the band under it holding the correction's number and its key.
pub const DUST_ORIGINAL: f32 = 56.0;
pub const DUST_UNDER: f32 = 26.0;
/// A correction's number off its ring's top right, on a dark ground that reads over any light.
pub const MARK_BADGE: u32 = 0x00000099;
/// A tile's corners, a well's.
pub const DUST_RADIUS: f32 = 4.0;
/// The dashes and gaps of the line from a correction to where its patch was copied from.
pub const SOURCE_DASH: f32 = 4.0;
