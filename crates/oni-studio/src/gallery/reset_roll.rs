//! Reset the Roll…: the reach of the selection's rolls read off the interface thread,
//! a confirm naming what goes, then every frame back as scanned in one step, a triplet split into its three shots.

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::{Context, Window};
use oni_i18n::{tr, trn};
use oni_library::roll_membership::{self, ResetReach};
use std::path::Path;

impl Studio {
    /// The confirm, once the reach of the selection's rolls is read.
    pub fn ask_reset_roll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (picked, library) = (self.reach(), self.paths.clone());
        if picked.is_empty() {
            return;
        }
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("reach".into()).spawn(move || drop(tx.send(roll_membership::reset_reach(&picked, &library))));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(reach) = rx.await else { return };
            let _ = this.update(cx, |this, cx| this.reach_read(reach, cx));
        })
        .detach();
    }

    /// The reach read: nothing on a roll of no frame, else the confirm naming what goes, its key resetting.
    fn reach_read(&mut self, reach: ResetReach, cx: &mut Context<Self>) {
        let n = reach.frames.len() as u64;
        if n == 0 {
            return;
        }
        let title = trn("Reset the Roll of This Photo?", "Reset the Roll of {n} Photos?", n);
        let message = tr("Every photo of the roll goes back as it was scanned: the roll's preparation, the crops and every setting of the look go, \
            a frame shot in RGB passes splits back into its three shots. Dust corrections, flat-fields, medals and EXIF stay. Undo brings them back.");
        let asked = Ask::confirm(title, message, &trn("Reset Photo", "Reset {n} Photos", n), Role::Destructive);
        self.ask(asked, move |this, at, cx| if at == Some(0) { this.reset_roll(&reach, cx) }, cx);
    }

    /// Every frame `reach` holds back as scanned, one step, its refusal said; the photos listed again, as a triplet's
    /// passes come back.
    pub fn reset_roll(&mut self, reach: &ResetReach, cx: &mut Context<Self>) {
        self.store.reset_to_default(reach);
        self.failure_told(tr("Reset the Roll"));
        self.flush(cx);
        self.relist();
        reach.files.iter().for_each(|p| self.gallery.drawer.ask_first(p));
        cx.notify();
    }

    /// The roll's folder or the projects listed again, a pass its lead stands for left out, the photo the editor shows
    /// kept, last where the listing leaves it out; the ONI Trash open, the photos other folders hold in it after them.
    pub fn relist(&mut self) {
        let listed = match self.projects.showing {
            Some(_) => self.projects_listed(),
            None => match self.relisted_bands() {
                Some(listed) => listed,
                None => {
                    let Some(folder) = self.paths.first().and_then(|p| Path::new(p).parent()) else { return };
                    crate::library::folder::photos(folder)
                }
            },
        };
        let mut listed = self.keeping(listed, self.open_photo());
        if self.gallery.trash_open {
            let here: std::collections::HashSet<String> = listed.iter().cloned().collect();
            listed.extend(self.trashed_elsewhere().into_iter().filter(|p| !here.contains(p) && Path::new(p).exists()));
        }
        // The projects may list none, as the archive never does.
        if listed == self.paths || (listed.is_empty() && self.projects.showing.is_none()) {
            self.unprepared_read();
            return;
        }
        let shown = self.path().to_string();
        self.paths = listed;
        self.store.set_archive_paths(self.paths.clone());
        self.index = self.paths.iter().position(|p| *p == shown).unwrap_or(0);
        // A project left with no photo lists none, and none stays picked.
        let picked = self.paths.get(self.index).map(|_| self.index);
        self.select(picked.into_iter().collect(), picked, self.index, crate::gallery::Moves::NONE);
        self.unprepared_read();
    }
}
