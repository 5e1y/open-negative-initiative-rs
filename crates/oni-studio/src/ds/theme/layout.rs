//! The interface's room: its spacing, the window's bar and least size, the columns, sheets and cards, and the starter.

pub const SPACE_XXS: f32 = 2.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 16.0;
pub const SPACE_LG: f32 = 24.0;
pub const ICON: f32 = 16.0;
/// The window's bar: its height, its keys' height, its inset at either end where no traffic light stands, and the
/// close light's distance from the window's edge, as AppKit lays it beside a tall toolbar.
pub const BAR_HEIGHT: f32 = 64.0;
pub const BAR_KEY: f32 = 48.0;
pub const BAR_END: f32 = 16.0;
pub const LIGHTS_LEAD: f32 = 20.0;
pub const EXPORT_WIDTH: f32 = 110.0;
/// A flat bar key's word from its edges, the rule between the bar's groups, and a roll's step tab.
pub const BAR_KEY_PAD: f32 = 6.0;
pub const RULE: f32 = 1.0;
pub const STEP_TAB: f32 = 112.0;
/// The window's least size, the app's at its launch; the starter's own, its picture over its band.
pub const WINDOW_MIN: (f32, f32) = (1100.0, 680.0);
pub const SPLASH_PICTURE: (f32, f32) = (720.0, 480.0);
/// The starter: its band under the picture, the logo, and the version and credit lines.
pub const SPLASH_BAND: f32 = 88.0;
pub const SPLASH_LOGO: (f32, f32) = (246.0, 64.0);
pub const SPLASH_LINE: f32 = 16.0;
/// The library's column and its rows, and the panel's column.
pub const LIBRARY_WIDTH: f32 = 260.0;
pub const ROW: f32 = 32.0;
pub const PANEL_WIDTH: f32 = 340.0;
/// A folded column beside the photo: the pointer within `PEEK_ZONE` of the card's side slides its edge `PEEK` out, its
/// inset included; floated, the library's rows start `COLUMN_INSET` under its surface's top.
pub const PEEK_ZONE: f32 = 64.0;
pub const PEEK: f32 = 16.0;
pub const COLUMN_INSET: f32 = 16.0;
/// A sheet's width over the window.
pub const SHEET_WIDTH: f32 = 560.0;
/// The paper profiles' sheet over the export's, and its column of makers.
pub const PAPER_SHEET: (f32, f32) = (760.0, 540.0);
pub const PAPER_MAKERS: f32 = 220.0;
/// A notice's card over the canvas.
pub const NOTICE_WIDTH: f32 = 420.0;
/// A popover holding a form, as the canvas's colour-space chooser.
pub const POPOVER_WIDTH: f32 = 400.0;
/// The export's card of fields left of each picture, the shortest a picture stands, and the row of its name under it.
pub const FIELDS_WIDTH: f32 = 260.0;
pub const PREVIEW_FLOOR: f32 = 160.0;
pub const NAME_ROW: f32 = 48.0;
/// A stock's canister in a row, square.
pub const STOCK_SLOT: f32 = 22.0;
/// A tree row's fold, the chevron's own room.
pub const CHEVRON_ZONE: f32 = 10.0;
/// The library's rows over the photos beside a photo: their height at rest and at most, the line under them dragged.
pub const NAVIGATOR_REST: f32 = 200.0;
pub const NAVIGATOR_MAX: f32 = 640.0;
/// Where a dragged row would land: the line across the row it lands above.
pub const DROP_LINE: f32 = 2.0;
/// A column's well, a field or a row of them sunk in it.
pub const WELL: f32 = 32.0;
/// A menu's chevron at a field's or a choice's right end.
pub const CHEVRON: f32 = 12.0;
