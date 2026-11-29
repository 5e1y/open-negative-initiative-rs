//! What stands in for a photo as it opens, in the frame after the key: its RAW's own JPEG framed as the photo is, read
//! ahead with its neighbours' decodes, else ONI's thumbnail; ONI's render dissolves over it as it lands.

use super::*;

/// The longest side a JPEG is framed at: a 5K canvas reads it a little soft, for a quarter of a second.
const STAND_IN_SIDE: usize = 2560;

impl Ctl {
    /// `path`'s stand-in laid on the canvas as it opens: its JPEG where one is kept under its framing, else its
    /// thumbnail, a RAW's JPEG then read for its next opening and laid where no thumbnail stands. None while the view is
    /// zoomed, where the photo's place is the zoom's. Whether the canvas is laid here, so the opening lays nothing more.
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
            self.blank_canvas();
            self.stand(Image::from_rgba8(kept.pixels.clone()), path);
            self.lay(None, (kept.pixels.width() as usize, kept.pixels.height() as usize));
            return true;
        }
        self.show_thumbnail(path);
        let thumbnail = canvas.get_frame();
        if thumbnail.size().width > 0 {
            self.stand(thumbnail, path);
        } else {
            canvas.set_stand_in(Image::default());
        }
        let Some(side) = self.stand_in_side().filter(|_| oni_decode::decodes_via_mosaic(Path::new(path))) else { return true };
        let path = path.to_string();
        std::thread::spawn(move || {
            let made = framed_stand_in(&path, side, screen, &geometry);
            with_shell(move |c| c.stand_in_read(&path, made));
        });
        true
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

    /// `path`'s JPEG read: kept for its next opening, and laid now where the photo still opens on no picture.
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
            s.open_path() == Some(path) && s.frame.as_ref().is_some_and(|f| f.requests.rendered == 0)
        };
        let bare = self.window().is_some_and(|w| w.global::<Canvas>().get_frame().size().width == 0);
        if waiting && bare {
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
    let full = oni_decode::full_size(Path::new(path))?.0 as f64;
    let (rgba, w, h) = crate::scans::stand_in(Path::new(path), side, screen, geometry, full)?;
    let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, w as u32, h as u32);
    Some(render::StandIn { geometry: *geometry, pixels })
}
