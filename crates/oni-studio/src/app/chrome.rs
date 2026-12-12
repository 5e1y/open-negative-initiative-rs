//! The window's chrome on macOS: its traffic lights centred in the bar and the room they take, every window kept out of
//! the others' tabs, the Dock's icon on a run outside the app's bundle, and the bar's widths it folds by.

use crate::app::mode_rings::Rings;
use crate::ds::motion;
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{FontWeight, SharedString, Window, point, size};
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSImage, NSView, NSWindow, NSWindowButton};
use oni_i18n::{Language, tr};
use oni_params::Tab;

const ICON: &[u8] = include_bytes!("../../../../assets/icons/app-icon.png");

/// Every window stands apart: the manual's never becomes a tab of the main one, as AppKit would make it.
pub fn untabbed() {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
    }
}

/// The Dock's icon on a bare binary, which has no bundle to carry it; a bundled app keeps its own.
pub fn dock_icon() {
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    if objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some() {
        return;
    }
    let data = objc2_foundation::NSData::with_bytes(ICON);
    let Some(image) = NSImage::initWithData(objc2::AllocAnyThread::alloc(), &data) else { return };
    // SAFETY: on the main thread, with an image AppKit retains for as long as it shows it.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
}

/// The `NSWindow` GPUI draws `window` in.
pub fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return None };
    // SAFETY: the handle is the window's live NSView, read on the main thread.
    let view: &NSView = unsafe { h.ns_view.cast().as_ref() };
    view.window()
}

/// Where the traffic lights stand: the room they take at the bar's start, the zoom light's right edge plus the close
/// light's margin, none where the system lays no light; and the close light's centre from the window's top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lights {
    pub room: f32,
    pub centre: f32,
}

/// The lights centred in the bar, the close light `LIGHTS_LEAD` from the window's edge.
pub fn lay_lights(window: &Window) -> Lights {
    let Some(w) = ns_window(window) else { return Lights::default() };
    let Some(close) = w.standardWindowButton(NSWindowButton::CloseButton) else { return Lights::default() };
    let top = ((theme::BAR_HEIGHT - close.frame().size.height as f32) / 2.0).round();
    window.set_traffic_light_position(point(px(theme::LIGHTS_LEAD), px(top)));
    let laid = close.convertRect_toView(close.bounds(), None);
    let centre = (w.frame().size.height - laid.origin.y - laid.size.height / 2.0) as f32;
    let Some(zoom) = w.standardWindowButton(NSWindowButton::ZoomButton).filter(|z| !z.isHidden()) else { return Lights { room: 0.0, centre } };
    let (close, zoom) = (close.frame(), zoom.frame());
    Lights { room: (zoom.origin.x + zoom.size.width + close.origin.x).round() as f32, centre }
}

/// Where the bar starts: past the lights' `room`, or at its end's inset where they hide, as in full screen.
pub fn bar_start(window: &Window, room: f32) -> f32 {
    if room > 0.0 && !window.is_fullscreen() { room } else { theme::BAR_END }
}

/// How far the bar folds: every word shown; the flat keys to their glyphs and the rules gone; the keycaps too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Whole,
    Compact,
    Bare,
}

/// A width of the bar's keys with their words, folded, and bare.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    pub whole: f32,
    pub compact: f32,
    pub bare: f32,
}

impl Widths {
    pub fn at(self, fold: Fold) -> f32 {
        match fold {
            Fold::Whole => self.whole,
            Fold::Compact => self.compact,
            Fold::Bare => self.bare,
        }
    }
}

/// What the bar's keys take, measured once a language on the words they show: the window's width folds the bar by them
/// alone, so a resize shapes no word.
#[derive(Clone, Debug, Default)]
pub struct Fit {
    /// The language the words were measured in, none before the first frame.
    pub language: Option<Language>,
    /// The mode's key, as wide as EDIT or BACK, the wider, so the bar holds still between modes.
    pub mode: f32,
    pub editor: Widths,
    pub gallery: Widths,
    pub steps: Widths,
    pub own: Widths,
    /// The year's key with its word, and the room it takes beside the mode's.
    pub year: Option<f32>,
}

/// The width `words` take in the interface's face at `size` and `weight`.
fn width(window: &Window, words: &str, size: f32, weight: FontWeight) -> f32 {
    let font = gpui::Font { weight, ..gpui::font(theme::FAMILY) };
    let run = gpui::TextRun { len: words.len(), font, color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(SharedString::from(words.to_string()), gpui::px(size), &[run], None).width.into()
}

/// A flat bar key's width with its word under its glyph.
fn key(window: &Window, word: &str) -> f32 {
    theme::BAR_KEY.max(width(window, word, theme::LABEL_SIZE, FontWeight::SEMIBOLD).ceil() + 2.0 * theme::BAR_KEY_PAD)
}

/// A bar keycap's width with its legend in capitals under its glyph.
pub fn cap(window: &Window, legend: &str) -> f32 {
    let words = width(window, &legend.to_uppercase(), theme::CAPTION_SIZE, FontWeight::BOLD).ceil();
    theme::BAR_KEY.max(words.max(theme::ICON) + 2.0 * theme::BAR_CAP_PAD)
}

impl Fit {
    pub fn read(window: &Window, year: Option<&str>) -> Fit {
        let keys = |words: &[&str]| words.iter().map(|w| key(window, w)).sum::<f32>();
        let glyphs = |n: usize| n as f32 * theme::BAR_KEY;
        let (gap, rule) = (theme::SPACE_LG, theme::RULE);
        let history = keys(&[tr("Undo"), tr("Redo")]);
        let tools = keys(&[tr("Sheet"), tr(Tab::Crop.name()), tr(Tab::Dedust.name()), tr("Compare")]) + keys(&[tr("Copy"), tr("Paste"), tr("Paste All")]);
        let editor = Widths { whole: history + tools + keys(&[tr("Reset")]) + 5.0 * gap + 2.0 * rule, compact: glyphs(10) + 3.0 * gap, bare: glyphs(10) + 3.0 * gap };
        let add = cap(window, tr("ADD FOLDER…"));
        let ends = keys(&[tr("Reset"), tr("Trash")]);
        let gallery = Widths { whole: history + add + ends + 4.0 * gap + 2.0 * rule, compact: glyphs(4) + add + 2.0 * gap, bare: glyphs(5) + 2.0 * gap };
        let tabs = 2.0 * theme::STEP_TAB;
        let steps = Widths { whole: history + tabs + 2.0 * gap + rule, compact: glyphs(2) + tabs + gap, bare: glyphs(2) + tabs + gap };
        let own = Widths { whole: keys(&[tr("Feedback"), tr("Settings")]), compact: glyphs(2), bare: glyphs(2) };
        let mode = cap(window, tr("EDIT")).max(cap(window, tr("BACK")));
        Fit { language: Some(oni_i18n::current()), mode, editor, gallery, steps, own, year: year.map(|t| cap(window, t)) }
    }

    /// How far the bar folds in a window `wide`, the bar starting at `start` and the year's key shown or not: its keys
    /// with their words while every mode's fit, then the flat keys' glyphs alone while the gallery's keycaps keep theirs.
    pub fn fold(&self, wide: f32, start: f32, year: bool) -> Fold {
        let year = if year { self.year.map_or(0.0, |y| y + theme::SPACE_LG) } else { 0.0 };
        let ends = start + theme::BAR_END + self.mode + theme::EXPORT_WIDTH + 3.0 * theme::SPACE_LG + year;
        let full = ends + self.editor.whole.max(self.gallery.whole).max(self.steps.whole) + self.own.whole;
        let least = ends + self.gallery.compact.max(self.editor.compact).max(self.steps.compact) + self.own.compact;
        if wide >= full {
            Fold::Whole
        } else if wide >= least {
            Fold::Compact
        } else {
            Fold::Bare
        }
    }
}

/// Where a set of keys `keys` wide stands in its zone, `zone` from the window's edge and `room` wide, in a window
/// `wide`: on the window's centre while it fits there, else pushed within its zone.
pub fn centred(wide: f32, zone: f32, room: f32, keys: f32) -> f32 {
    ((wide - keys) / 2.0 - zone).min(room - keys).max(0.0).round()
}

/// `ONI_WINDOW=<width>x<height>`: the window's size in points once the starter gives way, else the app's least.
pub fn app_size() -> (f32, f32) {
    let asked = std::env::var("ONI_WINDOW").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    asked.unwrap_or(theme::WINDOW_MIN)
}

/// The starter's window: its picture over its band.
pub fn starter_size() -> (f32, f32) {
    (theme::SPLASH_PICTURE.0, theme::SPLASH_PICTURE.1 + theme::SPLASH_BAND)
}

/// The window grown from the starter's size to the app's, its least the app's, centred on its screen.
fn grow(window: &mut Window) {
    let (w, h) = app_size();
    if let Some(ns) = ns_window(window) {
        ns.setContentMinSize(objc2_foundation::NSSize::new(f64::from(theme::WINDOW_MIN.0), f64::from(theme::WINDOW_MIN.1)));
    }
    window.resize(size(px(w), px(h)));
    if let Some(ns) = ns_window(window) {
        ns.center();
    }
}

/// The window's chrome as the studio keeps it between frames.
pub struct Chrome {
    pub fit: Fit,
    pub lights: Lights,
    /// How many photos of the open photo's roll Paste All reaches beside it.
    pub reach: usize,
    /// The window at the starter's size until it gives way.
    pub small: bool,
    pub rings: Rings,
}

impl Chrome {
    pub fn new(small: bool) -> Chrome {
        Chrome { fit: Fit::default(), lights: Lights::default(), reach: 0, small, rings: Rings::default() }
    }
}

impl Studio {
    /// The chrome laid as a frame begins: the bar's words measured again in a new language, the window grown once the
    /// starter gives way, the frames asked while the export travels, and Paste All's reach on the copy the system's board holds.
    pub fn lay_chrome(&mut self, window: &mut Window) {
        self.board_in();
        crate::app::mode_rings::forget();
        if self.chrome.fit.language != Some(oni_i18n::current()) {
            self.chrome.fit = Fit::read(window, Studio::wrapped_title());
        }
        if self.chrome.small && !crate::app::starter::standing() {
            self.chrome.small = false;
            grow(window);
        }
        if self.export_travel().moving {
            window.request_animation_frame();
        }
        self.chrome.reach = match self.editing && self.store.has_copied_settings() {
            true => {
                let open = self.path().to_string();
                let members = self.store.roll_key().map(|k| self.store.measured_with(k)).unwrap_or_default();
                members.len() - usize::from(members.contains(&open))
            }
            false => 0,
        };
    }

    /// The export's travel at this frame, on a firm spring: 0 with the bar in place, 1 with it gone.
    pub fn export_travel(&self) -> motion::Shown {
        motion::eased("export-travel", if self.export.sheet.open { 1.0 } else { 0.0 }, motion::TRAVEL, motion::FIRM)
    }

    pub fn travel(&self) -> f32 {
        self.export_travel().at
    }

    /// What a check reads of the chrome: each ring's opacity and inset, the card's and the canvas's places, where the
    /// lights stand, the mode key's width and the export's travel.
    pub fn chrome_state(&self) -> serde_json::Value {
        use crate::app::mode_rings;
        let place = |b: Option<gpui::Bounds<gpui::Pixels>>| b.map(|b| [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from));
        let rings = self.chrome.rings.at(motion::now()).map(|r| r.map(|(come, inset)| serde_json::json!({ "come": come, "inset": inset })));
        let mode = crate::ds::geom::get(if self.editing { "gallery" } else { "edit" }).map(|b| f32::from(b.size.width));
        serde_json::json!({
            "rings": rings,
            "card": place(mode_rings::marked(mode_rings::CARD)),
            "canvas": place(crate::ds::geom::get("canvas")),
            "lights": { "room": self.chrome.lights.room, "centre": self.chrome.lights.centre },
            "mode_key": mode,
            "travel": self.travel(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit() -> Fit {
        let w = |whole, compact, bare| Widths { whole, compact, bare };
        let (editor, gallery, steps, own) = (w(700.0, 550.0, 550.0), w(420.0, 300.0, 280.0), w(330.0, 290.0, 290.0), w(140.0, 96.0, 96.0));
        Fit { language: Some(Language::English), mode: 72.0, editor, gallery, steps, own, year: Some(120.0) }
    }

    #[test]
    fn the_bar_folds_on_every_mode_s_widest_keys() {
        let f = fit();
        let ends = 94.0 + 16.0 + 72.0 + 110.0 + 72.0;
        let full = ends + 700.0 + 140.0;
        assert_eq!(f.fold(full, 94.0, false), Fold::Whole);
        assert_eq!(f.fold(full - 1.0, 94.0, false), Fold::Compact, "the editor's keys fold the gallery's too");
        assert_eq!(f.fold(ends + 550.0 + 96.0 - 1.0, 94.0, false), Fold::Bare);
        // Twin: the year's key counts its room, so a width that fits without it folds with it.
        assert_eq!(f.fold(full + 100.0, 94.0, true), Fold::Compact);
    }

    #[test]
    fn the_centre_stands_on_the_window_s_middle_until_its_zone_pushes_it() {
        assert_eq!(centred(1600.0, 300.0, 1000.0, 400.0), 300.0, "on the middle: 600 from the window's edge");
        assert_eq!(centred(1600.0, 300.0, 600.0, 400.0), 200.0, "pushed left by its zone's right end");
        assert_eq!(centred(1000.0, 400.0, 500.0, 400.0), 0.0, "never left of its zone");
        // Twin: a symmetric fold would centre it past its zone.
        assert_ne!(centred(1600.0, 300.0, 600.0, 400.0), 300.0);
    }
}
