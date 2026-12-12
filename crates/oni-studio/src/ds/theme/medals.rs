//! A medal's tokens: its metal by podium place, what is struck on it, and its bevel and ring.

use super::Colour;

/// A medal's metal by podium place, none, gold, silver and bronze: its deep, body and bright; what is struck on it in
/// `MEDAL_INK`, its figure at `MEDAL_FIGURE` of its side.
pub const MEDAL_RAMPS: [[u32; 3]; 4] = [
    [0x000000ff, 0x000000ff, 0x000000ff],
    [0x5c380dff, 0xdba640ff, 0xffe699ff],
    [0x3d4045ff, 0xb3b8bfff, 0xf7faffff],
    [0x451f0aff, 0xb36630ff, 0xffc285ff],
];
pub const MEDAL_INK: Colour = Colour::fixed(0x1a1206ff);
pub const MEDAL_SIZE: f32 = 16.0;
pub const MEDAL_FIGURE: f32 = 0.6;
/// A medal's bevel, its ring's inset and the ring's rule.
pub const MEDAL_BEVEL: f32 = 1.0;
pub const MEDAL_RING: f32 = 2.0;
pub const MEDAL_RULE: f32 = 1.0;
