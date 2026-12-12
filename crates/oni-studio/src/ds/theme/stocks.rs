//! A stock's tokens: its canister on its card, a menu's line and how many a dropped menu shows at least,
//! and the sheet of every stock.

/// A stock's canister on its card, at a kit piece's side so its name keeps the card's room.
pub const STOCK_HERO: f32 = 32.0;
/// A menu's line, a canister's slot and its margins, and the lines a menu dropped shows at least.
pub const STOCK_LINE: f32 = 30.0;
pub const STOCK_LINES: f32 = 6.0;
/// The sheet of every stock, a kit sheet beside a panel's width, and its cards a row.
pub const STOCK_SHEET: (f32, f32) = (1000.0, 620.0);
pub const STOCK_COLUMNS: usize = 3;
