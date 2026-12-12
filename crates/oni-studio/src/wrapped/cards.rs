//! WRAPPED's cards: each scene laid alone at a story's size, 1080 by 1920, taken off the window's own picture a
//! window's worth at a time, and written as a JPEG into the year's folder in Downloads, a card saved again replaced,
//! or laid on the clipboard to paste where it is posted.

use crate::studio::Studio;
use crate::wrapped::frame::FRAME;
use crate::wrapped::story::Card;
use gpui::{ClipboardItem, Context, Image, ImageFormat, Window};
use oni_engine::wrapped::share::{self, CARD};
use oni_i18n::{tr, trn};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Time for the card laid to be drawn before its picture is taken.
const LAID: Duration = Duration::from_millis(150);

/// Each taking's number, so one the story dropped never lays nor writes a card past another begun after it.
static TAKES: AtomicUsize = AtomicUsize::new(1);

/// The frame's units at `scale` pixels a point that lay a card's width on the card's own pixels.
fn card_unit(scale: f32) -> f32 {
    CARD.0 as f32 / scale / FRAME.0
}

/// The windows' worths a card is taken in, row by row, from a window `room` points large at `scale` pixels a point:
/// each one's corner in the card's pixels, and the card's corner in the window then, in whole points.
fn tiles((width, height): (f32, f32), scale: f32) -> Vec<((usize, usize), (f32, f32))> {
    let (across, down) = (width.floor(), height.floor());
    let step = ((across * scale).round() as usize, (down * scale).round() as usize);
    if step.0 == 0 || step.1 == 0 {
        return Vec::new();
    }
    let rows = (0..CARD.1.div_ceil(step.1)).flat_map(|j| (0..CARD.0.div_ceil(step.0)).map(move |i| (i, j)));
    rows.map(|(i, j)| ((i * step.0, j * step.1), (-(i as f32) * across, -(j as f32) * down))).collect()
}

/// The window's picture `shot`, `(width, height)` pixels, laid into the card at `origin`, what falls outside either
/// left out.
fn lay(card: &mut [u8], origin: (usize, usize), shot: &[u8], (width, height): (usize, usize)) {
    let across = width.min(CARD.0.saturating_sub(origin.0));
    let down = height.min(CARD.1.saturating_sub(origin.1)).min(shot.len() / (width * 4).max(1));
    for row in 0..down {
        let (from, to) = (row * width * 4, ((origin.1 + row) * CARD.0 + origin.0) * 4);
        card[to..to + across * 4].copy_from_slice(&shot[from..from + across * 4]);
    }
}

/// What becomes of the cards taken: written to Downloads, or the one laid on the clipboard.
#[derive(Clone, Copy, PartialEq)]
enum Taken {
    Saved,
    Copied,
}

/// The cards taken, each with its scene, in RGBA at the card's size.
type Cards = Result<Vec<(usize, Vec<u8>)>, String>;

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

    /// `card` laid for the window's picture while taking `take` still stands; whether it does.
    fn lay_card(&mut self, take: usize, card: Option<Card>, cx: &mut Context<Self>) -> bool {
        let w = &mut self.wrapped;
        if w.sharing != Some(take) {
            return false;
        }
        w.card = card;
        cx.notify();
        true
    }

    /// Each scene laid alone at the card's size and taken off the window, the story holding where it was; the
    /// story closed meanwhile, nothing is written.
    fn take_cards(&mut self, scenes: Vec<usize>, taken: Taken, window: &mut Window, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.scenes.is_empty() || w.sharing.is_some() || w.board && taken == Taken::Copied {
            return;
        }
        let take = TAKES.fetch_add(1, Ordering::Relaxed);
        let (year, board) = (w.year, w.board);
        (w.sharing, w.board) = (Some(take), false);
        w.said = (taken == Taken::Saved).then(|| tr("Saving your cards…").into());
        w.rerun(crate::ds::motion::now());
        cx.notify();
        let folder = share::folder(&oni_engine::system::downloads(), year);
        cx.spawn_in(window, async move |this, cx| {
            let mut cards: Cards = Ok(Vec::new());
            for scene in scenes {
                // A card is laid once its scene's photos are developed as large as it draws them.
                while this.update(cx, |this, _| this.wrapped.sharing == Some(take) && this.wrapped.owes(scene)).unwrap_or(false) {
                    cx.background_executor().timer(LAID).await;
                }
                let Ok((room, scale)) = this.update_in(cx, |_, window, _| (window.viewport_size(), window.scale_factor())) else { return };
                let mut card = vec![0u8; CARD.0 * CARD.1 * 4];
                for (origin, at) in tiles((f32::from(room.width), f32::from(room.height)), scale) {
                    let laid = Card { scene, u: card_unit(scale), at };
                    if !this.update(cx, |this, cx| this.lay_card(take, Some(laid), cx)).unwrap_or(false) {
                        return;
                    }
                    cx.background_executor().timer(LAID).await;
                    let (tx, rx) = futures::channel::oneshot::channel();
                    crate::scripting::shot::grab(move |w, h, rgba| drop(tx.send((w as usize, h as usize, rgba))));
                    let _ = this.update(cx, |_, cx| cx.notify());
                    let shot = rx.await;
                    // The picture drawn counts only while the taking still stands once it is drawn.
                    if !this.update(cx, |this, _| this.wrapped.sharing == Some(take)).unwrap_or(false) {
                        return;
                    }
                    match shot {
                        Ok((w, h, shot)) => lay(&mut card, origin, &shot, (w, h)),
                        Err(_) => cards = Err(String::from("no picture")),
                    }
                }
                cards = cards.map(|mut c| {
                    c.push((scene, card));
                    c
                });
                if cards.is_err() {
                    break;
                }
            }
            let back = this.update(cx, |this, cx| {
                let w = &mut this.wrapped;
                if w.sharing != Some(take) {
                    return false;
                }
                (w.sharing, w.card, w.board) = (None, None, board);
                w.rerun(crate::ds::motion::now());
                cx.notify();
                true
            });
            if !back.unwrap_or(false) {
                return;
            }
            let said = match taken {
                Taken::Saved => {
                    let each = |c: Vec<(usize, Vec<u8>)>| c.into_iter().map(|(i, card)| (i, on_srgb(card))).collect();
                    cx.background_executor().spawn(async move { saved(cards.map(each), &folder, year) }).await
                }
                Taken::Copied => {
                    let first = cards.and_then(|c| c.into_iter().next().ok_or_else(|| String::from("no picture")));
                    let tiff = cx.background_executor().spawn(async move { first.map(|(i, card)| (i, share::tiff(&on_srgb(card), CARD.0, CARD.1))) });
                    let tiff = tiff.await;
                    match tiff {
                        Ok((i, Some(tiff))) => {
                            // A scripted run leaves the person's clipboard as it was.
                            let _ = this.update(cx, |this, cx| match std::env::var_os("ONI_STUDIO_STEPS") {
                                Some(_) => this.wrapped.copied = Some(i),
                                None => cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Tiff, tiff))),
                            });
                            tr("Card copied: paste it where you post.").into()
                        }
                        Ok((_, None)) => oni_i18n::tr!("The card cannot be copied: {e}", e = tr("the card cannot be encoded")),
                        Err(e) => oni_i18n::tr!("The card cannot be copied: {e}", e = e),
                    }
                }
            };
            let _ = this.update(cx, |this, cx| {
                if this.wrapped.shown && this.wrapped.year == year {
                    this.wrapped.said = Some(said);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// A card as the window drew it, on the screen's primaries, brought to the sRGB its file is read in.
fn on_srgb(card: Vec<u8>) -> Vec<u8> {
    oni_engine::thumbnails::from_screen(card, oni_engine::display::Screen::DisplayP3)
}

/// The cards written as JPEGs into the year's folder, shown in the Finder, and what is said of them.
fn saved(cards: Cards, folder: &Path, year: i32) -> String {
    let written = cards.and_then(|cards| {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        cards.iter().map(|(i, card)| written(card, folder, year, *i)).collect::<Result<Vec<_>, _>>()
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

/// A scene's card encoded and written whole into `folder` under its own name.
fn written(card: &[u8], folder: &Path, year: i32, scene: usize) -> Result<PathBuf, String> {
    let jpeg = share::jpeg(card, CARD.0, CARD.1).ok_or_else(|| tr("the card cannot be encoded").to_string())?;
    let path = folder.join(share::file_name(year, scene));
    oni_settings::atomic::write_atomically(&path, &jpeg).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wrapped::view::frame_laid;
    use gpui::{px, size};

    /// Each card pixel's count of the windows' worths that lay it, each picture `short` pixels shorter than its step.
    fn laid(room: (f32, f32), scale: f32, short: usize) -> Vec<u8> {
        let step = ((room.0.floor() * scale).round() as usize, (room.1.floor() * scale).round() as usize - short);
        let mut card = vec![0u8; CARD.0 * CARD.1 * 4];
        for (origin, _) in tiles(room, scale) {
            let mut once = vec![0u8; CARD.0 * CARD.1 * 4];
            lay(&mut once, origin, &vec![1u8; step.0 * step.1 * 4], step);
            card.iter_mut().zip(once).for_each(|(c, o)| *c += o);
        }
        card
    }

    #[test]
    fn every_pixel_of_a_card_is_taken_once_whatever_the_window() {
        for (room, scale) in [((1600.0, 1000.0), 2.0), ((1440.0, 900.0), 1.0), ((1100.0, 680.0), 2.0), ((1100.5, 680.0), 1.0)] {
            assert!(laid(room, scale, 0).iter().all(|&n| n == 1), "{room:?} at {scale}");
            let corners = tiles(room, scale);
            assert!(corners.iter().all(|(_, (x, y))| x.fract() == 0.0 && y.fract() == 0.0), "whole points: {corners:?}");
        }
        assert_eq!(tiles((1440.0, 900.0), 1.0).len(), 3, "a 1x window takes a card's height in three");
        // Twin: a window's picture a pixel shorter than its step leaves rows of the card untaken.
        assert!(laid((1440.0, 900.0), 1.0, 1).contains(&0));
    }

    #[test]
    fn a_card_is_laid_on_its_own_pixels_never_stretched() {
        for scale in [1.0, 2.0, 3.0] {
            assert_eq!((FRAME.0 * card_unit(scale)).round() * scale, CARD.0 as f32, "at {scale}");
        }
        // Twin: the frame as the strip lays it in a 1440 by 900 window on a 1x screen is 482 pixels across.
        let (u, _) = frame_laid(size(px(1440.0), px(900.0)));
        assert_eq!((FRAME.0 * u).round(), 482.0);
    }
}
