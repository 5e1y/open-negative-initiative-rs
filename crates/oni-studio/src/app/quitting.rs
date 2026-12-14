//! A quit that would lose work asks first: an export under way, a gesture or a sidecar write on a disk that does not
//! answer, or settings a disk refused. A gesture or a write under way is waited for, the window live; Cancel keeps the
//! app open and holds Escape; no key answers Quit Anyway, so a stray Return discards nothing.

use crate::studio::Studio;
use crate::app::asking::Ask;
use gpui::{App, Context};
use oni_i18n::{tr, trn};
use oni_settings::sidecar::writer::{Stall, Writer};
use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// How long a gesture or a sidecar write may run before its disk is taken for one that does not answer.
pub(crate) const UNANSWERED: Duration = Duration::from_secs(2);

thread_local! {
    /// A close waits for the gestures and writes under way, the window live: `Some(true)` once the hand chose to wait.
    static WAITING: Cell<Option<bool>> = const { Cell::new(None) };
}

/// A close's question: its title and message, and whether its Cancel waits for the disk.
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
    let _ = w.update(cx, |s, _window, cx| {
        if s.may_close(cx) {
            cx.quit();
        }
    });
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

/// The writes under way past `UNANSWERED`, the disk silent longest first.
pub(crate) fn silent(writer: Option<&Writer>) -> Vec<Stall> {
    let mut silent: Vec<Stall> = writer.map(Writer::under_way).unwrap_or_default().into_iter().filter(|s| s.since.elapsed() >= UNANSWERED).collect();
    silent.sort_by_key(|s| s.since);
    silent
}

/// What quitting loses on a disk that does not answer: the disk, and the photos whose settings wait for it.
fn lost_on(stall: &Stall) -> String {
    let named: Vec<String> = stall.originals.iter().map(|p| oni_i18n::named(&oni_library::paths::name(&p.to_string_lossy()))).collect();
    let photos = named.join(", ");
    match crate::app::told::disk_name(stall.volume.as_deref()) {
        Some(disk) => oni_i18n::tr!(
            "The disk “{disk}” is not answering, and the latest settings of {photos} are not written yet.",
            disk = oni_i18n::named(&disk),
            photos = photos
        ),
        None => oni_i18n::tr!("The disk is not answering, and the latest settings of {photos} are not written yet.", photos = photos),
    }
}

impl Studio {
    /// What a quit would lose past `failure`, the open photo's last write refused, as its question's title and message;
    /// none when it loses nothing or waits for a gesture or a write still answering. A disk past `UNANSWERED` is asked
    /// about with every setting a quit would lose besides, so Quit Anyway names all it drops.
    pub fn close_question(&self, failure: Option<String>) -> Option<Question> {
        if self.export.running.as_ref().is_some_and(|stop| !stop.load(Ordering::Relaxed)) {
            let (done, total) = self.export.written;
            let message = oni_i18n::tr!("{done} of {total} photos are written. Quitting now stops the export, and the photos left are not written.", done = done, total = total);
            return Some(Question::new(tr("An export is under way"), message));
        }
        if self.close_held() {
            return None;
        }
        let unsaved = self.store.unsaved();
        let refused = failure.or_else(|| self.store.refused().map(str::to_owned)).or_else(|| unsaved.first().map(|u| u.message.clone()));
        let n = unsaved.len().max(1) as u64;
        let lost = refused.map(|refused| {
            let then = trn("Quitting now loses the latest settings of this photo.", "Quitting now loses the latest settings of {n} photos.", n);
            format!("{refused}\n\n{then}")
        });
        let gesture = self.disk_busy.as_ref().zip(crate::library::disk_gate::flying()).and_then(|(g, (photos, since))| halfway(g, &photos, since));
        let unanswered: Vec<String> = gesture.into_iter().chain(silent(self.store.writer()).iter().map(lost_on)).collect();
        if !unanswered.is_empty() {
            let said = unanswered.join("\n");
            let waits = tr("Quit Anyway loses them. Cancel waits for the disk: ONI quits as soon as they are written.");
            let message = lost.map_or_else(|| format!("{said}\n\n{waits}"), |lost| format!("{said}\n\n{lost}\n\n{waits}"));
            return Some(Question { waits: true, ..Question::new(tr("A disk is not answering"), message) });
        }
        let cancel = tr("Cancel to keep the app open and fix the problem \u{2014} for instance by freeing space or reconnecting the volume the originals live on.");
        Some(Question::new(tr("Your latest settings could not be saved"), format!("{} {cancel}", lost?)))
    }

    /// Whether a close waits: a gesture on the disk or a sidecar write under way whose disk still answers.
    pub(crate) fn close_held(&self) -> bool {
        let flying = crate::library::disk_gate::flying().is_none_or(|(_, since)| since.elapsed() < UNANSWERED);
        (self.disk_busy.is_some() && flying) || self.store.writer().is_some_and(|w| w.busy(UNANSWERED))
    }

    /// The window may close: the typing and the open photos' edits handed to the disk first, then the close decided.
    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let failure = self.closing(cx);
        self.close_decides(failure, cx)
    }

    /// A close past its writes: it waits while a gesture or a write still answers, asks where the quit would lose work,
    /// else may end the app.
    fn close_decides(&mut self, failure: Option<String>, cx: &mut Context<Self>) -> bool {
        let Some(Question { title, message, waits }) = self.close_recorded(failure) else { return !self.close_waits(cx) };
        WAITING.set(None);
        let asked = Ask::cancel_default(title, message, tr("Quit Anyway"));
        self.ask(asked, move |this, at, cx| this.close_answered(at == Some(0), waits, cx), cx);
        false
    }

    /// A close's question answered: Quit Anyway stops an export and ends the app; Cancel on a disk that does not answer
    /// waits for it, the app quitting once every gesture and write has landed, and a close asked meanwhile asks again.
    fn close_answered(&mut self, quits: bool, waits: bool, cx: &mut Context<Self>) {
        if quits {
            if let Some(stop) = self.export.running.take() {
                stop.store(true, Ordering::Relaxed);
            }
            return cx.quit();
        }
        WAITING.set(waits.then_some(true));
        self.close_goes_on(cx);
    }

    /// A gesture or a write ended, or the pulse came: a close that waits is decided again, past every disk still
    /// answering, or once all landed where the hand chose to wait for them.
    pub(crate) fn close_goes_on(&mut self, cx: &mut Context<Self>) {
        let held = || self.disk_busy.is_some() || self.store.writer().is_some_and(|w| w.busy(Duration::MAX));
        match WAITING.get() {
            None => {}
            Some(true) if held() => {}
            Some(_) => {
                if self.close_decides(None, cx) {
                    cx.quit();
                }
            }
        }
    }

    /// A close asked and its question answered Cancel, as a scripted step does.
    pub fn close_cancelled(&mut self, cx: &mut Context<Self>) {
        if let Some(q) = self.close_asks(cx) {
            self.close_answered(false, q.waits, cx);
        }
    }

    /// Whether the close waits for a gesture or a write still answering, the window live: decided again as each ends, at
    /// the pulse, and once `UNANSWERED` has passed.
    fn close_waits(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.close_held() {
            WAITING.set(None);
            return false;
        }
        if WAITING.replace(Some(WAITING.get().unwrap_or(false))).is_none() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(UNANSWERED).await;
                let _ = this.update(cx, |s, cx| s.close_goes_on(cx));
            })
            .detach();
        }
        true
    }

    /// The typing and the open photos' edits handed to the disk, then what a quit would lose, its title kept for a check.
    pub fn close_asks(&mut self, cx: &mut Context<Self>) -> Option<Question> {
        let failure = self.closing(cx);
        self.close_recorded(failure)
    }

    /// What a quit would lose past `failure`, its title kept for a check.
    pub(crate) fn close_recorded(&mut self, failure: Option<String>) -> Option<Question> {
        let asked = self.close_question(failure);
        self.close_asked = asked.as_ref().map(|q| q.title.clone());
        asked
    }
}
