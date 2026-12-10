//! The design system's tokens as GPUI reads them, named in the dark appearance's values and laid in the light one's
//! where the interface is light (`crates/oni-ui/ui/ds/tokens.slint`).

use gpui::{Hsla, Pixels, Rgba};

pub const FAMILY: &str = "ONI Sans";

/// Every length the studio lays, in whole points so each edge lands on the screen's grid; a debug build names in its
/// log each place that lays any other, once, and the flows fail on it.
#[track_caller]
pub fn px(v: f32) -> Pixels {
    #[cfg(debug_assertions)]
    if v.fract() != 0.0 {
        off_grid(std::panic::Location::caller(), v);
    }
    gpui::px(v)
}

#[cfg(debug_assertions)]
static OFF_GRID: std::sync::Mutex<Vec<(&str, u32)>> = std::sync::Mutex::new(Vec::new());

#[cfg(debug_assertions)]
fn off_grid(at: &'static std::panic::Location<'static>, v: f32) {
    let mut seen = OFF_GRID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !seen.contains(&(at.file(), at.line())) {
        seen.push((at.file(), at.line()));
        eprintln!("whole points: {}:{} lays {v}", at.file(), at.line());
    }
}

/// A colour token from its `#rrggbbaa`.
pub const fn hex(v: u32) -> Rgba {
    const fn byte(v: u32, shift: u32) -> f32 {
        ((v >> shift) & 0xff) as f32 / 255.0
    }
    Rgba { r: byte(v, 24), g: byte(v, 16), b: byte(v, 8), a: byte(v, 0) }
}

pub fn c(v: u32) -> Hsla {
    hex(if crate::appearance::light() { lit(v) } else { v }).into()
}

/// The instruments' glass (the histogram), dark in both appearances: its inks are light.
pub fn glass() -> Hsla {
    hex(CANVAS).into()
}

/// A dark token's light counterpart; the glass, the veils and the inks on a photo keep theirs.
fn lit(v: u32) -> u32 {
    match v {
        CANVAS => 0xebebebff,
        PANEL => 0xf5f5f5ff,
        KEYCAP => 0xffffffff,
        TILE => 0xe0e0e0ff,
        SEPARATOR => 0x00000014,
        TRACK => 0x0000001f,
        TEXT | SELECTED => 0x1b1b1bff,
        TEXT_SECONDARY => 0x000000a8,
        TEXT_TERTIARY => 0x00000091,
        LCD_INK => 0x34c759ff,
        ACCENT => 0x007affff,
        SELECTION => 0x007aff59,
        WARNING => 0xff9500ff,
        HAND => 0x0000000d,
        FLAT => 0x00000008,
        CROP => 0x17937cff,
        DUST => 0x8e6fdfff,
        PRESSED => 0x0000001f,
        ON_FACE => 0xd9d9d9ff,
        PILL => 0xfafafaff,
        SOCKET => 0x0000002e,
        RAIL => 0x0000002e,
        RAIL_LIT => 0x00000052,
        DESTRUCTIVE => 0xff3b30ff,
        v => v,
    }
}

pub const CANVAS: u32 = 0x0d0d0dff;
pub const PANEL: u32 = 0x1a1a1aff;
pub const KEYCAP: u32 = 0x252525ff;
pub const TILE: u32 = 0x0c0c0cff;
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
/// The De-dust brush along a stroke under way.
pub const BRUSH_FILL: u32 = 0xffffff40;
/// Over the photo outside a crop's frame, its border and its thirds while held.
pub const VEIL: u32 = 0x000000a0;
/// A contact sheet's inks, the design system's `SheetPrint`: its ground, its numbers in bold, its logo.
pub const SHEET_INKS: [u32; 3] = [0x000000ff, 0xcba372ff, 0xffffffff];
pub const SHEET_NUMBER_WEIGHT: f32 = 700.0;
/// The photo's own dim, laid where a finder reads none of it.
/// Where a sheet rests in the window's free height: a little above the middle, where the eye looks.
pub const SHEET_REST: f32 = 0.42;
pub const SCRIM: u32 = 0x0000008c;
pub const FRAME: u32 = 0xffffffd0;
/// A guide over a photo, the crop's thirds and its handles, each on a dark edge so it reads over any light.
pub const GUIDE: u32 = 0xffffffe6;
pub const CONTRAST_EDGE: u32 = 0x0000008c;
pub const CONTRAST_IDLE: u32 = 0x0000004d;
pub const GUIDE_LINE: f32 = 1.0;
/// A crop's handles: a corner's bracket, an edge's bar, their stroke and its dark halo.
pub const CROP_CORNER: f32 = 22.0;
pub const CROP_EDGE: f32 = 44.0;
pub const CROP_STROKE: f32 = 3.0;
pub const CROP_HALO: f32 = 2.0;
/// Straighten's dial, black metal in either appearance so its scale keeps its light inks: where the ring faces the eye,
/// where it turns away, the index and a mark held, and a mark at rest.
pub const DIAL_FACE: u32 = 0x3c3c3eff;
pub const DIAL_EDGE: u32 = 0x0b0b0cff;
pub const DIAL_PRIMARY: u32 = 0xffffffd8;
pub const DIAL_INK: u32 = 0xffffff8c;

/// The canvas's grey in sRGB codes, the display kernel's ground under a clear texel.
pub fn canvas_codes() -> [u8; 3] {
    let v = if crate::appearance::light() { lit(CANVAS) } else { CANVAS };
    [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8]
}

pub fn radius_badge() -> Pixels {
    px(8.0)
}

pub fn radius_card() -> Pixels {
    px(12.0)
}

pub fn radius_track() -> Pixels {
    px(6.0)
}

pub const SPACE_XXS: f32 = 2.0;
pub const SPACE_XS: f32 = 4.0;
/// A medal's metal by podium place, none, gold, silver and bronze: its deep, body and bright; what is struck on it in
/// `MEDAL_INK`, its figure at `MEDAL_FIGURE` of its side.
pub const MEDAL_RAMPS: [[u32; 3]; 4] = [
    [0x000000ff, 0x000000ff, 0x000000ff],
    [0x5c380dff, 0xdba640ff, 0xffe699ff],
    [0x3d4045ff, 0xb3b8bfff, 0xf7faffff],
    [0x451f0aff, 0xb36630ff, 0xffc285ff],
];
pub const MEDAL_INK: u32 = 0x1a1206ff;
pub const MEDAL_SIZE: f32 = 16.0;
pub const MEDAL_FIGURE: f32 = 0.6;
/// A medal's bevel, its ring's inset and the ring's rule.
pub const MEDAL_BEVEL: f32 = 1.0;
pub const MEDAL_RING: f32 = 2.0;
pub const MEDAL_RULE: f32 = 1.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 16.0;
pub const SPACE_LG: f32 = 24.0;
/// The window's bar: its height, its keys' height, the gap between its groups and the room the traffic lights take.
pub const BAR_HEIGHT: f32 = 64.0;
pub const BAR_KEY: f32 = 48.0;
pub const BAR_LEAD: f32 = 100.0;
pub const EXPORT_WIDTH: f32 = 110.0;
pub const ICON: f32 = 16.0;
/// The hand's veil over a flat key, a step more pressed, and the lit face of a key that is on.
pub const HAND: u32 = 0xffffff11;
pub const PRESSED: u32 = 0xffffff26;
pub const ON_FACE: u32 = 0x464646ff;
/// A flat button's quiet face, a shade off the panel.
pub const FLAT: u32 = 0xffffff0a;
/// Each canvas tool's ring round the card while it is held.
pub const CROP: u32 = 0x3fae96ff;
pub const DUST: u32 = 0x9d7ff0ff;
/// A keycap's socket line round its face.
pub const SOCKET: u32 = 0x070707ff;
pub const DESTRUCTIVE: u32 = 0xff6961ff;
/// Tabs: their hollow's height and the pill raised under the one taken.
pub const TABS_HEIGHT: f32 = 40.0;
/// A keycap lit from above: its top wall, its dished face from top to foot and its other walls, each a share of
/// the cap's colour; the walls take the face in by their widths, past a ring of the socket.
pub const KEY_TOP_WALL: f32 = 1.27;
pub const KEY_FACE: (f32, f32) = (0.89, 1.11);
pub const KEY_WALLS: f32 = 0.77;
pub const KEY_RING: f32 = 1.0;
pub const KEY_WALL: f32 = 3.0;
pub const KEY_FOOT: f32 = 4.0;
pub const KEY_RADIUS: f32 = 8.0;
/// A small keycap's walls, a slider's knob and its `−` and `+`: its lit top and its foot.
pub const SMALL_WALL: f32 = 2.0;
pub const SMALL_FOOT: f32 = 3.0;
/// A slider's track sunk in the panel: its edge and the shade under its top, and the well's lit lower lip.
pub const TRACK_EDGE: u32 = 0x00000066;
pub const TRACK_SHADE: u32 = 0x00000017;
pub const WELL_LIP: (u32, u32) = (0xffffff29, 0xffffff0a);
/// A raised surface's sheen toward white at its top, its shade toward black at its foot, and its lit edge.
pub const RAISE_SHEEN: f32 = 0.02;
pub const RAISE_SHADE: f32 = 0.05;
pub const RAISE_EDGE: u32 = 0xffffff14;
pub const PILL: u32 = 0x323232ff;
/// What cannot act keeps its face and fades its ink; a tab not taken fades less.
pub const DISABLED: f32 = 0.36;
/// A block the photo's awaited step holds back: shown, out of reach.
pub const LOCKED: f32 = 0.35;
pub const IDLE: f32 = 0.62;
/// The library's column, its rows and a mini key: a row's, a block head's or the canvas's.
pub const LIBRARY_WIDTH: f32 = 260.0;
pub const ROW: f32 = 32.0;
pub const MINI_KEY: f32 = 24.0;
/// The "?" beside a title, as it is laid in its row; the hand reaches it on a mini key's square.
pub const HELP_MARK: f32 = 14.0;
/// A help mark's card, and the arrow of its Learn more.
pub const HELP_CARD: f32 = 300.0;
pub const LINK_ARROW: f32 = 11.0;
/// The starter: its band under the picture, the logo, and the version and credit lines.
pub const SPLASH_BAND: f32 = 88.0;
pub const SPLASH_LOGO: (f32, f32) = (246.0, 64.0);
pub const SPLASH_LINE: f32 = 16.0;
/// The photo's room inside its card, and the status line under it.
pub const CARD_PAD: f32 = 40.0;
/// The export's card of fields left of the picture, and a selection's tile beside it.
pub const FIELDS_WIDTH: f32 = 260.0;
pub const EXPORT_TILE: f32 = 200.0;
pub const STATUS_HEIGHT: f32 = 18.0;
/// A slider's rail and its fill up to the value.
pub const RAIL: u32 = 0xffffff5d;
pub const RAIL_LIT: u32 = 0xffffff73;
/// A mode's or a sheet's title, in the display face.
pub const HEADING_SIZE: f32 = 17.0;
pub const HEADING_LINE: f32 = 22.0;
pub const PANEL_WIDTH: f32 = 340.0;
/// A sheet's width over the window.
pub const SHEET_WIDTH: f32 = 560.0;
/// A notice's card over the canvas.
pub const NOTICE_WIDTH: f32 = 420.0;
pub const LABEL_SIZE: f32 = 13.0;
/// A slider's label line, as tight as the app's.
pub const LABEL_LINE: f32 = 16.0;
pub const CAPTION_LINE: f32 = 14.0;
/// A note's line: a label's size at a reading leading, as a block's explanation wraps.
pub const NOTE_LINE: f32 = 18.0;
/// A keycap's legend from its edges: a word alone, and a word under its glyph in the bar.
pub const CAP_PAD: f32 = 16.0;
pub const BAR_CAP_PAD: f32 = 12.0;
pub const BODY_SIZE: f32 = 13.0;
pub const TITLE_SIZE: f32 = 15.0;
pub const TITLE_LINE: f32 = 20.0;
pub const CAPTION_SIZE: f32 = 11.0;
pub const SLIDER_HEIGHT: f32 = 26.0;
pub const TRACK_HEIGHT: f32 = 8.0;
pub const KNOB: f32 = 14.0;
/// A slider's knob, and a switch's.
pub const KNOB_WIDTH: f32 = 20.0;
/// A key's height: within a line of words, regular, and on a brand screen.
pub const KEY_SMALL: f32 = 22.0;
pub const KEY: f32 = 28.0;
pub const KEY_LARGE: f32 = 32.0;
/// A column's well, a field or a row of them sunk in it.
pub const WELL: f32 = 32.0;
/// A menu's chevron at a field's or a choice's right end.
pub const CHEVRON: f32 = 12.0;
/// How far a switch's knob travels; the lamp it uncovers while off, and the slot it lights while on, as a latching
/// key's lamp.
pub const SWITCH_TRAVEL: f32 = 24.0;
pub const LAMP: f32 = 6.0;
pub const LCD_INK: u32 = 0xedededff;
/// A step's key in the history column, as wide as its letters.
pub const STEP_KEY: f32 = 34.0;

/// ONI Sans for every word read, Zalando Sans Expanded Black for the brand's screens.
pub fn fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    let faces: [&'static [u8]; 6] = [
        include_bytes!("../../../assets/fonts/ONISans-Regular.ttf"),
        include_bytes!("../../../assets/fonts/ONISans-Medium.ttf"),
        include_bytes!("../../../assets/fonts/ONISans-SemiBold.ttf"),
        include_bytes!("../../../assets/fonts/ONISans-Bold.ttf"),
        include_bytes!("../../../assets/fonts/ZalandoSans_Expanded-Black.ttf"),
        include_bytes!("../../../assets/fonts/ONI16Mark.ttf"),
    ];
    faces.into_iter().map(std::borrow::Cow::Borrowed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_and_ink_turns_light() {
        let surfaces = [HAND, FLAT, PRESSED, ON_FACE, PILL, SOCKET, RAIL, RAIL_LIT, DESTRUCTIVE, CROP, DUST];
        for t in [CANVAS, PANEL, KEYCAP, TILE, SEPARATOR, TRACK, TEXT, TEXT_SECONDARY, TEXT_TERTIARY, SELECTED, ACCENT, SELECTION, WARNING].into_iter().chain(surfaces) {
            assert_ne!(lit(t), t, "{t:08x} keeps its dark value in the light appearance");
        }
        // The twin: what lies over a photo keeps its value.
        for t in [VEIL, SCRIM, FRAME, GUIDE, CONTRAST_EDGE, BRUSH_FILL] {
            assert_eq!(lit(t), t, "{t:08x} lies over a photo and keeps its value");
        }
    }
}

#[cfg(test)]
mod whole_points {
    fn named() -> usize {
        super::OFF_GRID.lock().unwrap().len()
    }

    #[test]
    fn a_length_off_the_whole_points_is_named() {
        let before = named();
        let _ = super::px(8.0);
        assert_eq!(named(), before, "a whole point passes");
        let _ = super::px(8.4);
        assert_eq!(named(), before + 1, "a point and a fraction is named");
    }
}
