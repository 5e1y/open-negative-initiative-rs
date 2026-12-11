//! The frame on the photo shown whole while Crop shows, the crop's or the measuring window's: drawn with its handles,
//! each move of one laid at once and the drag one step; Escape in a drag puts it back where the press found it.

use crate::ds::geom;
use crate::editor::navigate::Hold;
use crate::editor::tools::Armed;
use crate::studio::Studio;
use gpui::{AnyElement, Context, Pixels, Point};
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

    /// The frame drawn: the outside veiled, its border, the crop's thirds, a cursor at each handle.
    pub fn frame_marks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(rect) = self.frame_rect() else { return Vec::new() };
        let (Some(image), Some(bounds)) = (self.image_frame(cx), geom::get("canvas")) else { return Vec::new() };
        let shown = handles::shown(rect, image);
        crate::ds::frame::marks(shown, (f64::from(bounds.size.width), f64::from(bounds.size.height)), self.armed() == Some(Armed::Crop))
    }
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
