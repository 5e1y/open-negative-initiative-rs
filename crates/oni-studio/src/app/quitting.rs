//! A quit that would lose work asks first: an export under way, or settings a disk refused or has not taken. Cancel
//! keeps the app open and holds Escape; no key answers Quit Anyway, so a stray Return discards nothing.

use crate::studio::Studio;
use gpui::{App, Context, PromptButton, PromptLevel, Window};
use oni_i18n::{tr, trn};
use std::sync::atomic::Ordering;

/// ⌘Q: the window asked as its close is, the app ending at once when it shows none.
pub fn asked(cx: &mut App) {
    let Some(w) = cx.windows().first().and_then(|w| w.downcast::<Studio>()) else { return cx.quit() };
    let _ = w.update(cx, |s, window, cx| {
        if s.may_close(window, cx) {
            cx.quit();
        }
    });
}

impl Studio {
    /// What a quit would lose past `failure`, the open photo's last write refused, as its question's title and message;
    /// none when it loses nothing.
    pub fn close_question(&self, failure: Option<String>) -> Option<(String, String)> {
        if self.export.running.as_ref().is_some_and(|stop| !stop.load(Ordering::Relaxed)) {
            let (done, total) = self.export.written;
            let message = oni_i18n::tr!("{done} of {total} photos are written. Quitting now stops the export, and the photos left are not written.", done = done, total = total);
            return Some((tr("An export is under way").into(), message));
        }
        let unsaved = self.store.unsaved();
        let refused = failure.or_else(|| self.store.refused().map(str::to_owned)).or_else(|| unsaved.first().map(|u| u.message.clone()))?;
        let n = unsaved.len().max(1) as u64;
        let then = trn("Quitting now loses the latest settings of this photo.", "Quitting now loses the latest settings of {n} photos.", n);
        let cancel = tr("Cancel to keep the app open and fix the problem \u{2014} for instance by freeing space or reconnecting the volume the originals live on.");
        Some((tr("Your latest settings could not be saved").into(), format!("{refused}\n\n{then} {cancel}")))
    }

    /// The window may close: the typing and the open photo's edits written first, then a question where the quit would
    /// lose work, Quit Anyway stopping an export and ending the app.
    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((title, message)) = self.close_asks(cx) else { return true };
        let answers = [PromptButton::cancel(tr("Cancel")), PromptButton::new(tr("Quit Anyway"))];
        let answer = window.prompt(PromptLevel::Warning, &title, Some(&message), &answers, cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(1) {
                let _ = this.update(cx, |this, cx| {
                    if let Some(stop) = this.export.running.take() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    cx.quit();
                });
            }
        })
        .detach();
        false
    }

    /// The typing and the open photo's edits written, then what a quit would lose, its title kept for a check.
    pub fn close_asks(&mut self, cx: &mut Context<Self>) -> Option<(String, String)> {
        let failure = self.closing(cx);
        let asked = self.close_question(failure);
        self.close_asked = asked.as_ref().map(|(title, _)| title.clone());
        asked
    }
}
