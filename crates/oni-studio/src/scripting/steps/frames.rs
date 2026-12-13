//! The frames a shown window lives, given to one others hide: macOS stops the display link of a window covered,
//! minimised or on a sleeping screen, so a scripted run draws and presents what a shown window's frames would.

use super::pointer;
use crate::scripting::shot;
use crate::studio::Studio;
use gpui::{AsyncApp, Subscription, WeakEntity};
use std::time::{Duration, Instant};

/// A display's frame, about 60 Hz.
const FRAME: Duration = Duration::from_millis(16);

/// `ms` waited as a shown window lives it: each frame a hidden window's elements ask (`request_animation_frame`) is
/// drawn, whole, and a picture asked of its next frame is presented.
pub async fn waited(ms: u64, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    let end = Instant::now() + Duration::from_millis(ms);
    let (mut kept, mut presented) = (None, None);
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) {
        cx.background_executor().timer(left.min(FRAME)).await;
        let asked = shot::waiting();
        if !framed(cx) && asked.is_some() && asked != presented {
            (kept, presented) = (displayed(studio, cx), asked);
        }
    }
    drop(kept);
}

/// Every hidden window drawn as a frame would, all its views again; whether the first one is shown.
fn framed(cx: &mut AsyncApp) -> bool {
    cx.update(|cx| {
        let mut shown = true;
        for (i, w) in cx.windows().into_iter().enumerate() {
            let visible = w.update(cx, |_, window, cx| {
                if !window.is_visible() {
                    window.refresh();
                    window.draw(cx).clear(cx);
                }
                window.is_visible()
            });
            shown &= i > 0 || visible.unwrap_or(true);
        }
        shown
    })
}

/// The first window presented as it stands: gpui presents a window others hide only when AppKit displays its layer,
/// which a resize asks for; the hand kept where it stands while the subscription lives.
pub fn displayed(studio: &WeakEntity<Studio>, cx: &mut AsyncApp) -> Option<Subscription> {
    let kept = cx.update(|cx| {
        let w = cx.windows().first().copied()?;
        let resized = w.update(cx, |_, window, cx| {
            let (size, kept) = (window.viewport_size(), pointer::kept(studio, window, cx));
            window.resize(gpui::size(size.width, size.height + gpui::px(1.0)));
            window.resize(size);
            kept
        });
        resized.ok().flatten()
    });
    let _ = studio.update(cx, |_, cx| cx.notify());
    kept
}
