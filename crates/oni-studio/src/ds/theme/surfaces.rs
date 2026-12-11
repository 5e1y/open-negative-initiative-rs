//! The surfaces raised off the window or sunk in it, and what comes over it: sheets, notices, tips and help cards.

/// How far a sheet or a help card rises into place as it comes, and a notice slides in from the view's edge.
pub const SHEET_RISE: f32 = 16.0;
pub const NOTICE_SLIDE: f32 = 24.0;
/// Where a sheet rests in the window's free height: a little above the middle, where the eye looks.
pub const SHEET_REST: f32 = 0.42;
/// A tip's ground, nearly opaque over whatever it covers; its widest line, and its gap from its element.
pub const TIP: u32 = 0x202020f2;
pub const TIP_WIDTH: f32 = 320.0;
pub const TIP_OFFSET: f32 = 4.0;
/// The "?" beside a title, as it is laid in its row; the hand reaches it on a mini key's square.
pub const HELP_MARK: f32 = 14.0;
/// A help mark's card, its gap from its mark's column, and how long it waits for the hand crossing to it.
pub const HELP_CARD: f32 = 300.0;
pub const HELP_GAP: f32 = 8.0;
pub const HELP_LINGER: std::time::Duration = std::time::Duration::from_millis(400);
pub const LINK_ARROW: f32 = 11.0;
/// Tabs: their hollow's height, the pill's inset from its rim, and the shade under the rim over its reach and drop.
pub const TABS_HEIGHT: f32 = 40.0;
pub const TABS_INSET: f32 = 4.0;
pub const TABS_SHADE: u32 = 0x00000047;
pub const TABS_REACH: f32 = 8.0;
pub const TABS_DROP: f32 = 3.0;
/// A walk's step as a tab: its place's disc, an icon's size, and the check there once done.
pub const TABS_STEP: f32 = 16.0;
pub const TABS_CHECK: f32 = 12.0;
/// A well's edge, one line inside it.
pub const WELL_EDGE: u32 = 0x00000059;
/// A raised surface's sheen toward white at its top, its shade toward black at its foot, and its lit edge.
pub const RAISE_SHEEN: f32 = 0.02;
pub const RAISE_SHADE: f32 = 0.05;
pub const RAISE_EDGE: u32 = 0xffffff14;
/// A raised surface's lit line under its top and the shadow it casts, dropped and blurred.
pub const RAISE_LIGHT: u32 = 0xffffff0f;
pub const RAISE_SHADOW: u32 = 0x00000039;
pub const RAISE_DROP: f32 = 3.0;
pub const RAISE_BLUR: f32 = 8.0;
/// The lit line's ends, this share of the corner's radius in from the sides.
pub const RAISE_LIGHT_END: f32 = 0.6;
