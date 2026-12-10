//! WRAPPED's cards, as the app's: each scene taken off the window's own picture under the brand's band, laid at a
//! story's size, 1080 by 1920, and written as a JPEG into the year's folder in Downloads, a card saved again replaced,
//! or laid on the clipboard to paste where it is posted.

use crate::studio::Studio;
use crate::wrapped_view::frame_laid;
use gpui::{ClipboardItem, Context, Image, ImageFormat, Pixels, Size, Window};
use oni_engine::wrapped::share;
use oni_i18n::{tr, trn};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Time for the scene laid to be drawn before its picture is taken.
const LAID: Duration = Duration::from_millis(150);

/// The frame cut out of the window's picture, `width` pixels wide over a window `room` large, at a story's size.
fn card(rgba: Vec<u8>, (width, height): (u32, u32), room: Size<Pixels>) -> Option<image::RgbaImage> {
    let scale = width as f32 / f32::from(room.width);
    let (u, (x, y)) = frame_laid(room);
    let (fw, fh) = (crate::wrapped_view::FRAME.0 * u, crate::wrapped_view::FRAME.1 * u);
    let shot = image::RgbaImage::from_raw(width, height, rgba)?;
    let cut = |v: f32| (v * scale).round().max(0.0) as u32;
    let framed = image::imageops::crop_imm(&shot, cut(x), cut(y), cut(fw).min(width), cut(fh).min(height)).to_image();
    let (w, h) = share::CARD;
    Some(image::imageops::resize(&framed, w as u32, h as u32, image::imageops::FilterType::Lanczos3))
}

fn write(folder: &Path, name: String, jpeg: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let path = folder.join(name);
    std::fs::write(&path, jpeg).map_err(|e| e.to_string())?;
    Ok(path)
}

/// What becomes of the cards taken: written to Downloads, or the one laid on the clipboard.
#[derive(Clone, Copy, PartialEq)]
enum Taken {
    Saved,
    Copied,
}

impl Studio {
    /// The scene shown's card, or every scene's in turn; then shown in the Finder and said beside the keys.
    pub fn save_wrapped(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let w = &self.wrapped;
        let scenes: Vec<usize> = if all { (0..w.scenes.len()).collect() } else { vec![w.at] };
        self.take_cards(scenes, Taken::Saved, window, cx);
    }

    /// One card picked among those laid out, saved alone.
    pub fn save_card(&mut self, scene: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.take_cards(vec![scene], Taken::Saved, window, cx);
    }

    /// The scene shown's card on the clipboard, to paste where it is posted.
    pub fn copy_wrapped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.wrapped.at;
        self.take_cards(vec![at], Taken::Copied, window, cx);
    }

    /// Each scene laid alone under the brand's band and taken off the window, the story coming back to where it was.
    fn take_cards(&mut self, scenes: Vec<usize>, taken: Taken, window: &mut Window, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.scenes.is_empty() || w.sharing || w.board && taken == Taken::Copied {
            return;
        }
        let (back, year, board) = (w.at, w.year, w.board);
        (w.sharing, w.board) = (true, false);
        w.said = (taken == Taken::Saved).then(|| tr("Saving your cards…").into());
        let held = w.hold();
        cx.notify();
        let folder = share::folder(&oni_engine::system::downloads(), year);
        cx.spawn_in(window, async move |this, cx| {
            let mut cards: Result<Vec<(usize, image::RgbaImage)>, String> = Ok(Vec::new());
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
                let card = rx.await.ok().flatten().ok_or_else(|| String::from("no picture"));
                cards = cards.and_then(|mut c| card.map(|p| c.push((i, p))).map(|_| c));
                if cards.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                let w = &mut this.wrapped;
                (w.at, w.sharing, w.board) = (back, false, board);
                w.resume(held);
                w.said = Some(match taken {
                    Taken::Saved => saved(cards, &folder, year),
                    Taken::Copied => match cards.as_ref().ok().and_then(|c| c.first()) {
                        Some((i, card)) => match share::tiff(card.as_raw(), share::CARD.0, share::CARD.1) {
                            Some(tiff) => {
                                // A scripted run leaves the person's clipboard as it was.
                                match std::env::var_os("ONI_STUDIO_STEPS") {
                                    Some(_) => w.copied = Some(*i),
                                    None => cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Tiff, tiff))),
                                }
                                tr("Card copied: paste it where you post.").into()
                            }
                            None => oni_i18n::tr!("The card cannot be copied: {e}", e = tr("the card cannot be encoded")),
                        },
                        None => oni_i18n::tr!("The card cannot be copied: {e}", e = cards.err().unwrap_or_default()),
                    },
                });
                cx.notify();
            });
        })
        .detach();
    }
}

/// The cards written as JPEGs into the year's folder, shown in the Finder, and what is said of them.
fn saved(cards: Result<Vec<(usize, image::RgbaImage)>, String>, folder: &Path, year: i32) -> String {
    let written = cards.and_then(|cards| {
        let jpeg = |c: &image::RgbaImage| share::jpeg(c.as_raw(), share::CARD.0, share::CARD.1).ok_or_else(|| String::from("no JPEG"));
        cards.iter().map(|(i, c)| jpeg(c).and_then(|j| write(folder, share::file_name(year, *i), &j))).collect::<Result<Vec<_>, _>>()
    });
    match written {
        Ok(written) => {
            if std::env::var_os("ONI_STUDIO_STEPS").is_none() {
                match written.as_slice() {
                    [one] => oni_engine::system::reveal(one),
                    _ => oni_engine::system::show_folder(folder),
                }
            }
            let cards = trn("{n} card saved", "{n} cards saved", written.len() as u64);
            oni_i18n::tr!("{cards} in Downloads, in {folder}", cards = cards, folder = oni_i18n::named(&share::folder_name(year)))
        }
        Err(e) => oni_i18n::tr!("The cards cannot be saved: {e}", e = e),
    }
}
