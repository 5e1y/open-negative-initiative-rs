//! The surfaces raised off the window or sunk in it, and what comes over it: sheets, notices, tips and help cards.

use super::Colour;

/// How far a sheet or a help card rises into place as it comes, and a notice slides in from the view's edge.
pub const SHEET_RISE: f32 = 16.0;
pub const NOTICE_SLIDE: f32 = 24.0;
/// Where a sheet rests in the window's free height: a little above the middle, where the eye looks.
pub const SHEET_REST: f32 = 0.42;
/// A tip's ground, nearly opaque over whatever it covers; its widest line, and its gap from its element.
pub const TIP: Colour = Colour::new(0x202020f2, 0xfffffff5);
pub const TIP_WIDTH: f32 = 320.0;
pub const TIP_OFFSET: f32 = 4.0;
/// The "?" beside a title, as it is laid in its row; the hand reaches it on a mini key's square.
pub const HELP_MARK: f32 = 14.0;
/// A help mark's card, its gap from its mark's column, and how long it waits for the hand crossing to it.
pub const HELP_CARD: f32 = 300.0;
pub const HELP_GAP: f32 = 8.0;
pub const HELP_LINGER: std::time::Duration = std::time::Duration::from_millis(400);
pub const LINK_ARROW: f32 = 11.0;
/// Tabs: their hollow's height, the pill's inset from its rim, and the shade under the rim over its reach and drop,
/// on the light ground as deep as the hollow's twelve stacked strokes read there at a tenth each.
pub const TABS_HEIGHT: f32 = 40.0;
pub const TABS_INSET: f32 = 4.0;
pub const TABS_SHADE: Colour = Colour::new(0x00000047, 0x0000002e);
pub const TABS_REACH: f32 = 8.0;
pub const TABS_DROP: f32 = 3.0;
/// A walk's step as a tab: its place's disc, an icon's size, and the check there once done.
pub const TABS_STEP: f32 = 16.0;
pub const TABS_CHECK: f32 = 12.0;
/// A well's edge, one line inside it, softer on the light ground where a well reads by its darker floor.
pub const WELL_EDGE: Colour = Colour::new(0x00000059, 0x00000014);
/// A raised surface's sheen toward white at its top, its shade toward black at its foot, and its edge: lit in dark; on
/// the light ground no sheen, the edge a black line.
pub const RAISE_SHEEN: (f32, f32) = (0.02, 0.0);
pub const RAISE_SHADE: f32 = 0.05;
pub const RAISE_EDGE: Colour = Colour::new(0xffffff14, 0x00000014);
/// A raised surface's lit line under its top, none on the light ground, and the shadow it casts, dropped and blurred.
pub const RAISE_LIGHT: Colour = Colour::new(0xffffff0f, 0xffffff00);
pub const RAISE_SHADOW: Colour = Colour::new(0x00000039, 0x0000001a);
pub const RAISE_DROP: f32 = 3.0;
pub const RAISE_BLUR: f32 = 8.0;
/// The lit line's ends, this share of the corner's radius in from the sides.
pub const RAISE_LIGHT_END: f32 = 0.6;
/// A block's title engraved as a camera's marking: the groove's shade a line above its letters, none over the light
/// ground's dark ones, where it smudges, and its lit edge a line below.
pub const GROOVE: Colour = Colour::new(0x00000073, 0x00000000);
pub const GROOVE_LIGHT: Colour = Colour::new(0xffffff0f, 0xffffffcc);
pub const ENGRAVE: f32 = 1.0;
