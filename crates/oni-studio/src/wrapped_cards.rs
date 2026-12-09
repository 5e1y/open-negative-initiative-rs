//! WRAPPED's cards, as the app's: each scene taken off the window's own picture under the brand's band, laid at a
//! story's size, 1080 by 1920, and written as a JPEG into the year's folder in Downloads, a card saved again replaced.

use crate::studio::Studio;
use crate::wrapped_view::frame_laid;
use gpui::{Context, Pixels, Size, Window};
use oni_engine::wrapped::share;
use oni_i18n::{tr, trn};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Time for the scene laid to be drawn before its picture is taken.
const LAID: Duration = Duration::from_millis(150);

/// The frame cut out of the window's picture, `width` pixels wide over a window `room` large, at a story's size.
fn card(rgba: Vec<u8>, (width, height): (u32, u32), room: Size<Pixels>) -> Option<Vec<u8>> {
    let scale = width as f32 / f32::from(room.width);
    let (u, (x, y)) = frame_laid(room);
    let (fw, fh) = (crate::wrapped_view::FRAME.0 * u, crate::wrapped_view::FRAME.1 * u);
    let shot = image::RgbaImage::from_raw(width, height, rgba)?;
    let cut = |v: f32| (v * scale).round().max(0.0) as u32;
    let framed = image::imageops::crop_imm(&shot, cut(x), cut(y), cut(fw).min(width), cut(fh).min(height)).to_image();
    let (w, h) = share::CARD;
    let laid = image::imageops::resize(&framed, w as u32, h as u32, image::imageops::FilterType::Lanczos3);
    share::jpeg(laid.as_raw(), w, h)
}

fn write(folder: &Path, name: String, jpeg: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = folder.join(name);
    std::fs::write(&path, jpeg).map_err(|e| e.to_string())?;
    Ok(path)
}

impl Studio {
    /// The scene shown's card, or every scene's in turn, the story coming back to its scene after; then shown in the
    /// Finder and said under the keys.
    pub fn save_wrapped(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.scenes.is_empty() || w.sharing {
            return;
        }
        let scenes: Vec<usize> = if all { (0..w.scenes.len()).collect() } else { vec![w.at] };
        let (back, year) = (w.at, w.year);
        w.sharing = true;
        w.said = Some(tr("Saving your cards…").into());
        let held = w.hold();
        cx.notify();
        let folder = share::folder(&oni_engine::system::downloads(), year);
        cx.spawn_in(window, async move |this, cx| {
            let mut saved: Result<Vec<PathBuf>, String> = Ok(Vec::new());
            for i in scenes {
                let Ok(room) = this.update_in(cx, |this, window, cx| {
                    this.wrapped.at = i;
                    cx.notify();
                    window.viewport_size()
                }) else {
                    return;
                };
                cx.background_executor().timer(LAID).await;
                let (tx, rx) = futures::channel::oneshot::channel();
                crate::shot::grab(move |w, h, rgba| drop(tx.send(card(rgba, (w, h), room))));
                let _ = this.update(cx, |_, cx| cx.notify());
                let jpeg = rx.await.ok().flatten().ok_or_else(|| String::from("no picture"));
                saved = saved.and_then(|mut s| jpeg.and_then(|j| write(&folder, share::file_name(year, i), &j)).map(|p| s.push(p)).map(|_| s));
                if saved.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                let w = &mut this.wrapped;
                (w.at, w.sharing) = (back, false);
                w.resume(held);
                w.said = Some(match &saved {
                    Ok(saved) => {
                        if std::env::var_os("ONI_STUDIO_STEPS").is_none() {
                            match saved.as_slice() {
                                [one] => oni_engine::system::reveal(one),
                                _ => oni_engine::system::show_folder(&folder),
                            }
                        }
                        let cards = trn("{n} card saved", "{n} cards saved", saved.len() as u64);
                        oni_i18n::tr!("{cards} in Downloads, in {folder}", cards = cards, folder = oni_i18n::named(&share::folder_name(year)))
                    }
                    Err(e) => oni_i18n::tr!("The cards cannot be saved: {e}", e = e),
                });
                cx.notify();
            });
        })
        .detach();
    }
}
