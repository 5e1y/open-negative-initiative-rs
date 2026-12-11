//! What the canvas lays round and over the photo: its card, the tools' rings, the frame and the guides, the crop's
//! handles, Straighten's dial, and the contact sheet's inks.

/// The photo's room inside its card, and the status line under it.
pub const CARD_PAD: f32 = 40.0;
pub const STATUS_HEIGHT: f32 = 18.0;
/// Each canvas tool's ring round the card while it is held, in its keys' order; a ring's stroke, and the tab joining
/// it to its key.
pub const SHEET: u32 = 0xe8873aff;
pub const CROP: u32 = 0x3fae96ff;
pub const DUST: u32 = 0x9d7ff0ff;
pub const COMPARE: u32 = 0xec6fa8ff;
pub const RING: f32 = 1.0;
pub const RING_TAB: f32 = 5.0;
/// The photo's own dim, laid where a finder reads none of it.
pub const SCRIM: u32 = 0x0000008c;
/// A frame's line round the photo.
pub const FRAME: u32 = 0xffffffd0;
/// A guide over a photo, the crop's thirds and its handles, each on a dark edge so it reads over any light.
pub const GUIDE: u32 = 0xffffffe6;
pub const CONTRAST_EDGE: u32 = 0x0000008c;
pub const CONTRAST_IDLE: u32 = 0x0000004d;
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
pub const CROP_SCRIM: u32 = 0x0000008c;
pub const WINDOW_INK: u32 = 0x1abc9cff;
pub const BADGE_MARGIN: f32 = 32.0;
pub const BADGE_RISE: f32 = 16.0;
pub const KEYS_HINT_TOP: f32 = 48.0;
/// Straighten's dial, black metal in either appearance so its scale keeps its light inks: where the ring faces the eye,
/// where it turns away, the index and a mark held, and a mark at rest.
pub const DIAL_FACE: u32 = 0x3c3c3eff;
pub const DIAL_EDGE: u32 = 0x0b0b0cff;
pub const DIAL_PRIMARY: u32 = 0xffffffd8;
pub const DIAL_INK: u32 = 0xffffff8c;
/// The De-dust brush along a stroke under way.
pub const BRUSH_FILL: u32 = 0xffffff40;
/// A contact sheet's inks, the design system's `SheetPrint`: its ground, its numbers in bold, its logo.
pub const SHEET_INKS: [u32; 3] = [0x000000ff, 0xcba372ff, 0xffffffff];
pub const SHEET_NUMBER_WEIGHT: f32 = 700.0;
