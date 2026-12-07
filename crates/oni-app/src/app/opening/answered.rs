//! The sidecar writer's answers laid on the interface: the open photo saved or refused, the unsaved sheet, a disk that
//! keeps a write told and never waited for, and a close that waits for the writes with the window live.

use super::*;
use crate::Told;
use oni_library::paths;
use oni_settings::sidecar::writer::Stall;
use std::cell::{Cell, RefCell};

/// How long a write stays under way before its disk is said not to answer: it decides when to say it, and which disks a
/// close waits for before it asks.
pub(in crate::app) const UNANSWERED: Duration = Duration::from_secs(2);

thread_local! {
    /// The edits kept for the open photo were posted as its disk came back: their landing is said.
    static KEPT_POSTED: Cell<bool> = const { Cell::new(false) };
    /// The notice's serial while it says a disk does not answer.
    static UNANSWERED_TOLD: Cell<Option<i32>> = const { Cell::new(None) };
    /// The window asked to close and waits for the writes posted, but for those of a disk silent this long.
    static CLOSING: Cell<Option<Duration>> = const { Cell::new(None) };
    /// A quit the system asked, told once the close decides whether the app ends.
    static SYSTEM: RefCell<Option<Box<dyn Fn(bool)>>> = const { RefCell::new(None) };
}

/// The name of `volume`, its root as the writer was told it; none for the boot disk.
fn disk_name(volume: Option<&str>) -> Option<String> {
    volume.map(paths::name).filter(|n| !n.is_empty()).or_else(|| volume.map(|v| v.trim_end_matches('/').to_owned()))
}

/// What the notice says of a disk that does not answer.
pub(in crate::app) fn not_answering(volume: Option<&str>) -> String {
    match disk_name(volume) {
        Some(disk) => tr!(
            "The disk “{disk}” is not answering. The settings are kept in memory and will be written as soon as it answers.",
            disk = oni_i18n::named(&disk)
        ),
        None => tr("The disk is not answering. The settings are kept in memory and will be written as soon as it answers.").to_string(),
    }
}

/// The photos `paths` names, each marked so the log masks it.
pub(in crate::app) fn photos_named<'a>(paths: impl IntoIterator<Item = &'a str>) -> String {
    paths.into_iter().map(|p| oni_i18n::named(&paths::name(p))).collect::<Vec<_>>().join(", ")
}

/// What quitting loses on a disk that does not answer: the disk, and the photos whose settings wait for it.
fn lost_on(stall: &Stall) -> String {
    let photos = photos_named(stall.originals.iter().filter_map(|p| p.to_str()));
    match disk_name(stall.volume.as_deref()) {
        Some(disk) => tr!(
            "The disk “{disk}” is not answering, and the latest settings of {photos} are not written yet.",
            disk = oni_i18n::named(&disk),
            photos = photos
        ),
        None => tr!("The disk is not answering, and the latest settings of {photos} are not written yet.", photos = photos),
    }
}

/// What quitting leaves of a gesture whose disk does not answer: its title, and the photos it acts on.
fn halfway((gesture, photos): &(String, Vec<String>)) -> String {
    tr!(
        "“{gesture}” waits for a disk that is not answering: quitting now may leave {photos} halfway.",
        gesture = gesture,
        photos = photos_named(photos.iter().map(String::as_str))
    )
}

/// The writes under way past `UNANSWERED`, the disk silent longest first.
fn silent(stalls: Vec<Stall>) -> Vec<Stall> {
    let mut silent: Vec<Stall> = stalls.into_iter().filter(|st| st.since.elapsed() >= UNANSWERED).collect();
    silent.sort_by_key(|st| st.since);
    silent
}

/// The system's quit told whether the app ends; whether one was asked.
fn tell_system(ends: bool) -> bool {
    let Some(reply) = SYSTEM.with(|s| s.borrow_mut().take()) else { return false };
    reply(ends);
    true
}

impl Ctl {
    /// The writer has answered: what its answers said laid on the window.
    pub(in crate::app) fn sidecars_answered(self: &Rc<Self>) {
        let heard = self.state.borrow_mut().store.take_heard();
        if heard.is_empty() {
            return;
        }
        self.publish_saved();
        let read_only = !self.state.borrow().store.writable();
        if let Some(w) = self.window()
            && self.state.borrow().store.path().is_some()
        {
            w.global::<Canvas>().set_read_only(read_only);
        }
        let kept = KEPT_POSTED.with(Cell::get) && (heard.saved || heard.refused.is_some());
        if kept {
            KEPT_POSTED.with(|k| k.set(false));
        }
        match heard.refused {
            Some(message) => self.say(&self.open_refusal(message)),
            None if kept => self.say(tr("The kept edits are saved.")),
            None => {}
        }
        let sheet = self.window().is_some_and(|w| w.global::<crate::Unsaved>().get_shown());
        if let Some(asked) = heard.retried {
            self.retry_answered(asked);
        } else if heard.stranded > 0 || sheet {
            // The sheet standing says what is kept now, and goes once none is.
            self.ask_unsaved();
        }
        self.close_when_answered();
    }

    /// The open photo's edits kept from a refused write posted again as its disk came back; their landing is said.
    pub(in crate::app) fn kept_posted(&self) {
        KEPT_POSTED.with(|k| k.set(true));
    }

    /// A retry of the unsaved edits answered whole: the sheet goes once all are written, else it asks again where the hand
    /// asked the retry or the sheet stands.
    pub(in crate::app) fn retry_answered(&self, asked: bool) {
        if !self.state.borrow().store.unsaved().is_empty() {
            let shown = self.window().is_some_and(|w| w.global::<crate::Unsaved>().get_shown());
            if asked || shown {
                self.ask_unsaved();
            }
            return;
        }
        if let Some(w) = self.window() {
            w.global::<crate::Unsaved>().set_shown(false);
        }
        self.say(tr("The kept edits are saved."));
    }

    /// The writes a close leaves handed to the disk, the step under way recorded, the roll's writes it leaves and the info
    /// typed in the sidebar, each once no gesture holds it; whether one waits or runs on a disk answering within `silent`.
    pub(in crate::app) fn writes_left(self: &Rc<Self>, silent: Duration) -> bool {
        self.state.borrow_mut().store.release();
        self.rolls_off();
        self.commit_info_drafts();
        let s = self.state.borrow();
        s.store.writer().is_some_and(|w| w.busy(silent)) || gestures::disk_answering(silent) || s.rereads.busy(silent)
    }

    /// What a close asks while writes or gestures wait on a disk that does not answer, a line a disk or a gesture; none
    /// while every disk answers.
    pub(in crate::app) fn silent_waiting(&self) -> Option<String> {
        let stalls = silent(self.state.borrow().store.writer().map(|w| w.under_way()).unwrap_or_default());
        let lines: Vec<String> = stalls.iter().map(lost_on).chain(gestures::silent_flights(UNANSWERED).iter().map(halfway)).collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The window's close waits for the writes posted, but for those of a disk silent for `silent`, the window live.
    pub(in crate::app) fn close_waits(&self, silent: Duration) {
        CLOSING.with(|c| c.set(Some(silent)));
    }

    /// The close decided: it waits no more.
    pub(in crate::app) fn close_ends(&self) {
        CLOSING.with(|c| c.set(None));
    }

    /// A close that waited, decided once every disk it waits for has answered: one silent or a refused write asks first,
    /// else the app ends.
    pub(in crate::app) fn close_when_answered(self: &Rc<Self>) {
        let Some(silent) = CLOSING.with(Cell::get) else { return };
        if self.writes_left(silent) {
            return;
        }
        if self.close_decided(None) == slint::CloseRequestResponse::HideWindow {
            self.ends();
        }
    }

    /// A quit the system asks, ⌘Q's, the Dock's or a logout's, decided as closing the window decides: whether the app may
    /// end now; where it may not, `reply` is told once the close decides, so a logout goes on rather than stopping.
    pub fn quit_asked(self: &Rc<Self>, reply: impl Fn(bool) + 'static) -> bool {
        if self.close_requested() == slint::CloseRequestResponse::HideWindow {
            return true;
        }
        SYSTEM.with(|s| *s.borrow_mut() = Some(Box::new(reply)));
        false
    }

    /// An update laid in place quits as a close does, the writes and gestures left waited for, a silent disk or a refused
    /// write asking first; the update installs once the process ends.
    pub fn quit_for_update(self: &Rc<Self>) {
        if self.close_requested() == slint::CloseRequestResponse::HideWindow {
            self.ends();
        }
    }

    /// The app ends once its close decided: the system told where it asked the quit, else the window goes.
    pub(in crate::app) fn ends(&self) {
        if !tell_system(true)
            && let Some(w) = self.window()
        {
            let _ = w.hide();
        }
    }

    /// The hand's answer to a close that asked: Quit Anyway ends the app; Cancel waits where the close waits for a silent
    /// disk, else keeps the app open, a quit the system asked told it stays.
    pub(in crate::app) fn quit_answered(&self, go: bool) {
        if go {
            self.state.borrow_mut().quitting = true;
            self.close_ends();
            if !tell_system(true) {
                let _ = slint::quit_event_loop();
            }
        } else if CLOSING.with(Cell::get).is_none() {
            tell_system(false);
        }
    }

    /// At the pulse: a disk that keeps a write past `UNANSWERED` told once, the notice taken back once it answers; a close
    /// waiting on the writes goes on without that disk's.
    pub(in crate::app) fn tell_unanswered(self: &Rc<Self>) {
        self.close_when_answered();
        let stalled = silent(self.state.borrow().store.writer().map(|w| w.under_way()).unwrap_or_default()).into_iter().next();
        let told = UNANSWERED_TOLD.with(Cell::get);
        match (stalled, told) {
            (Some(stall), None) => {
                self.told(tr("Saving the settings"), &not_answering(stall.volume.as_deref()));
                let serial = self.window().map(|w| w.global::<Told>().get_serial());
                UNANSWERED_TOLD.with(|t| t.set(serial.or(Some(0))));
            }
            (None, Some(serial)) => {
                UNANSWERED_TOLD.with(|t| t.set(None));
                if let Some(w) = self.window().filter(|w| w.global::<Told>().get_serial() == serial) {
                    w.global::<Told>().set_shown(false);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Instant;

    #[test]
    fn a_silent_disk_is_named_on_screen_and_masked_in_the_log() {
        let said = not_answering(Some("/Volumes/T7"));
        assert!(oni_i18n::spoken(&said).contains("“T7”"), "{said}");
        assert!(said.contains(&oni_i18n::named("T7")), "the name is marked, so the log masks it");
        // Twin: the boot disk has no name to say.
        assert!(!not_answering(None).contains('“'));
    }

    /// A close names the disk that does not answer and every photo whose settings wait for it, each masked in the log.
    #[test]
    fn quitting_names_the_disk_and_the_photos_whose_settings_it_loses() {
        let originals = ["/Volumes/T7/Roll/A.tif", "/Volumes/T7/Roll/B.tif"].map(PathBuf::from).to_vec();
        let stall = |secs| Stall { volume: Some("/Volumes/T7".into()), since: Instant::now() - Duration::from_secs(secs), originals: originals.clone() };
        let said: Vec<String> = silent(vec![stall(3)]).iter().map(lost_on).collect();
        assert_eq!(said.len(), 1);
        for name in ["T7", "A.tif", "B.tif"] {
            assert!(said[0].contains(&oni_i18n::named(name)), "{name} named and masked: {}", said[0]);
        }
        // Twin: a write under way for less than `UNANSWERED` is waited for, nothing said of it.
        assert!(silent(vec![stall(0)]).is_empty());
    }
}
