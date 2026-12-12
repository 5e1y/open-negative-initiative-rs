//! What the canvas lays round and over the photo: its card, the tools' rings, the frame and the guides, the crop's
//! handles, Straighten's dial, and the contact sheet's inks.

use super::Colour;

/// The photo's room inside its card, and the status line under it.
pub const CARD_PAD: f32 = 40.0;
pub const STATUS_HEIGHT: f32 = 18.0;
/// Each canvas tool's ring round the card while it is held, in its keys' order; a ring's stroke, and the tab joining
/// it to its key, a step darker in light for 3:1 on the canvas and the bar; the Film Base pick's beside them.
pub const SHEET: Colour = Colour::new(0xe8873aff, 0xc7690eff);
pub const CROP: Colour = Colour::new(0x3fae96ff, 0x17937cff);
pub const DUST: Colour = Colour::new(0x9d7ff0ff, 0x8e6fdfff);
pub const COMPARE: Colour = Colour::new(0xec6fa8ff, 0xd15791ff);
pub const BASE: Colour = Colour::new(0xff9f0aff, 0xc76c00ff);
pub const RING: f32 = 1.0;
pub const RING_TAB: f32 = 5.0;
/// The photo's own dim, laid where a finder reads none of it.
pub const SCRIM: Colour = Colour::fixed(0x0000008c);
/// A frame's line round the photo.
pub const FRAME: Colour = Colour::fixed(0xffffffd0);
/// A guide over a photo, the crop's thirds and its handles, each on a dark edge so it reads over any light.
pub const GUIDE: Colour = Colour::fixed(0xffffffe6);
pub const CONTRAST_EDGE: Colour = Colour::fixed(0x0000008c);
pub const CONTRAST_IDLE: Colour = Colour::fixed(0x0000004d);
pub const GUIDE_LINE: f32 = 1.0;
/// Compare's split: the band a press takes it in, and how far each side's name stands from its line.
pub const SPLIT_GRAB: f32 = 24.0;
pub const SPLIT_LABEL_INSET: f32 = 34.0;
/// A crop's handles: a corner's bracket, an edge's bar, their stroke and its dark halo.
pub const CROP_CORNER: f32 = 22.0;
pub const CROP_EDGE: f32 = 44.0;
pub const CROP_STROKE: f32 = 3.0;
pub const CROP_HALO: f32 = 2.0;
/// A frame's veiled outside, the measuring window's ink, the crop size badge's margin and rise, the key hint's top.
pub const CROP_SCRIM: Colour = Colour::fixed(0x0000008c);
pub const WINDOW_INK: Colour = Colour::fixed(0x1abc9cff);
pub const BADGE_MARGIN: f32 = 32.0;
pub const BADGE_RISE: f32 = 16.0;
pub const KEYS_HINT_TOP: f32 = 48.0;
/// Straighten's dial, black metal in either appearance so its scale keeps its light inks: where the ring faces the eye,
/// where it turns away, the index and a mark held, and a mark at rest.
pub const DIAL_FACE: Colour = Colour::fixed(0x3c3c3eff);
pub const DIAL_EDGE: Colour = Colour::fixed(0x0b0b0cff);
pub const DIAL_PRIMARY: Colour = Colour::fixed(0xffffffd8);
pub const DIAL_INK: Colour = Colour::fixed(0xffffff8c);
/// The De-dust brush along a stroke under way.
pub const BRUSH_FILL: Colour = Colour::fixed(0xffffff40);
/// A contact sheet's inks, as its file prints them in either appearance: its ground, its numbers in bold, its logo.
pub const SHEET_INKS: [u32; 3] = [0x000000ff, 0xcba372ff, 0xffffffff];
pub const SHEET_NUMBER_WEIGHT: f32 = 700.0;
