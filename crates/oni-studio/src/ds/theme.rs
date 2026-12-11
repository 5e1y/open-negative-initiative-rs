//! The design system's tokens as GPUI reads them, named in the dark appearance's values and laid in the light one's
//! where the interface is light, each subject in a module of its own.

use gpui::{Hsla, Pixels, Rgba};

mod canvas;
mod dust;
mod keys;
mod layout;
mod medals;
mod menus;
mod palette;
mod prepare;
mod presets;
mod scroll;
mod sliders;
mod stocks;
mod surfaces;
mod text;
pub use canvas::*;
pub use dust::*;
pub use keys::*;
pub use layout::*;
pub use medals::*;
pub use menus::*;
pub use palette::*;
pub use prepare::*;
pub use presets::*;
pub use scroll::*;
pub use sliders::*;
pub use stocks::*;
pub use surfaces::*;
pub use text::*;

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
    hex(if crate::app::appearance::light() { lit(v) } else { v }).into()
}

/// The instruments' glass (the histogram), dark in both appearances: its inks are light.
pub fn glass() -> Hsla {
    hex(CANVAS).into()
}

/// The veil a sheet lays over the window, lighter on the light ground; the photo's own dim stays `SCRIM`.
pub fn sheet_scrim() -> Hsla {
    hex(if crate::app::appearance::light() { 0x00000047 } else { SCRIM }).into()
}

/// A dark token's light counterpart; the glass, the veils and the inks on a photo keep theirs.
fn lit(v: u32) -> u32 {
    match v {
        CANVAS => 0xebebebff,
        PANEL => 0xf5f5f5ff,
        TIP => 0xfffffff5,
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
        SHEET => 0xc7690eff,
        CROP => 0x17937cff,
        DUST => 0x8e6fdfff,
        COMPARE => 0xd15791ff,
        PRESSED => 0x0000001f,
        ON_FACE => 0xd9d9d9ff,
        PILL => 0xfafafaff,
        SOCKET => 0x0000002e,
        RAIL => 0x0000002e,
        RAIL_LIT => 0x00000052,
        DESTRUCTIVE => 0xff3b30ff,
        CHANNEL_RED => 0xff3b30ff,
        CHANNEL_GREEN => 0x34c759ff,
        CHANNEL_CYAN => 0x32ade6ff,
        CHANNEL_YELLOW => 0xffcc00ff,
        NOTCH_INK => 0x00000054,
        v => v,
    }
}

/// The canvas's grey in sRGB codes, the display kernel's ground under a clear texel.
pub fn canvas_codes() -> [u8; 3] {
    let v = if crate::app::appearance::light() { lit(CANVAS) } else { CANVAS };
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

/// ONI Sans for every word read, Zalando Sans Expanded Black for the brand's screens.
pub fn fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    let faces: [&'static [u8]; 6] = [
        include_bytes!("../../../../assets/fonts/ONISans-Regular.ttf"),
        include_bytes!("../../../../assets/fonts/ONISans-Medium.ttf"),
        include_bytes!("../../../../assets/fonts/ONISans-SemiBold.ttf"),
        include_bytes!("../../../../assets/fonts/ONISans-Bold.ttf"),
        include_bytes!("../../../../assets/fonts/ZalandoSans_Expanded-Black.ttf"),
        include_bytes!("../../../../assets/fonts/ONI16Mark.ttf"),
    ];
    faces.into_iter().map(std::borrow::Cow::Borrowed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_and_ink_turns_light() {
        let surfaces = [HAND, FLAT, PRESSED, ON_FACE, PILL, SOCKET, RAIL, RAIL_LIT, DESTRUCTIVE, SHEET, CROP, DUST, COMPARE, TIP];
        for t in [CANVAS, PANEL, KEYCAP, TILE, SEPARATOR, TRACK, TEXT, TEXT_SECONDARY, TEXT_TERTIARY, SELECTED, ACCENT, SELECTION, WARNING].into_iter().chain(surfaces) {
            assert_ne!(lit(t), t, "{t:08x} keeps its dark value in the light appearance");
        }
        // The twin: what lies over a photo keeps its value.
        for t in [SCRIM, FRAME, GUIDE, CONTRAST_EDGE, BRUSH_FILL] {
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
