//! A quit that would lose work asks first: an export under way, a gesture on a disk that does not end, or settings a
//! disk refused or has not taken. A gesture under way is waited for, the window live; Cancel keeps the app open and
//! holds Escape; no key answers Quit Anyway, so a stray Return discards nothing.

use crate::studio::Studio;
use gpui::{App, Context, PromptButton, PromptLevel, Window};
use oni_i18n::{tr, trn};
use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// How long a gesture on the disk may run past a close before its disk is taken for one that does not answer.
const UNANSWERED: Duration = Duration::from_secs(2);

thread_local! {
    /// A close waits for the gesture on the disk, the window live: `Some(true)` once the hand chose to wait for it.
    static WAITING: Cell<Option<bool>> = const { Cell::new(None) };
}

/// A close's question: its title and message, and whether its Cancel waits for the gesture on the disk.
pub struct Question {
    pub title: String,
    pub message: String,
    waits: bool,
}

impl Question {
    fn new(title: &str, message: String) -> Question {
        Question { title: title.to_string(), message, waits: false }
    }
}

/// ⌘Q: the window asked as its close is, the app ending at once when it shows none.
pub fn asked(cx: &mut App) {
    let Some(w) = cx.windows().first().and_then(|w| w.downcast::<Studio>()) else { return cx.quit() };
    let _ = w.update(cx, |s, window, cx| {
        if s.may_close(window, cx) {
            cx.quit();
        }
    });
}

/// A gesture on the disk ended: a close that waited for it is asked again.
pub fn close_goes_on(cx: &mut App) {
    if WAITING.get().is_some() {
        cx.defer(asked);
    }
}

/// What quitting would leave halfway of a gesture on the disk run past `UNANSWERED` since `since`, `photos` named.
fn halfway(gesture: &str, photos: &[String], since: Instant) -> Option<String> {
    if since.elapsed() < UNANSWERED {
        return None;
    }
    let named: Vec<String> = photos.iter().map(|p| oni_i18n::named(&oni_library::paths::name(p))).collect();
    Some(oni_i18n::tr!(
        "“{gesture}” waits for a disk that is not answering: quitting now may leave {photos} halfway.",
        gesture = gesture,
        photos = named.join(", ")
    ))
}

impl Studio {
    /// What a quit would lose past `failure`, the open photo's last write refused, as its question's title and message;
    /// none when it loses nothing or waits for a gesture on the disk. A gesture past `UNANSWERED` is asked about with
    /// every setting a quit would lose besides, so Quit Anyway names all it drops.
    pub fn close_question(&self, failure: Option<String>) -> Option<Question> {
        if self.export.running.as_ref().is_some_and(|stop| !stop.load(Ordering::Relaxed)) {
            let (done, total) = self.export.written;
            let message = oni_i18n::tr!("{done} of {total} photos are written. Quitting now stops the export, and the photos left are not written.", done = done, total = total);
            return Some(Question::new(tr("An export is under way"), message));
        }
        let unsaved = self.store.unsaved();
        let refused = failure.or_else(|| self.store.refused().map(str::to_owned)).or_else(|| unsaved.first().map(|u| u.message.clone()));
        let n = unsaved.len().max(1) as u64;
        let lost = refused.map(|refused| {
            let then = trn("Quitting now loses the latest settings of this photo.", "Quitting now loses the latest settings of {n} photos.", n);
            format!("{refused}\n\n{then}")
        });
        if let (Some(gesture), Some((photos, since))) = (&self.disk_busy, crate::library::disk_gate::flying()) {
            let said = halfway(gesture, &photos, since)?;
            let waits = tr("Quit Anyway loses them. Cancel waits for the disk: ONI quits as soon as they are written.");
            let message = lost.map_or_else(|| format!("{said}\n\n{waits}"), |lost| format!("{said}\n\n{lost}\n\n{waits}"));
            return Some(Question { waits: true, ..Question::new(tr("A disk is not answering"), message) });
        }
        let cancel = tr("Cancel to keep the app open and fix the problem \u{2014} for instance by freeing space or reconnecting the volume the originals live on.");
        Some(Question::new(tr("Your latest settings could not be saved"), format!("{} {cancel}", lost?)))
    }

    /// The window may close: the typing and the open photo's edits written first, a gesture on the disk waited for, then
    /// a question where the quit would lose work, Quit Anyway stopping an export and ending the app.
    pub fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Question { title, message, waits }) = self.close_asks(cx) else { return !self.close_waits(cx) };
        let answers = [PromptButton::cancel(tr("Cancel")), PromptButton::new(tr("Quit Anyway"))];
        let answer = window.prompt(PromptLevel::Warning, &title, Some(&message), &answers, cx);
        cx.spawn(async move |this, cx| {
            let quits = answer.await == Ok(1);
            let _ = this.update(cx, |this, cx| this.close_answered(quits, waits, cx));
        })
        .detach();
        false
    }

    /// A close's question answered: Quit Anyway stops an export and ends the app; Cancel on a disk that does not answer
    /// waits for it, the app quitting once the gesture ends, and a close the hand asks meanwhile asks again.
    fn close_answered(&mut self, quits: bool, waits: bool, cx: &mut Context<Self>) {
        if quits {
            if let Some(stop) = self.export.running.take() {
                stop.store(true, Ordering::Relaxed);
            }
            return cx.quit();
        }
        WAITING.set(waits.then_some(true));
        if waits && self.disk_busy.is_none() {
            close_goes_on(cx);
        }
    }

    /// A close asked and its question answered Cancel, as a scripted step does.
    pub fn close_cancelled(&mut self, cx: &mut Context<Self>) {
        if let Some(q) = self.close_asks(cx) {
            self.close_answered(false, q.waits, cx);
        }
    }

    /// Whether the close waits for the gesture on the disk, the window live: asked again as it ends, or once it has run
    /// `UNANSWERED`, when its disk is taken for one that does not answer.
    fn close_waits(&mut self, cx: &mut Context<Self>) -> bool {
        if self.disk_busy.is_none() {
            WAITING.set(None);
            return false;
        }
        if WAITING.replace(Some(WAITING.get().unwrap_or(false))).is_none() {
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(UNANSWERED).await;
                if WAITING.get() == Some(false) {
                    cx.update(asked);
                }
            })
            .detach();
        }
        true
    }

    /// The typing and the open photo's edits written, then what a quit would lose, its title kept for a check.
    pub fn close_asks(&mut self, cx: &mut Context<Self>) -> Option<Question> {
        let failure = self.closing(cx);
        let asked = self.close_question(failure);
        self.close_asked = asked.as_ref().map(|q| q.title.clone());
        asked
    }
}
