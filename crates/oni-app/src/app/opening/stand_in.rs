//! What stands in for a photo while ONI decodes it: a RAW's own JPEG framed as the photo is, else ONI's thumbnail, at
//! the canvas's size, dissolving into ONI's render as it lands.

use super::*;

impl Ctl {
    /// The stand-in of the photo left let go, then `path`'s where it serves: a photo at fit whose decode is not kept in
    /// memory. A RAW's JPEG is read off this thread, the canvas blank until it lands; any other file stands on its
    /// thumbnail. Whether the canvas is laid here, so the opening lays no thumbnail of its own.
    pub(super) fn stand_in_for(self: &Rc<Self>, path: &str) -> bool {
        let Some(w) = self.window() else { return false };
        let canvas = w.global::<Canvas>();
        canvas.set_stand_in_shown(false);
        canvas.set_stand_in(Image::default());
        let (wanted, screen, geometry) = {
            let s = self.state.borrow();
            let kept = s.frame.as_ref().is_some_and(|f| f.negative.is_some() || s.previews.lock().is_ok_and(|p| p.holds_read(path, &f.reading)));
            (s.viewport.scale.is_none() && !kept, s.screen, s.store.settings().geometry.clone())
        };
        let Some(side) = self.canvas_size().filter(|_| wanted).map(|(cw, ch)| cw.max(ch).round() as usize) else { return false };
        if !oni_decode::decodes_via_mosaic(Path::new(path)) {
            self.stand_on_thumbnail(path);
            return true;
        }
        self.blank_canvas();
        let path = path.to_string();
        std::thread::spawn(move || {
            let full = oni_decode::full_size(Path::new(&path)).map_or(0.0, |(w, _)| w as f64);
            let made = (full > 0.0).then(|| crate::scans::stand_in(Path::new(&path), side, screen, &geometry, full)).flatten();
            with_shell(move |c| c.stand_in_landed(&path, made));
        });
        true
    }

    /// `path`'s thumbnail laid on the canvas and standing in, so ONI's render dissolves over it too.
    fn stand_on_thumbnail(&self, path: &str) {
        self.show_thumbnail(path);
        let Some(w) = self.window() else { return };
        let canvas = w.global::<Canvas>();
        let thumbnail = canvas.get_frame();
        if thumbnail.size().width > 0 {
            canvas.set_stand_in(thumbnail);
            canvas.set_stand_in_shown(true);
        }
    }

    /// `path`'s JPEG laid where its photo will lie, while it is still the open photo and ONI's render has not landed; a
    /// RAW carrying none stands on its thumbnail.
    fn stand_in_landed(&self, path: &str, made: Option<(Vec<u8>, usize, usize)>) {
        let waiting = {
            let s = self.state.borrow();
            s.open_path() == Some(path) && s.frame.as_ref().is_some_and(|f| f.requests.rendered == 0)
        };
        let Some(w) = self.window().filter(|_| waiting) else { return };
        let Some((rgba, width, height)) = made else { return self.stand_on_thumbnail(path) };
        let canvas = w.global::<Canvas>();
        let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, width as u32, height as u32);
        canvas.set_stand_in(Image::from_rgba8(pixels));
        canvas.set_stand_in_shown(true);
        self.lay(None, (width, height));
        let since = self.state.borrow().opened_at.elapsed().as_secs_f64() * 1000.0;
        crate::timing::line(&format!("the stand-in of {} laid {since:.0} ms after its opening", crate::anonymity::token(path)));
    }
}
