//! The presets: a card of the deck and its tab, the lift a card rises by under the hand, the "+" card's mark, the
//! hint's dark ground over the photo, and a tint's swatch in a form.

use super::Colour;

/// A card, a 35 mm frame wide enough for a name on one line.
pub const PRESET_CARD: (f32, f32) = (96.0, 64.0);
/// The tab the deck opens from, a target as tall as the canvas's inset under it.
pub const PRESET_PEEK: f32 = 24.0;
pub const PRESET_LIFT: f32 = 6.0;
pub const PRESET_MARK: f32 = 22.0;
/// The hint over the photo: its dark ground and its inset.
pub const PRESET_HINT: Colour = Colour::fixed(0x00000099);
pub const PRESET_HINT_PAD: f32 = 6.0;
pub const PRESET_SWATCH: f32 = 26.0;
