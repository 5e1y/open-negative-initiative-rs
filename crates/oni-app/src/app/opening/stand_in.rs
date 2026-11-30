//! What a photo opens on: its RAW's own JPEG framed as the photo is, read ahead with its neighbours' decodes and laid in
//! the frame after the key, then ONI's render dissolving over it; never an empty canvas, the photo left held meanwhile.

use super::*;

/// The longest side a JPEG is framed at: a 5K canvas reads it a little soft, for a quarter of a second.
const STAND_IN_SIDE: usize = 2560;

impl Ctl {
    /// `path`'s opening on the canvas: its RAW's JPEG where one is kept under its framing, laid in the frame after the
    /// key as its walk plays; else, in the editor, the photo left held whole until its JPEG or its render comes, which
    /// plays the walk then, the next render taking a texture of its own so the one shown stays whole. From the gallery
    /// or zoomed, false: the opening lays its thumbnail as the flight lands. A RAW's JPEG not kept is read off this thread.
    pub(super) fn stand_in_for(self: &Rc<Self>, path: &str) -> bool {
        let Some(w) = self.window() else { return false };
        let canvas = w.global::<Canvas>();
        let (zoomed, screen, geometry, previews) = {
            let s = self.state.borrow();
            (s.viewport.scale.is_some(), s.screen, s.store.settings().geometry, s.previews.clone())
        };
        if zoomed {
            canvas.set_stand_in(Image::default());
            return false;
        }
        if let Some(kept) = previews.lock().ok().and_then(|p| p.stand_in(path, &geometry)) {
            self.walk_now(path);
            self.blank_canvas();
            self.stand(Image::from_rgba8(kept.pixels.clone()), path);
            self.lay(None, (kept.pixels.width() as usize, kept.pixels.height() as usize));
            return true;
        }
        canvas.set_stand_in(Image::default());
        if let Some(side) = self.stand_in_side().filter(|_| oni_decode::decodes_via_mosaic(Path::new(path))) {
            let path = path.to_string();
            std::thread::spawn(move || {
                let made = framed_stand_in(&path, side, screen, &geometry);
                with_shell(move |c| c.stand_in_read(&path, made));
            });
        }
        if w.global::<App>().get_gallery() {
            return false;
        }
        self.state.borrow_mut().gpu.target = None;
        true
    }

    /// The walk the open frame waits to play, played now from the picture the canvas shows.
    pub(in crate::app) fn walk_now(&self, path: &str) {
        let way = self.state.borrow_mut().frame_for(path).and_then(|f| f.walk.take());
        if let Some(way) = way {
            self.walk_aside(way, path);
        }
    }

    /// The side the canvas asks a JPEG at, `STAND_IN_SIDE` at most.
    pub(super) fn stand_in_side(&self) -> Option<usize> {
        self.canvas_size().map(|(w, h)| (w.max(h).round() as usize).min(STAND_IN_SIDE))
    }

    /// `image` standing in for `path` from the next frame, a new stand-in the render's landing dissolves.
    fn stand(&self, image: Image, path: &str) {
        let Some(w) = self.window() else { return };
        let canvas = w.global::<Canvas>();
        canvas.set_stand_in(image);
        canvas.set_stand_in_serial(canvas.get_stand_in_serial() + 1);
        let since = self.state.borrow().opened_at.elapsed().as_secs_f64() * 1000.0;
        crate::timing::line(&format!("the stand-in of {} laid {since:.0} ms after its opening", crate::anonymity::token(path)));
    }

    /// `path`'s JPEG read: kept for its next opening, and laid now, its walk played, where the photo still opens on
    /// no render of its own.
    fn stand_in_read(&self, path: &str, made: Option<render::StandIn>) {
        let Some(made) = made else { return };
        let (width, height) = (made.pixels.width() as usize, made.pixels.height() as usize);
        let image = Image::from_rgba8(made.pixels.clone());
        let previews = self.state.borrow().previews.clone();
        if let Ok(mut p) = previews.lock() {
            p.keep_stand_in(path.to_string(), made);
        }
        let waiting = {
            let s = self.state.borrow();
            s.open_path() == Some(path) && s.frame.as_ref().is_some_and(|f| f.requests.rendered == 0 && !f.failed)
        };
        if waiting {
            self.walk_now(path);
            self.blank_canvas();
            self.stand(image, path);
            self.lay(None, (width, height));
        }
    }

    /// The stand-in let go once its dissolve has run, unless another has stood since.
    pub(in crate::app) fn stand_in_landed(&self) {
        let Some(w) = self.window() else { return };
        let canvas = w.global::<Canvas>();
        let serial = canvas.get_stand_in_serial();
        if canvas.get_stand_in().size().width == 0 || canvas.get_stand_in_landed() == serial {
            return;
        }
        canvas.set_stand_in_landed(serial);
        let weak = w.as_weak();
        slint::Timer::single_shot(DISSOLVED, move || {
            if let Some(w) = weak.upgrade().filter(|w| w.global::<Canvas>().get_stand_in_serial() == serial) {
                w.global::<Canvas>().set_stand_in(Image::default());
            }
        });
    }
}

/// Past the stand-in's dissolve, `Motion.dissolve-in`.
const DISSOLVED: std::time::Duration = std::time::Duration::from_millis(400);

/// `path`'s JPEG framed as its sidecar frames it, at `side` on `screen`; none for a RAW carrying none.
pub(in crate::app) fn framed_stand_in(path: &str, side: usize, screen: crate::display::Screen, geometry: &oni_settings::frame::Geometry) -> Option<render::StandIn> {
    let at = std::time::Instant::now();
    let full = oni_decode::full_size(Path::new(path))?.0 as f64;
    let (rgba, w, h) = crate::scans::stand_in(Path::new(path), side, screen, geometry, full)?;
    let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, w as u32, h as u32);
    let ms = at.elapsed().as_secs_f64() * 1000.0;
    crate::timing::line(&format!("the JPEG of {} read and framed in {ms:.0} ms, {w} px wide", crate::anonymity::token(path)));
    Some(render::StandIn { geometry: *geometry, pixels })
}
