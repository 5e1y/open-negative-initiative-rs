//! The Lens DB's mark where it stands, the offer's pair, and the Kit's search sheet with its cards.

/// The mark's aperture beside its name: at rest, then facing the column's title, a step larger than the sheet's.
pub const TLDB_MARK: f32 = 18.0;
pub const TLDB_MARK_HEAD: f32 = 19.0;
/// The offer's ONI × The Lens DB: both marks at one height, its name larger, ONI's logo over a large light ×.
pub const TLDB_PAIR: f32 = 28.0;
pub const TLDB_PAIR_WORD: f32 = 16.0;
pub const TLDB_PAIR_LOGO: f32 = 40.0;
pub const TLDB_TIMES: f32 = 22.0;
/// The offer's sides, wider than a section's, so its few lines keep a narrower measure.
pub const KIT_OFFER_INSET: f32 = 32.0;
/// The check before each of the offer's promises.
pub const KIT_BULLET: f32 = 12.0;
/// The search's side of the gear sheet, the Kit's column beside it, and its cards a row.
pub const KIT_SHEET: (f32, f32) = (660.0, 620.0);
pub const KIT_COLUMNS: usize = 2;
