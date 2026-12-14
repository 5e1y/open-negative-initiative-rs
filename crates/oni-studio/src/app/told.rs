//! The notices that carry a key: Show in Finder on where a gesture left what it moved, Undo on the step it laid; and
//! the notices the disks give, a folder shown that is no longer there, a write its disk does not answer.

use crate::studio::Studio;
use gpui::Context;
use oni_engine::platform::{self, Platform};
use oni_i18n::{named, tr};
use oni_library::absence::{self, Absence};
use oni_library::navigator::Computer;
use oni_library::{paths, refusal};
use std::cell::Cell;
use std::path::Path;

thread_local! {
    /// The notice standing while it says a disk does not answer, taken back alone once the disk answers.
    static UNANSWERED_TOLD: Cell<Option<u64>> = const { Cell::new(None) };
}

/// The name of `volume`, its root as the writer was told it; none for the boot disk.
pub(crate) fn disk_name(volume: Option<&str>) -> Option<String> {
    volume.map(paths::name).filter(|n| !n.is_empty()).or_else(|| volume.map(|v| v.trim_end_matches('/').to_owned()))
}

/// What the notice says of a disk that does not answer: its name, none for the boot disk.
fn not_answering(volume: Option<&str>) -> String {
    match disk_name(volume) {
        Some(disk) => oni_i18n::tr!(
            "The disk “{disk}” is not answering. The settings are kept in memory and will be written as soon as it answers.",
            disk = named(&disk)
        ),
        None => tr("The disk is not answering. The settings are kept in memory and will be written as soon as it answers.").to_string(),
    }
}

impl Studio {
    /// Short words on the status line in place of its own, until the editor's next picture lands or another photo opens,
    /// or the gallery's own words move.
    pub fn say_in_status(&mut self, words: impl Into<String>, cx: &Context<Self>) {
        let beside = self.status_beside(None, cx);
        self.notice.say(words, beside);
    }

    /// The status line's words as the frame lays them: those said while they stand, else its own.
    pub(crate) fn status_said(&self, cx: &Context<Self>) -> String {
        let frame = &self.gallery.frame;
        self.notice.said(&self.status_beside(Some(frame), cx)).unwrap_or_else(|| self.status_of(frame, cx))
    }

    /// The words said, while they stand.
    pub(crate) fn said_words(&self, cx: &Context<Self>) -> Option<String> {
        self.notice.said(&self.status_beside(None, cx))
    }

    /// What the status line stands for: the open photo and the picture last landed in the editor, its own words else,
    /// on the frame's listing where one is handed.
    fn status_beside(&self, listing: Option<&crate::gallery::listing::Listing>, cx: &Context<Self>) -> String {
        match (self.editing, listing) {
            (true, _) => format!("{}\u{1}{}", self.path(), self.canvas.read(cx).shown.as_ref().map_or(0, |l| l.seq)),
            (false, Some(listing)) => self.status_of(listing, cx),
            (false, None) => self.status_words(cx),
        }
    }

    /// The notice of a gesture on the disk, titled with it, its Show in Finder key on `folder` where what it moved, or
    /// could not, lies.
    pub fn told_in(&mut self, title: &str, said: String, folder: Option<String>) {
        self.notice.tell(title, said);
        if let Some(folder) = folder {
            self.notice.act(platform::reveal(Platform::THIS), move |this, _w, cx| this.reveal_folder(folder.clone(), cx));
        }
    }

    /// The store's refusal of the gesture just laid, if any, told under the gesture's name: the names it marks shown,
    /// masked in the log alone.
    pub fn failure_told(&mut self, title: &str) {
        if let Some(failure) = self.store.failure.take() {
            self.notice.tell(title, failure);
        }
    }

    /// The notice saying a step landed, its Undo walking that very step back while it is still the last: two steps may
    /// share a name and name no photo.
    pub fn told_step(&mut self, title: &str, said: String) {
        self.notice.tell(title, said);
        let Some(mark) = self.store.history().undo_mark() else { return };
        self.notice.act(tr("Undo"), move |this, _w, cx| {
            if this.store.history().undo_mark() == Some(mark) {
                this.history_step(true, cx);
            }
        });
    }

    /// The editor's Roll tab, the blocks naming the roll's type and stock unfolded, the others as the hand left them.
    pub fn open_roll_settings(&mut self, cx: &mut Context<Self>) {
        self.tab_to(oni_params::Tab::Roll, cx);
        for block in crate::editor::panel::roll::OWN {
            if self.block_folded(block) {
                self.fold(block, cx);
            }
        }
    }

    /// Show in Finder on a folder, looked at off this thread: one gone shows the nearest folder still there, one on a
    /// disk away or refused says why.
    pub fn reveal_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let looked = cx.background_executor().spawn(async move {
            let refused = match std::fs::metadata(&folder) {
                Ok(_) => {
                    oni_engine::system::reveal(Path::new(&folder));
                    return None;
                }
                Err(e) => e,
            };
            let name = named(&paths::name(&folder));
            Some(match absence::refusal(&Computer::system(), &folder, &refused) {
                Absence::Gone => {
                    oni_engine::system::reveal(Path::new(&absence::nearest_folder(&folder)));
                    oni_i18n::tr!("“{name}” is no longer here: the nearest folder still there is shown.", name = name)
                }
                Absence::Unplugged { volume } => {
                    oni_i18n::tr!("“{name}” cannot be shown: its disk “{volume}” is not connected.", name = name, volume = named(&volume))
                }
                Absence::Denied => oni_i18n::tr!("“{name}” cannot be shown: ONI has no access to it.", name = name),
                Absence::Empty | Absence::Unreadable(_) => oni_i18n::tr!("“{name}” cannot be shown: {cause}.", name = name, cause = refusal::cause(&refused)),
            })
        });
        cx.spawn(async move |this, cx| {
            let Some(said) = looked.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.notice.tell(platform::reveal(Platform::THIS), said);
                cx.notify();
            });
        })
        .detach();
    }

    /// A disk that keeps a write past `UNANSWERED` told once, the notice taken back once it answers; a close that waits
    /// on the writes goes on past that disk's.
    pub fn tell_unanswered(&mut self, cx: &mut Context<Self>) {
        self.close_goes_on(cx);
        let stalled = crate::app::quitting::silent(self.store.writer()).into_iter().next();
        match (stalled, UNANSWERED_TOLD.get()) {
            (Some(stall), None) => {
                self.notice.tell(tr("Saving the settings"), not_answering(stall.volume.as_deref()));
                UNANSWERED_TOLD.set(self.notice.serial());
            }
            (None, Some(serial)) => {
                UNANSWERED_TOLD.set(None);
                if self.notice.serial() == Some(serial) {
                    self.notice.dismiss();
                }
            }
            _ => return,
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::not_answering;

    #[test]
    fn a_disk_not_answering_is_named_and_the_boot_disk_is_not() {
        let named = oni_i18n::spoken(&not_answering(Some("/Volumes/T7")));
        assert!(named.starts_with("The disk “T7” is not answering."), "{named}");
        // Twin: the boot disk has no name of its own to give.
        assert!(not_answering(None).starts_with("The disk is not answering."), "{}", not_answering(None));
    }
}
