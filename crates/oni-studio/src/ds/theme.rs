//! The design system's tokens as GPUI reads them, each colour name with its dark and its light value, each subject in
//! a module of its own.

use gpui::{Hsla, Pixels, Rgba};

pub mod brand;
mod canvas;
mod dust;
mod keys;
mod kit;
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
pub use kit::*;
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

/// A colour name: its `#rrggbbaa` in the dark appearance and in the light one, the same in both for what keeps its
/// look whatever the interface's (a guide over a photo, an instrument's glass).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub dark: u32,
    pub light: u32,
}

impl Colour {
    pub const fn new(dark: u32, light: u32) -> Colour {
        Colour { dark, light }
    }

    /// A colour that keeps its value in both appearances.
    pub const fn fixed(v: u32) -> Colour {
        Colour { dark: v, light: v }
    }

    /// Its value in the appearance laid now.
    pub fn now(self) -> u32 {
        pick((self.dark, self.light))
    }
}

/// A colour name as GPUI lays it, in the appearance laid now.
pub fn c(v: Colour) -> Hsla {
    hex(v.now()).into()
}

/// A colour some data holds, a print's ink, a preset's tint or a band's hue, laid as it is in both appearances.
pub fn raw(v: u32) -> Hsla {
    hex(v).into()
}

/// The dark appearance's value or the light one's, as the interface is laid now or as `on_black` holds it.
pub fn pick<T>((dark, light): (T, T)) -> T {
    if HELD.get().unwrap_or_else(crate::app::appearance::light) { light } else { dark }
}

thread_local! {
    /// The appearance a part of the window is built in whatever the interface's, light when true.
    static HELD: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// What `build` lays, in the dark appearance whatever the interface's: a brand screen's black stage, its keys lit
/// as the dark ground lights them.
pub fn on_black<R>(build: impl FnOnce() -> R) -> R {
    held(false, build)
}

/// What `build` lays in the light appearance, for a check.
#[cfg(test)]
pub fn on_white<R>(build: impl FnOnce() -> R) -> R {
    held(true, build)
}

fn held<R>(light: bool, build: impl FnOnce() -> R) -> R {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            HELD.set(self.0);
        }
    }
    let _restore = Restore(HELD.replace(Some(light)));
    build()
}

/// The canvas's grey in sRGB codes, the display kernel's ground under a clear texel.
pub fn canvas_codes() -> [u8; 3] {
    let v = CANVAS.now();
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
mod table;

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
