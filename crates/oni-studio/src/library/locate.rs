//! Locate… and Remove from Library… on a folder gone from a disk that answers: it follows the folder picked once one of
//! its photos is recognised there, or the library forgets it; no file is touched.

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::{Context, PathPromptOptions, Window};
use oni_i18n::{tr, trn};
use oni_library::history::Move;
use oni_library::index::LibraryIndex;
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{self, Presence};
use oni_library::relink::{self, Recognised};
use std::path::Path;

fn index() -> Option<LibraryIndex> {
    LibraryIndex::open(&LibraryIndex::default_path(&oni_engine::system::caches()))
}

/// Remove from Library…'s question, counting the photos the library forgets; its key removes.
fn forget_asked(folder: &str, count: usize) -> Ask {
    let message = match count {
        0 => oni_i18n::tr!("ONI holds no photo under “{folder}”: only the folder is forgotten. No file is touched.", folder = oni_i18n::named(folder)),
        n => trn(
            "ONI forgets the photo it knows in “{folder}”. No file is touched: if the folder comes back, its photo returns with its settings.",
            "ONI forgets the {n} photos it knows in “{folder}”. No file is touched: if the folder comes back, its photos return with their settings.",
            n as u64,
        )
        .replace("{folder}", &oni_i18n::named(folder)),
    };
    let title = oni_i18n::tr!("Remove “{name}” from the Library?", name = oni_i18n::named(&paths::name(folder)));
    Ask::confirm(title, message, tr("Remove from Library"), Role::Destructive)
}

impl Studio {
    /// A library folder's reach, as its last listing and the disks mounted say.
    pub fn folder_presence(&self, folder: &str) -> Presence {
        let facts = self.gallery.sides.nav.as_ref().and_then(|n| n.facts.get(folder));
        crate::library::tree::presence(folder, facts, self.gallery.sides.mounted.as_deref(), &self.gallery.computer)
    }

    /// Locate…: the folder picker, then the photos the library knew under `gone` looked for there.
    pub fn ask_locate(&mut self, gone: String, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr("Locate").to_string().into()) };
        let picked = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(chosen))) = picked.await else { return };
            let Some(to) = chosen.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.check_place(gone, paths::canonical(&to), window, cx));
        })
        .detach();
    }

    /// The photos the index holds under `from` looked for at their places under `to` off this thread: the folder follows
    /// once one is recognised there, else a question asks first.
    pub fn check_place(&mut self, from: String, to: String, window: &mut Window, cx: &mut Context<Self>) {
        self.check_moved(from, to, false, window, cx);
    }

    /// `check_place`, `volume` when `from` is a disk's root mounted again under another name, which may stand there; a
    /// check asked again before it answers leaves the earlier one unheard, so a place is followed once.
    pub(crate) fn check_moved(&mut self, from: String, to: String, volume: bool, window: &mut Window, cx: &mut Context<Self>) {
        if paths::holds(&from, &to) {
            self.notice.tell(tr("Locate"), oni_i18n::tr!("“{name}” cannot stand in for itself.", name = oni_i18n::named(&paths::name(&from))));
            return cx.notify();
        }
        let (at, there, turn) = (from.clone(), to.clone(), self.gallery.leads.check());
        let checked = cx.background_executor().spawn(async move {
            let rows: Vec<(String, String)> = index().map(|i| i.under(&at)).unwrap_or_default().into_iter().map(|e| (e.path, e.fingerprint)).collect();
            // A folder back meanwhile stays where it is.
            let back = rows.iter().any(|(p, _)| Path::new(p).exists()) || (!volume && Path::new(&at).exists());
            (!back).then(|| relink::recognised(&rows, &at, &there))
        });
        cx.spawn_in(window, async move |this, cx| {
            let recognised = checked.await;
            let _ = this.update(cx, |this, cx| this.gallery.leads.latest(turn).then(|| this.place_checked(from, to, recognised, cx)));
        })
        .detach();
    }

    fn place_checked(&mut self, from: String, to: String, recognised: Option<Recognised>, cx: &mut Context<Self>) {
        let (gone, place) = (oni_i18n::named(&paths::name(&from)), oni_i18n::named(&paths::name(&to)));
        let Some(recognised) = recognised else {
            self.notice.tell(tr("Locate"), oni_i18n::tr!("“{name}” is there again: it stays where it is.", name = gone));
            return cx.notify();
        };
        if recognised.found > 0 {
            let said = trn("{n} photo of {total} recognised in “{place}”: “{gone}” follows it.", "{n} photos of {total} recognised in “{place}”: “{gone}” follows it.", recognised.found as u64);
            self.notice.tell(tr("Located"), said.replace("{total}", &recognised.total.to_string()).replace("{place}", &place).replace("{gone}", &gone));
            return self.follow_located(from, to, recognised, cx);
        }
        let message = match recognised.total {
            0 => oni_i18n::tr!("ONI holds no photo of “{gone}” to look for in “{place}”. Follow it there all the same? No file is touched.", gone = gone, place = place),
            n => trn(
                "The photo ONI knew in “{gone}” is not in “{place}”. Follow it there all the same? No file is touched.",
                "None of the {n} photos ONI knew in “{gone}” is in “{place}”. Follow it there all the same? No file is touched.",
                n as u64,
            )
            .replace("{gone}", &gone)
            .replace("{place}", &place),
        };
        let asked = Ask::confirm(tr("No Photo Recognised"), message, tr("Follow Anyway"), Role::Confirm);
        self.ask(asked, move |this, at, cx| if at == Some(0) { this.follow_located(from, to, recognised, cx) }, cx);
    }

    /// A row whose place under `to` holds another file loses its row off this thread, so that file is stamped afresh;
    /// then every record follows the folder but that photo's.
    fn follow_located(&mut self, from: String, to: String, recognised: Recognised, cx: &mut Context<Self>) {
        let other = recognised.other.clone();
        let removed = cx.background_executor().spawn(async move { index().into_iter().for_each(|i| other.iter().for_each(|p| drop(i.remove(p)))) });
        cx.spawn(async move |this, cx| {
            removed.await;
            let _ = this.update(cx, |this, cx| {
                let kept = recognised.other.iter().map(|p| Move { from: p.clone(), to: p.clone() });
                let moves: Vec<Move> = kept.chain([Move { from: from.clone(), to: to.clone() }]).collect();
                if let Some(failed) = this.nav_followed(&from, &to) {
                    this.notice.tell(tr("Something Went Wrong"), failed);
                }
                this.store.follow_history(&moves);
                this.store.forget_measured();
                this.follow(&moves, cx);
                this.shown_followed(&from, &to, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Remove from Library…: the photos the index holds under a folder gone counted off this thread, then asked.
    pub fn ask_forget(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let under = folder.clone();
        let counted = cx.background_executor().spawn(async move { index().map_or(0, |i| i.under(&under).len()) });
        cx.spawn_in(window, async move |this, cx| {
            let count = counted.await;
            let asked = forget_asked(&folder, count);
            let _ = this.update(cx, |this, cx| this.ask(asked, move |this, at, cx| if at == Some(0) { this.forget_folder(folder, cx) }, cx));
        })
        .detach();
    }

    /// The folder looked at again off this thread, only one still gone forgotten: its rows out of the index, their
    /// thumbnails no other row claims, and the library's folders under it; never a sidecar nor an original.
    pub fn forget_folder(&mut self, folder: String, cx: &mut Context<Self>) {
        let (at, support) = (folder.clone(), self.support.clone());
        let forgot = cx.background_executor().spawn(async move {
            let name = oni_i18n::named(&paths::name(&at));
            match presence::of(&at, &Computer::system()) {
                Presence::Missing => {}
                Presence::Present => return Err(oni_i18n::tr!("“{name}” is there again: nothing was forgotten.", name = name)),
                _ => return Err(oni_i18n::tr!("“{name}” is out of reach, not gone: ONI keeps it until its disk is back.", name = name)),
            }
            let index = index().ok_or_else(|| tr("The library index cannot be opened").to_string())?;
            let gone = index.forget(&at).map_err(|e| oni_i18n::tr!("The library index could not be changed: {error}", error = e))?;
            let mut prints: Vec<String> = gone.iter().map(|e| e.fingerprint.clone()).filter(|f| !index.claims(f)).collect();
            prints.sort();
            prints.dedup();
            prints.iter().for_each(|p| oni_engine::thumbnails::forget(&support, p));
            Ok(())
        });
        cx.spawn(async move |this, cx| {
            let forgot = forgot.await;
            let _ = this.update(cx, |this, cx| {
                match forgot {
                    Err(why) => this.notice.tell(tr("Remove from Library"), why),
                    Ok(()) => {
                        this.forgotten(&folder);
                        this.unreached_forgotten(&folder, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The library's folders and folds under a folder forgotten, the library written where it was read from a file.
    fn forgotten(&mut self, folder: &str) {
        let support = self.support.clone();
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let failed = (nav.library.forget(folder) > 0 && nav.kept).then(|| nav.library.save(&support).err()).flatten();
        nav.model.unfolded.retain(|p| !paths::holds(folder, p));
        nav.facts.retain(|p, _| !paths::holds(folder, p));
        if let Some(e) = failed {
            self.notice.tell(tr("Something Went Wrong"), oni_i18n::tr!("The library cannot be saved: {error}", error = e));
        }
        self.remember_folds();
    }
}
