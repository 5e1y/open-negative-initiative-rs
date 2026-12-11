//! The palette in the dark appearance's values: the surfaces, the inks, the hand's veils, and what cannot act.

pub const CANVAS: u32 = 0x0d0d0dff;
pub const PANEL: u32 = 0x1a1a1aff;
pub const KEYCAP: u32 = 0x252525ff;
pub const TILE: u32 = 0x0c0c0cff;
pub const PILL: u32 = 0x323232ff;
pub const SEPARATOR: u32 = 0xffffff1a;
pub const TRACK: u32 = 0xffffff27;
pub const TEXT: u32 = 0xffffffd8;
pub const TEXT_SECONDARY: u32 = 0xffffff8c;
/// The quietest words, white at 53 %: AA's 4.5:1 on the panel, small type's edges included.
pub const TEXT_TERTIARY: u32 = 0xffffff87;
pub const SELECTED: u32 = 0xffffffff;
pub const ACCENT: u32 = 0x0a84ffff;
/// A field's selected text, behind it.
pub const SELECTION: u32 = 0x0a84ff59;
pub const WARNING: u32 = 0xff9f0aff;
/// The face of the step the rest of a view waits on, the warning's orange, its legend dark.
pub const AWAITED: u32 = WARNING;
pub const ON_AWAITED: u32 = 0x000000d8;
pub const DESTRUCTIVE: u32 = 0xff6961ff;
/// The hand's veil over a flat key, a step more pressed, and the lit face of a key that is on.
pub const HAND: u32 = 0xffffff11;
pub const PRESSED: u32 = 0xffffff26;
pub const ON_FACE: u32 = 0x464646ff;
/// A flat button's quiet face, a shade off the panel.
pub const FLAT: u32 = 0xffffff0a;
/// What cannot act keeps its face and fades its ink; a tab not taken fades less.
pub const DISABLED: f32 = 0.36;
pub const IDLE: f32 = 0.62;
/// A block the photo's awaited step holds back: shown, out of reach.
pub const LOCKED: f32 = 0.35;
