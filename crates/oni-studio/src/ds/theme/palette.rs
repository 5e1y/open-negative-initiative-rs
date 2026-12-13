//! The palette, each name with its dark and its light value: the surfaces, the inks, the hand's veils, and what cannot
//! act.

use super::Colour;

pub const CANVAS: Colour = Colour::new(0x0d0d0dff, 0xebebebff);
pub const PANEL: Colour = Colour::new(0x1a1a1aff, 0xf5f5f5ff);
pub const KEYCAP: Colour = Colour::new(0x252525ff, 0xffffffff);
pub const TILE: Colour = Colour::new(0x0c0c0cff, 0xe0e0e0ff);
/// The tabs' pill: the canvas lifted toward white in dark, the keycap's white face in light.
pub const PILL: Colour = Colour::new(0x323232ff, 0xffffffff);
pub const SEPARATOR: Colour = Colour::new(0xffffff1a, 0x00000014);
pub const TRACK: Colour = Colour::new(0xffffff27, 0x0000001f);
pub const TEXT: Colour = Colour::new(0xffffffd8, 0x1b1b1bff);
pub const TEXT_SECONDARY: Colour = Colour::new(0xffffff8c, 0x000000a8);
/// The quietest words, white at 53 % and black at 57 %: AA's 4.5:1 on the panel, small type's edges included.
pub const TEXT_TERTIARY: Colour = Colour::new(0xffffff87, 0x00000091);
pub const SELECTED: Colour = Colour::new(0xffffffff, 0x1b1b1bff);
pub const ACCENT: Colour = Colour::new(0x0a84ffff, 0x007affff);
/// A field's selected text, behind it.
pub const SELECTION: Colour = Colour::new(0x0a84ff59, 0xb3d7ffff);
/// A warning's words: the system orange in dark, a burnt one in light for AA's 4.5:1 on the panel.
pub const WARNING: Colour = Colour::new(0xff9f0aff, 0xb05600ff);
/// The face of the step the rest of a view waits on, the second accent's orange, its legend dark in both.
pub const AWAITED: Colour = Colour::new(0xff9f0aff, 0xff9500ff);
pub const ON_AWAITED: Colour = Colour::fixed(0x000000d8);
/// A destructive key's glyph or word, AA's 4.5:1 on a key's face: a light red in dark, a deep one in light.
pub const DESTRUCTIVE: Colour = Colour::new(0xff6961ff, 0xc4262eff);
/// The hand's veil over a flat key, a step more pressed, and the lit face of a key that is on: lifted toward white in
/// dark, sunk toward the ink in light.
pub const HAND: Colour = Colour::new(0xffffff11, 0x0000000a);
pub const PRESSED: Colour = Colour::new(0xffffff26, 0x00000017);
/// The hand's veil over a raised keycap under the pointer, half a flat key's: its widened ring already says it.
pub const KEYCAP_HAND: Colour = Colour::new(0xffffff08, 0x00000005);
pub const ON_FACE: Colour = Colour::new(0x464646ff, 0xd6d6d6ff);
/// A flat button's quiet face, a shade off the panel.
pub const FLAT: Colour = Colour::new(0xffffff0a, 0xecececff);
/// A mini key's face: the keycap's grey in dark, a very light grey in light; on the canvas it keeps the keycap's.
pub const FACE: Colour = Colour::new(0x252525ff, 0xecececff);
/// A latching key's lamp once lit, and a switch's slot while on: the scanner's phosphor in dark, the lamp's green in
/// light, where a white light vanishes on a light face.
pub const LATCH: Colour = Colour::new(0xedededff, 0x34c759ff);
/// The panel's readout under the histogram and the Details loupe: the instruments' glass in dark, the canvas in light.
pub const READOUT: Colour = Colour::new(0x0d0d0dff, 0xebebebff);
/// The instruments' glass, dark in both appearances so its inks stay light: the LCD, the measure's screens, a lamp.
pub const SCREEN: Colour = Colour::fixed(0x0d0d0dff);
/// The veil a sheet lays over the window, lighter on the light ground; the photo's own dim stays `SCRIM`.
pub const SHEET_SCRIM: Colour = Colour::new(0x0000008c, 0x00000047);
/// What cannot act keeps its face and fades its ink; a tab not taken fades less, a step less in light.
pub const DISABLED: f32 = 0.36;
pub const IDLE: (f32, f32) = (0.62, 0.69);
/// A block the photo's awaited step holds back: shown, out of reach.
pub const LOCKED: f32 = 0.35;
