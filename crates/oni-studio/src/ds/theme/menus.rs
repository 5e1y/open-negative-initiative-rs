//! A menu's tokens: its panel, its lines and the pickers that drop it.

/// A menu: its least width, a line lit under the hand or the arrows, a line over its note, the check, glyph and
/// chevron a line or a picker wears.
pub const MENU_WIDTH: f32 = 180.0;
pub const MENU_LIT: super::Colour = super::PRESSED;
pub const MENU_NOTED: f32 = 40.0;
pub const MENU_CHECK: f32 = 10.0;
pub const MENU_GLYPH: f32 = 14.0;
pub const MENU_CHEVRON: f32 = 11.0;
/// The tallest a menu stands before the window's size is known, a longer list scrolling inside it.
pub const MENU_TALLEST: f32 = 420.0;
