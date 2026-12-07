//! A photo the canvas cannot show, told before any decode in the hand's words, and the edits a
//! refused write kept as the hand left their photo, written again or let go at its word.

use super::*;
use oni_library::absence::{self, Absence};
use oni_library::navigator::Computer;
use oni_library::paths;
use std::cell::RefCell;

thread_local! {
    /// The photos the sheet of unsaved edits names: its Retry and Discard reach them alone.
    static NAMED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Why the open photo is not drawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cause {
    Absent(Absence),
    /// One of a lead's passes, by its channel (0 red, 1 green, 2 blue) and its name.
    Pass { channel: usize, name: String, absence: Absence },
    Unsupported(String),
}

/// Why `path` cannot be shown and the nearest folder that stands, `None` for a file left to its decode; read as it opens,
/// off the interface thread, on the route its decode takes.
pub(crate) fn looked(computer: &Computer, path: &str, passes: Option<&oni_settings::frame::RgbPasses>, branch: oni_decode::Branch) -> Option<(Cause, String)> {
    cause(computer, path, passes, branch).map(|c| (c, absence::nearest_folder(path)))
}

/// The cause that keeps `path` off the canvas, `None` for a file left to its decode. Reads the disk.
fn cause(computer: &Computer, path: &str, passes: Option<&oni_settings::frame::RgbPasses>, branch: oni_decode::Branch) -> Option<Cause> {
    let lead = Path::new(path);
    if let Some(a) = absence::absence(computer, lead) {
        return Some(Cause::Absent(a));
    }
    if let Some(p) = passes {
        let folder = lead.parent().unwrap_or(Path::new(""));
        for (channel, name) in [&p.red, &p.green, &p.blue].into_iter().enumerate() {
            if let Some(a) = absence::absence(computer, &folder.join(name)) {
                return Some(Cause::Pass { channel, name: name.clone(), absence: a });
            }
        }
        return None;
    }
    oni_decode::unsupported_on(lead, branch).map(Cause::Unsupported)
}

/// The canvas's title for `cause`, then what to do about it.
pub(crate) fn said(cause: &Cause, name: &str) -> (String, String) {
    match cause {
        Cause::Absent(Absence::Unplugged { volume }) => (
            tr!("“{name}” cannot be found", name = name),
            tr!("Its disk “{volume}” is not connected. Connect it to edit this photo; nothing was changed.", volume = volume),
        ),
        Cause::Absent(Absence::Gone) => {
            (tr!("“{name}” cannot be found", name = name), tr("It was moved or deleted: its disk is here, the file is not.").to_string())
        }
        Cause::Absent(Absence::Denied) => (
            tr!("ONI has no access to “{name}”", name = name),
            tr("Allow ONI to read its folder in the system's privacy settings, then open it again.").to_string(),
        ),
        Cause::Absent(Absence::Empty) => {
            (tr!("“{name}” is empty (0 bytes)", name = name), tr("An interrupted copy? Copy it again from its source.").to_string())
        }
        Cause::Absent(Absence::Unreadable(e)) => (tr!("“{name}” cannot be read", name = name), e.clone()),
        Cause::Unsupported(format) => (
            tr!("Format not supported ({format})", format = format),
            tr!("ONI cannot read “{name}”. Convert it to TIFF or JPEG to edit it.", name = name),
        ),
        Cause::Pass { channel, name: pass, absence } => {
            let empty = *absence == Absence::Empty;
            let detail = match (channel, empty) {
                (0, false) => tr!("Its red pass “{pass}” is missing beside it.", pass = pass),
                (1, false) => tr!("Its green pass “{pass}” is missing beside it.", pass = pass),
                (_, false) => tr!("Its blue pass “{pass}” is missing beside it.", pass = pass),
                (0, true) => tr!("Its red pass “{pass}” is empty (0 bytes).", pass = pass),
                (1, true) => tr!("Its green pass “{pass}” is empty (0 bytes).", pass = pass),
                (_, true) => tr!("Its blue pass “{pass}” is empty (0 bytes).", pass = pass),
            };
            (tr!("“{name}” cannot be shown", name = name), detail)
        }
    }
}

/// What the open photo's edits wait on while its disk is away.
pub(in crate::app) fn kept_away(volume: &str) -> String {
    tr!("Its disk “{volume}” is not connected; edits are written once it is back.", volume = volume)
}

/// Why a sidecar refused the edits of `path`: the disk's reason in the hand's words when it is
/// one of the absences, else the disk's own message.
fn refusal(computer: &Computer, path: &str, message: &str) -> String {
    match absence::absence(computer, Path::new(path)) {
        Some(Absence::Unplugged { volume }) => tr!("Its disk “{volume}” is not connected.", volume = volume),
        Some(Absence::Gone) => tr("Its file was moved or deleted.").to_string(),
        _ => message.to_string(),
    }
}

impl Ctl {
    pub(in crate::app) fn wire_missing(me: &Rc<Ctl>, window: &MainWindow) {
        let a = window.global::<crate::Absent>();
        let weak = window.as_weak();
        a.on_show_folder(move || {
            if let Some(w) = weak.upgrade() {
                system::show_folder(Path::new(w.global::<crate::Absent>().get_folder().as_str()));
            }
        });
        let p = me.clone();
        a.on_back(move || p.act(Act::ToggleMode));
        let p = me.clone();
        window.global::<crate::Unsaved>().on_answered(move |i| p.unsaved_answered(i));
    }

    /// Why the open photo's sidecar refused `message`'s write, in the hand's words while its disk is away.
    pub(in crate::app) fn open_refusal(&self, message: String) -> String {
        let s = self.state.borrow();
        match s.store.path().and_then(|p| absence::absence(&s.nav.computer, Path::new(p))) {
            Some(Absence::Unplugged { volume }) => kept_away(&volume),
            _ => message,
        }
    }

    /// `open_refusal`'s cause alone, the disk's reason with no word of what waits for it.
    pub(in crate::app) fn open_absence(&self, message: String) -> String {
        let s = self.state.borrow();
        s.store.path().map_or(message.clone(), |p| refusal(&s.nav.computer, p, &message))
    }

    /// The disk of the photo the editor shows gone: said at once, the photo left as shown.
    pub(in crate::app) fn open_photo_left(&self, left: &[String]) {
        let Some(w) = self.window() else { return };
        if w.global::<crate::App>().get_gallery() || !w.global::<crate::Absent>().get_title().is_empty() {
            return;
        }
        let away = {
            let s = self.state.borrow();
            let path = s.store.path().filter(|p| left.iter().any(|v| paths::holds(v, p)));
            path.and_then(|p| absence::absence(&s.nav.computer, Path::new(p)))
        };
        if let Some(Absence::Unplugged { volume }) = away {
            self.say(&tr!("Its disk “{volume}” is not connected.", volume = volume));
        }
    }

    /// The disk of the photo the editor shows back: a photo its card kept off the canvas opens again, edits a refused
    /// write kept are posted, at once unless a gesture moves files, the writer judging the file at their path.
    pub(in crate::app) fn open_photo_back(self: &Rc<Self>, arrived: &[String]) {
        let Some(path) = self.state.borrow().store.path().filter(|p| arrived.iter().any(|v| paths::holds(v, p))).map(str::to_string) else {
            return;
        };
        let Some(w) = self.window() else { return };
        if w.global::<crate::App>().get_gallery() {
            return;
        }
        if !w.global::<crate::Absent>().get_title().is_empty() {
            self.open_photo(&path);
            return;
        }
        if self.state.borrow().org.disk_busy.is_some() {
            return self.schedule_write();
        }
        let failure = self.state.borrow_mut().store.flush();
        self.journal_settled();
        self.publish_saved();
        match failure {
            // Its landing is said, where one is on its way.
            None if oni_settings::sidecar::pending::waits(Path::new(&path)) => self.kept_posted(),
            None => {}
            Some(message) => self.say(&self.open_refusal(message)),
        }
    }

    /// The open frame's original cannot be seen, so its sliders take no hand.
    pub(in crate::app) fn inert(&self) -> bool {
        self.state.borrow().store.inert()
    }

    /// A hand on the open photo refused: its original out of sight, or a gesture's frames rewritten, which is said.
    pub(crate) fn refuses_hand(&self) -> bool {
        if self.inert() {
            return true;
        }
        let rewriting = self.state.borrow().store.rewriting();
        if rewriting && !self.busy_said_alone() {
            self.say(tr("Writing…"));
        }
        rewriting
    }

    /// Why the open photo takes no gesture on its settings, for one refused on it.
    pub(in crate::app) fn no_hand_why(&self) -> String {
        let s = self.state.borrow();
        if s.store.inert() {
            tr("Nothing was changed: the open photo's original cannot be found.").to_string()
        } else if !s.store.writable() {
            tr("Nothing was changed: the open photo is read-only.").to_string()
        } else {
            tr("Nothing was changed: the photos are still being written.").to_string()
        }
    }

    /// Lays on the canvas why `path` cannot be shown, as its opening `found` it, else clears the note; true when it says
    /// so, and the decode is then never asked.
    pub(in crate::app) fn say_missing(&self, path: &str, found: Option<&(Cause, String)>) -> bool {
        let Some(w) = self.window() else { return found.is_some() };
        let a = w.global::<crate::Absent>();
        let Some((found, folder)) = found else {
            a.set_title("".into());
            return false;
        };
        let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (title, detail) = said(found, &name);
        a.set_title(title.as_str().into());
        a.set_detail(detail.into());
        a.set_folder(folder.as_str().into());
        self.clear_output();
        self.say(&title);
        true
    }

    /// The sheet over the window while edits a refused write kept wait in memory.
    pub(in crate::app) fn ask_unsaved(&self) {
        let Some(w) = self.window() else { return };
        let u = w.global::<crate::Unsaved>();
        let (count, first) = {
            let s = self.state.borrow();
            let kept = s.store.unsaved();
            let first = kept.first().map(|k| (k.path.clone(), refusal(&s.nav.computer, &k.path, &k.message)));
            NAMED.with(|n| *n.borrow_mut() = kept.iter().map(|k| k.path.clone()).collect());
            (kept.len(), first)
        };
        let Some((path, reason)) = first else {
            return u.set_shown(false);
        };
        let title = match count {
            1 => tr!("The edits of “{name}” could not be saved", name = paths::name(&path)),
            n => trn("The edits of {n} photo could not be saved", "The edits of {n} photos could not be saved", n as u64),
        };
        u.set_title(title.into());
        u.set_message(tr!("{reason}\n\nONI keeps them while it runs and writes them as soon as the disk is back. Retry once the problem is fixed, or discard them.", reason = reason).into());
        if !u.get_shown() {
            u.set_shown(true);
            w.invoke_refocus();
        }
    }

    fn unsaved_answered(self: &Rc<Self>, i: i32) {
        match i {
            0 => {
                // The open photo showing edits it kept opens again on its sidecar, and the frames together are read again.
                let named = NAMED.with(|n| n.borrow().clone());
                let shown = self.state.borrow_mut().store.discard_unsaved(&named);
                let open = self.state.borrow().open_path().map(str::to_owned);
                if let Some(path) = open.filter(|_| shown) {
                    self.open_photo(&path);
                }
                self.after_opening(|c| {
                    if let Some(paths) = c.together_paths() {
                        c.edit_together(paths);
                    }
                });
            }
            1 => return self.retry_unsaved(true),
            _ => {}
        }
        if let Some(w) = self.window() {
            w.global::<crate::Unsaved>().set_shown(false);
            w.invoke_refocus();
        }
    }

    /// Writes the kept edits again, those the sheet names at the hand's word, every one as a volume comes back; the sheet
    /// asks again while a write is refused, at once when the hand asked; a writer's answers close or ask it (`retry_answered`).
    pub(in crate::app) fn retry_unsaved(self: &Rc<Self>, asked: bool) {
        // A write posted while a gesture moves files could land beside a photo it carries away: it waits its turn.
        if self.disk_held() {
            return self.after_disk(move |c| c.retry_unsaved(asked));
        }
        let (refused, posted) = {
            let store = &mut self.state.borrow_mut().store;
            if store.unsaved().is_empty() {
                return;
            }
            let named = NAMED.with(|n| n.borrow().clone());
            (store.retry_unsaved(asked.then_some(named.as_slice())), store.writer().is_some())
        };
        let shown = self.window().is_some_and(|w| w.global::<crate::Unsaved>().get_shown());
        match refused {
            Some(_) if asked || shown => self.ask_unsaved(),
            Some(_) => {}
            None if posted => {}
            None => self.retry_answered(asked),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cause_says_its_own_words_and_never_could_not_be_decoded() {
        let causes = [
            Cause::Absent(Absence::Unplugged { volume: "T7".into() }),
            Cause::Absent(Absence::Gone),
            Cause::Absent(Absence::Denied),
            Cause::Absent(Absence::Empty),
            Cause::Unsupported("AVIF".into()),
            Cause::Pass { channel: 0, name: "DSC_0102.NEF".into(), absence: Absence::Gone },
        ];
        let words: Vec<String> = causes.iter().map(|c| { let (t, d) = said(c, "DSC_0101.NEF"); format!("{t} {d}") }).collect();
        assert!(words[0].contains("“T7” is not connected"), "{}", words[0]);
        assert!(words[1].contains("moved or deleted"));
        assert!(words[2].contains("no access"));
        assert!(words[3].contains("0 bytes"));
        assert!(words[4].starts_with("Format not supported (AVIF)"));
        assert!(words[5].contains("Its red pass “DSC_0102.NEF” is missing beside it."));
        let mut distinct = words.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), words.len(), "one message per cause");
        // Twin: none of them is the decoder's word, kept for a real decode failure.
        assert!(words.iter().all(|w| !w.contains("could not be decoded")));
    }
}
