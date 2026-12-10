//! Reset the Roll…, as the app's gallery reaches it: the reach of the selection's rolls read off the interface thread,
//! a confirm naming what goes, then every frame back as scanned in one step, a triplet split into its three shots.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_i18n::{tr, trn};
use oni_library::roll_membership::{self, ResetReach};
use std::path::Path;

impl Studio {
    /// The confirm, once the reach of the selection's rolls is read.
    pub fn ask_reset_roll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (picked, library) = (self.targets(), self.paths.clone());
        if picked.is_empty() {
            return;
        }
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("reach".into()).spawn(move || drop(tx.send(roll_membership::reset_reach(&picked, &library))));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(reach) = rx.await else { return };
            let n = reach.frames.len() as u64;
            if n == 0 {
                return;
            }
            let title = trn("Reset the Roll of This Photo?", "Reset the Roll of {n} Photos?", n);
            let message = tr("Every photo of the roll goes back as it was scanned: the roll's preparation, the crops and every setting of the look go, \
                a frame shot in RGB passes splits back into its three shots. Dust corrections, flat-fields, medals and EXIF stay. Undo brings them back.");
            let answers = [trn("Reset Photo", "Reset {n} Photos", n), tr("Cancel").to_string()];
            let keys: Vec<&str> = answers.iter().map(String::as_str).collect();
            let Ok(answer) = cx.update(|window, cx| window.prompt(PromptLevel::Warning, &title, Some(message), &keys, cx)) else { return };
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.reset_roll(&reach, cx));
            }
        })
        .detach();
    }

    /// Every frame `reach` holds back as scanned, one step; the photos listed again, as a triplet's passes come back.
    pub fn reset_roll(&mut self, reach: &ResetReach, cx: &mut Context<Self>) {
        self.store.reset_to_default(reach);
        self.flush(cx);
        self.relist();
        reach.files.iter().for_each(|p| self.drawer.ask_first(p));
        cx.notify();
    }

    /// The roll's folder listed again, a pass its lead stands for left out, the photo shown kept where it still is; the
    /// ONI Trash open, the photos other folders hold in it after them.
    pub fn relist(&mut self) {
        let mut listed = match self.projects.showing {
            Some(id) => self.project_paths(id),
            None => match self.relisted_bands() {
                Some(listed) => listed,
                None => {
                    let Some(folder) = self.paths.first().and_then(|p| Path::new(p).parent()) else { return };
                    crate::folder::photos(folder)
                }
            },
        };
        if self.trash_open {
            let here: std::collections::HashSet<String> = listed.iter().cloned().collect();
            listed.extend(self.trashed_elsewhere().into_iter().filter(|p| !here.contains(p) && Path::new(p).exists()));
        }
        if listed == self.paths || listed.is_empty() {
            self.unprepared = crate::preparing::unprepared(&self.paths);
            return;
        }
        let shown = self.path().to_string();
        self.paths = listed;
        self.store.set_archive_paths(self.paths.clone());
        self.index = self.paths.iter().position(|p| *p == shown).unwrap_or(0);
        self.selected = std::collections::BTreeSet::from([self.index]);
        self.unprepared = crate::preparing::unprepared(&self.paths);
    }
}
