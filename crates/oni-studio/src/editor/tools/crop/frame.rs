//! The frame on the photo shown whole while Crop shows, the crop's or the measuring window's: drawn with its handles,
//! each move of one laid at once and the drag one step; Escape in a drag puts it back where the press found it.

use crate::ds::geom;
use crate::editor::navigate::Hold;
use crate::editor::tools::Armed;
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, Context, Pixels, Point, div, prelude::*};
use oni_i18n::tr;
use oni_core::Command;
use oni_engine::viewport::Viewport;
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use oni_settings::frame::Geometry;
use oni_settings::geometry::handles::{self, Handle};

/// A frame held: its handle, the frame and the framing at the press, the photo's frame on screen in points, where the
/// press landed, and whether Escape put it back, so the rest of the drag moves nothing.
#[derive(Clone, Copy)]
pub struct Held {
    handle: Handle,
    from: Rect,
    before: Geometry,
    size: (f64, f64),
    at: Point<Pixels>,
    spent: bool,
}

/// The photo `s` with the frame `armed` shows dragged by its `handle` to `proposed`, on a scan of `scan` pixels: the crop
/// held to its ratio about the point opposite the hand and fitted inside the turned photo, the window kept on the photo.
fn dragged(s: &PipelineSettings, armed: Armed, handle: Handle, proposed: Rect, scan: (f64, f64)) -> Option<PipelineSettings> {
    let mut g = s.geometry;
    match armed {
        Armed::Crop => g = handles::constrained_crop(&g, handle, proposed, scan),
        Armed::Window => g.measure_window = Some(handles::bounded(proposed)),
        Armed::FilmBase | Armed::Brush => return None,
    }
    (g != s.geometry).then(|| PipelineSettings { geometry: g, ..s.clone() })
}

impl Studio {
    /// The frame shown, in the upright photo's fractions, origin bottom left.
    fn frame_rect(&self) -> Option<Rect> {
        let g = &self.settings().geometry;
        match self.armed()? {
            Armed::Crop => Some(g.crop),
            Armed::Window => Some(handles::window_shown(g, true)),
            Armed::FilmBase | Armed::Brush => None,
        }
    }

    /// The upright photo on the canvas in points, centred where the viewport lays the render.
    fn image_frame(&self, cx: &Context<Self>) -> Option<(f64, f64, f64, f64)> {
        let (full, view, backing) = self.frame(cx)?;
        let oriented = self.settings().geometry.oriented_size(self.scan(cx)?);
        let scale = self.editor.viewport.effective_scale(full, view) / backing;
        let offset = (self.editor.viewport.offset.0 / backing, self.editor.viewport.offset.1 / backing);
        let (x, y) = Viewport::centre((view.0 / backing, view.1 / backing), offset);
        let (w, h) = (oriented.0 * scale, oriented.1 * scale);
        Some((x - w / 2.0, y - h / 2.0, w, h))
    }

    /// Where `handle` of the frame lies on the window.
    pub fn handle_point(&self, handle: Handle, cx: &Context<Self>) -> Option<Point<Pixels>> {
        let (x, y, w, h) = handles::shown(self.frame_rect()?, self.image_frame(cx)?);
        let origin = geom::get("canvas")?.origin;
        let (fx, fy) = handle.anchor();
        Some(gpui::point(origin.x + gpui::px((x + w * fx) as f32), origin.y + gpui::px((y + h * fy) as f32)))
    }

    /// The press takes the frame's handle under it, if one is.
    pub fn grab_frame(&mut self, at: Point<Pixels>, cx: &Context<Self>) -> Option<Held> {
        let rect = self.frame_rect()?;
        let (image, origin) = (self.image_frame(cx)?, geom::get("canvas")?.origin);
        let p = (f64::from(at.x - origin.x), f64::from(at.y - origin.y));
        let handle = crate::ds::frame::handle_at(handles::shown(rect, image), p)?;
        self.store.hold();
        Some(Held { handle, from: rect, before: self.settings().geometry, size: (image.2, image.3), at, spent: false })
    }

    /// The handle held moved to `at`: the frame laid there, the photo shown whole staying as it is.
    pub fn drag_frame(&mut self, h: Held, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(scan), Some(armed)) = (self.scan(cx).filter(|_| !h.spent), self.armed()) else { return };
        let by = (f64::from(at.x - h.at.x), f64::from(at.y - h.at.y));
        if let Some(next) = dragged(self.settings(), armed, h.handle, handles::apply(h.handle, h.from, h.size, by), scan) {
            self.store.apply(Command::Write(Box::new(next)));
            cx.notify();
        }
    }

    /// The drag ended: one step, written once the photo rests.
    pub fn release_frame(&mut self, cx: &mut Context<Self>) {
        self.store.release();
        self.write_at_rest(cx);
        cx.notify();
    }

    /// Escape in a drag: the framing back where the press found it; whether a frame was held.
    pub fn cancel_frame(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Hold::Frame(h)) = self.editor.hold.as_mut().filter(|h| matches!(h, Hold::Frame(f) if !f.spent)) else { return false };
        h.spent = true;
        let before = h.before;
        let back = PipelineSettings { geometry: before, ..self.settings().clone() };
        self.store.apply(Command::Write(Box::new(back)));
        cx.notify();
        true
    }

    /// An arrow moves the frame as a drag does, ⇧ ten times as far, ⌥ its right and bottom edges; whether a frame took it.
    pub fn nudge_frame(&mut self, key: &str, shift: bool, option: bool, cx: &mut Context<Self>) -> bool {
        let (Some(rect), Some(armed), Some((handle, by))) = (self.frame_rect(), self.armed(), handles::arrow(key, shift, option)) else { return false };
        let (Some(image), Some(scan)) = (self.image_frame(cx), self.scan(cx)) else { return true };
        if let Some(next) = dragged(self.settings(), armed, handle, handles::apply(handle, rect, (image.2, image.3), by), scan) {
            self.command(Command::Write(Box::new(next)), cx);
        }
        true
    }

    /// The frame drawn: the outside veiled, its border, the crop's thirds, a cursor at each handle, the handle held or
    /// under the hand lit, and while a crop's handle is held its size in pixels over it.
    pub fn frame_marks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(rect) = self.frame_rect() else { return Vec::new() };
        let (Some(image), Some(bounds)) = (self.image_frame(cx), geom::get("canvas")) else { return Vec::new() };
        let shown = handles::shown(rect, image);
        let held = match self.editor.hold {
            Some(Hold::Frame(h)) => Some(h.handle),
            _ => None,
        };
        let crop = self.armed() == Some(Armed::Crop);
        let room = (f64::from(bounds.size.width), f64::from(bounds.size.height));
        let mut marks = crate::ds::frame::marks(shown, room, crop, held.or(self.editor.gesture.over), held.is_some());
        let full = self.canvas.read(cx).shown.as_ref().map(|s| s.full);
        if let (Some(full), true, true) = (full, held.is_some(), crop) {
            let (w, h) = self.settings().geometry.kept_pixels(full);
            marks.push(size_badge(format!("{w:.0} × {h:.0}"), shown, room));
        }
        if self.editor.gesture.keys && held.is_none() {
            let k = oni_engine::platform::keys(oni_engine::platform::Platform::THIS);
            let told = if crop {
                tr!("Arrows move the crop, {option}-arrows its right or bottom edge, {shift} ten times as far. Return keeps it.", option = k.option, shift = k.shift)
            } else {
                tr!("Arrows move the measuring window, {option}-arrows its right or bottom edge, {shift} ten times as far. Return applies it.", option = k.option, shift = k.shift)
            };
            marks.push(badge(told.to_string(), (room.0 / 2.0, f64::from(theme::KEYS_HINT_TOP))));
        }
        marks
    }

    /// The frame's handle under the hand, kept while no button is down, so its marks light before the press.
    pub fn hover_frame(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let over = (|| {
            let (rect, image, origin) = (self.frame_rect()?, self.image_frame(cx)?, geom::get("canvas")?.origin);
            crate::ds::frame::handle_at(handles::shown(rect, image), (f64::from(at.x - origin.x), f64::from(at.y - origin.y)))
        })();
        if over != self.editor.gesture.over {
            self.editor.gesture.over = over;
            cx.notify();
        }
    }
}

/// The crop's size over its frame's top middle, kept inside the canvas.
fn size_badge(text: String, (x, y, w, _): (f64, f64, f64, f64), (cw, ch): (f64, f64)) -> AnyElement {
    let (margin, rise) = (f64::from(theme::BADGE_MARGIN), f64::from(theme::BADGE_RISE));
    badge(text, ((x + w / 2.0).clamp(margin, (cw - margin).max(margin)), (y - rise).clamp(rise, (ch - rise).max(rise))))
}

/// A badge of `text` centred on `(bx, by)` on the canvas.
fn badge(text: String, (bx, by): (f64, f64)) -> AnyElement {
    let badge = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS / 2.0)).rounded(theme::radius_badge()).bg(c(theme::FLAT)).whitespace_nowrap();
    let badge = badge.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT)).child(text);
    let anchor = div().absolute().left(px(bx.round() as f32)).top(px(by.round() as f32)).w(px(0.0)).h(px(0.0)).flex().items_center().justify_center();
    anchor.child(badge).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use oni_settings::frame::AspectRatio;

    const SCAN: (f64, f64) = (6000.0, 4000.0);

    #[test]
    fn a_corner_of_the_crop_dragged_holds_its_ratio_about_the_opposite_corner() {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.geometry.ratio = Some(AspectRatio::Square);
        s.geometry.crop = Rect { x: 0.2, y: 0.2, width: 0.4, height: 0.6 };
        let proposed = handles::apply(Handle::BottomRight, s.geometry.crop, (600.0, 400.0), (60.0, 0.0));
        let next = dragged(&s, Armed::Crop, Handle::BottomRight, proposed, SCAN).expect("the frame moves");
        let c = next.geometry.crop;
        assert!((c.x - 0.2).abs() < 1e-9 && (c.y + c.height - 0.8).abs() < 1e-9, "{c:?}");
        let px = next.geometry.cropped_pixel_size(SCAN);
        assert!((px.0 - px.1).abs() < 1e-6, "square: {px:?}");
        // Twin: a drag that ends where it began, on a frame already square, lays nothing.
        assert!(dragged(&next, Armed::Crop, Handle::Body, c, SCAN).is_none());
    }

    #[test]
    fn the_window_dragged_past_the_photo_stays_on_it_and_leaves_the_crop() {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.geometry.propose_measure_window(false);
        let past = Rect { x: 0.9, y: 0.9, width: 0.5, height: 0.5 };
        let next = dragged(&s, Armed::Window, Handle::Body, past, SCAN).expect("dragged");
        let held = next.geometry.measure_window.expect("a window");
        assert!(held.x + held.width <= 1.0 && held.y + held.height <= 1.0, "held on the photo: {held:?}");
        assert_eq!(next.geometry.crop, s.geometry.crop);
        // Twin: the brush frames nothing.
        assert!(dragged(&s, Armed::Brush, Handle::Body, past, SCAN).is_none());
    }
}
