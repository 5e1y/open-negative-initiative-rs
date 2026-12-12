//! Prepare the Roll's tokens: the stock's card, the window step's card, and the measure's screens.

use super::Colour;

/// A stock's canister on its card, square.
pub const STOCK_CANISTER: f32 = 32.0;
/// The most frames the window step's rail ticks one by one.
pub const FRAME_TICKS: usize = 40;
/// The measure's bank of screens: never wider than this, its screens apart and their content inset.
pub const CRT_BANK: f32 = 720.0;
pub const CRT_GAP: f32 = super::SPACE_SM;
/// The negative's screen takes this share of the bank's width, 3:2 as a 35 mm frame; the roll's screen half its height.
pub const NEGATIVE_SHARE: f32 = 0.6;
pub const NEGATIVE_RATIO: f32 = 2.0 / 3.0;
pub const ROLL_SHARE: f32 = 0.5;
/// A line on the glass, and its scanlines: black at 35 % every 3 points.
pub const CRT_LABEL_SIZE: f32 = 12.0;
pub const SCANLINE_PITCH: f32 = 3.0;
pub const SCANLINE: Colour = Colour::fixed(0x00000059);
/// A histogram in phosphor: the area under its edge, the frames before fading from this, the roll's ends and what lies
/// past them dimmed; its edge's core and its far and near halos, width and strength.
pub const CRT_AREA: f32 = 0.14;
pub const CRT_ECHO: f32 = 0.3;
pub const CRT_END: f32 = 0.85;
pub const CRT_CLIPPED: f32 = 0.5;
pub const CRT_TRACE: f32 = 2.0;
pub const CRT_GLOW: [(f32, f32); 2] = [(10.0, 0.08), (4.0, 0.24)];
/// The frames before, kept as the phosphor's fading afterglow behind the one drawn.
pub const CRT_TRAIL: usize = 3;
