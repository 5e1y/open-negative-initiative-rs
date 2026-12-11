//! Move into a New Roll…: a dated folder in the photos' folder, the photos, their
//! passes and every file beside them moved in, one step that ⌘Z walks back; the gallery follows the photos moved.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_i18n::{tr, trn};
use oni_library::paths;
use oni_library::history::Move;
use oni_library::roll_folder::{self, Plan, Walked};
use std::collections::BTreeSet;
use std::path::Path;

/// The confirm a planned roll asks: its title naming the photos, its message the folder made and the files moved, and
/// its answers, the move first.
fn asked(plan: &Plan) -> (String, String, [String; 2]) {
    let title = trn("Move This Photo into a New Roll?", "Move {n} Photos into a New Roll?", plan.picked as u64);
    let mut message = oni_i18n::tr!(
        "ONI makes the folder “{folder}” in “{parent}” and moves {files} into it: the photos, their sidecars and what other apps keep beside them. Undo puts them back.",
        folder = plan.name,
        parent = paths::name(&plan.parent),
        files = trn("one file", "{n} files", plan.files as u64)
    );
    if plan.absent > 0 {
        message.push(' ');
        message.push_str(&trn("One photo stays out: its original cannot be found.", "{n} photos stay out: their originals cannot be found.", plan.absent as u64));
    }
    (title, message, [trn("Move Photo", "Move {n} Photos", plan.picked as u64), tr("Cancel").to_string()])
}

impl Studio {
    /// The selection's folder laid out off the interface thread, then the confirm naming the folder made and counting
    /// the files moved; photos of several folders are refused, with the reason.
    pub fn ask_new_roll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_new_roll_of(self.targets(), window, cx);
    }

    /// Move into a New Roll… on the photos prepared with the open photo's roll, the open one among them.
    pub fn ask_roll_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.targets().first().cloned().filter(|_| self.editing) else { return };
        let members = self.store.roll_key().map(|k| self.store.measured_with(k)).unwrap_or_default();
        let ordered = self.paths.iter().filter(|p| **p == open || members.contains(*p)).cloned().collect();
        self.ask_new_roll_of(ordered, window, cx);
    }

    fn ask_new_roll_of(&mut self, ordered: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy_said() {
            return cx.notify();
        }
        let parent = match roll_folder::one_folder(&ordered) {
            Ok(parent) => parent,
            Err(why) => return self.say(why, cx),
        };
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("planning a roll".into()).spawn(move || {
            let dates = ordered.iter().filter_map(|p| oni_library::relink::stamp(Path::new(p))?.captured_at);
            let earliest = dates.reduce(|a, b| if b < a { b } else { a }).unwrap_or_else(oni_settings::Date::now);
            drop(tx.send(roll_folder::plan(&ordered, earliest, &parent)));
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(plan) = rx.await else { return };
            if plan.units.is_empty() {
                let why = if plan.absent > 0 { oni_library::refusal::left_out(plan.absent) } else { tr("Nothing could move: every name is taken in the roll's folder.").into() };
                let _ = this.update(cx, |this, cx| this.say(why, cx));
                return;
            }
            let (title, message, answers) = asked(&plan);
            let keys: Vec<&str> = answers.iter().map(String::as_str).collect();
            let Ok(answer) = cx.update(|window, cx| window.prompt(PromptLevel::Info, &title, Some(message.as_str()), &keys, cx)) else { return };
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.lay_new_roll(plan, cx));
            }
        })
        .detach();
    }

    /// The roll planned and laid with no confirm, for a scripted step.
    pub fn new_roll_unasked(&mut self, cx: &mut Context<Self>) {
        let ordered = self.targets();
        if let Ok(parent) = roll_folder::one_folder(&ordered) {
            self.lay_new_roll(roll_folder::plan(&ordered, oni_settings::Date::now(), &parent), cx);
        }
    }

    /// The confirmed roll: the open photo left, its folder made and each frame moved whole off this thread; refused while
    /// a photo it moves keeps settings no disk took, which would stay behind.
    pub fn lay_new_roll(&mut self, plan: Plan, cx: &mut Context<Self>) {
        if self.busy_said() {
            return cx.notify();
        }
        self.back(cx);
        let moving: Vec<Move> = plan.units.iter().flat_map(|u| u.moves.iter().cloned()).collect();
        if let Some(said) = self.unsaved_among(&moving) {
            return self.say(said, cx);
        }
        let photos = moving.iter().filter(|m| oni_library::library::is_importable(Path::new(&m.from))).map(|m| m.from.clone()).collect();
        let plan_parent = plan.parent.clone();
        let drafts = crate::prepare::draft::drafts_drained();
        let run = move || {
            // The drafts queued and the sidecar writes posted for the photos land before they move.
            drafts();
            oni_settings::sidecar::pending::settle_under(&moving.iter().map(|m| Path::new(&m.from)).collect::<Vec<_>>());
            roll_folder::carry_out(&plan, &roll_folder::rename_new).map_err(|e| oni_library::refusal::cause(&e))
        };
        self.on_disk((tr("Moving the photos into the roll").to_string(), photos), run, move |this, made, cx| match made {
            Err(e) => this.say(oni_i18n::tr!("The roll's folder could not be made: {e}", e = e), cx),
            Ok(made) => {
                if let Some(said) = roll_folder::said(&made.carried) {
                    this.told_in(tr("New Roll"), said, Some(plan_parent));
                }
                let moves = made.disk.moves.clone();
                this.store.record_disk(made.disk, tr("New Roll"));
                this.store.forget_measured();
                this.follow(&moves, cx);
            }
        }, cx);
    }

    /// The refusal of a move carrying a photo whose latest settings a disk refused, named: its sidecar would move without
    /// them. A photo kept unsaved that stays where it is refuses nothing.
    fn unsaved_among(&self, moving: &[Move]) -> Option<String> {
        let kept = self.store.unsaved().into_iter().find(|u| moving.iter().any(|m| paths::holds(&m.from, &u.path)))?;
        let name = oni_i18n::named(&paths::name(&kept.path));
        Some(oni_i18n::tr!("Nothing was moved, as the settings of “{name}” could not be saved: {error}", name = name, error = kept.message))
    }

    /// An undo or a redo whose step moved files, handed by the store: the walk run off this thread, the gallery
    /// following the photos; whether one was handed.
    pub fn walk_handed(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(walk) = self.store.walking.take() else { return false };
        self.back(cx);
        let undoing = walk.undoing;
        let busy = if undoing { tr("Putting the photos back") } else { tr("Moving the photos into the roll again") };
        let photos = walk.disk.moves.iter().filter(|m| oni_library::library::is_importable(Path::new(&m.from))).map(|m| m.from.clone()).collect();
        let run = move || {
            let moved: Vec<&Path> = walk.disk.moves.iter().flat_map(|m| [Path::new(&m.from), Path::new(&m.to)]).collect();
            oni_settings::sidecar::pending::settle_under(&moved);
            roll_folder::walk(&walk, &roll_folder::rename_new)
        };
        self.on_disk((busy.to_string(), photos), run, move |this, walked, cx| this.walked(undoing, walked, cx), cx);
        true
    }

    fn walked(&mut self, undoing: bool, walked: Walked, cx: &mut Context<Self>) {
        if walked.refused {
            self.store.walk_refused(undoing);
        }
        if let Some(said) = walked.said {
            self.told_in(if undoing { tr("Undo") } else { tr("Redo") }, said, walked.left_in);
        }
        self.store.forget_measured();
        self.follow(&walked.made, cx);
    }

    /// The gallery after a move: the folder the photo shown, or the first listed photo the disk moved, went to, the
    /// selection kept on the photos that moved with it.
    pub fn follow(&mut self, moves: &[Move], cx: &mut Context<Self>) {
        // The store first: the open frame's next write and the edits kept unsaved go to the new paths.
        self.store.follow(moves);
        let pairs: Vec<(String, String)> = moves.iter().map(|m| (m.from.clone(), m.to.clone())).collect();
        self.projects_follow(&pairs);
        self.index_shown_after(pairs, cx);
        let moved = |p: &str| moves.iter().find(|m| paths::holds(&m.from, p)).map(|m| paths::moved(p, &m.from, &m.to));
        let went: Vec<(usize, String)> = self.paths.iter().enumerate().filter_map(|(i, p)| Some((i, moved(p)?))).collect();
        let Some((_, lead)) = went.iter().find(|(i, _)| *i == self.index).or(went.first()).cloned() else { return };
        self.leave_read();
        // A project shown stays shown, its photos where they went, as a folder of rolls does until it is read again; a
        // folder is listed again, never left empty.
        let carried: Vec<String> = self.paths.iter().map(|p| moved(p).unwrap_or_else(|| p.clone())).collect();
        let rolls = self.projects.showing.is_none() && self.gallery.sides.bands.is_some();
        let listed = match self.projects.showing {
            _ if rolls => carried,
            Some(_) => carried,
            None => Some(crate::library::folder::photos(Path::new(&paths::parent(&lead)))).filter(|l| !l.is_empty()).unwrap_or(carried),
        };
        let picked: BTreeSet<String> = went.iter().filter(|(i, _)| self.selected.contains(i)).map(|(_, to)| to.clone()).collect();
        self.paths = listed;
        self.store.set_archive_paths(self.paths.clone());
        self.index = self.paths.iter().position(|p| *p == lead).unwrap_or(0);
        self.selected = self.paths.iter().enumerate().filter(|(_, p)| picked.contains(*p)).map(|(i, _)| i).collect();
        self.selected.insert(self.index);
        if self.projects.showing.is_none() {
            (self.gallery.filter, self.roll) = (Default::default(), None);
        }
        if rolls {
            return self.rolls_followed(&moved, picked, cx);
        }
        let paths = &self.paths;
        for gone in self.gallery.tiles.retain(|p| paths.contains(p)) {
            cx.drop_image(gone, None);
        }
        self.unprepared_read();
        (self.gallery.medals, self.gallery.trashed, self.gallery.gear) = crate::gallery::medals::read(&self.paths);
        self.paths.iter().for_each(|p| self.gallery.drawer.ask(p));
        cx.notify();
    }

    /// A New Roll refused, said under its name.
    fn say(&mut self, said: String, cx: &mut Context<Self>) {
        self.told_in(tr("New Roll"), said, None);
        cx.notify();
    }

    /// The notice of a gesture on the disk, titled with it, its Show in Finder key on `folder` where what it moved, or
    /// could not, lies.
    pub fn told_in(&mut self, title: &str, said: String, folder: Option<String>) {
        self.notice.tell(title, said);
        if let Some(folder) = folder {
            let word = oni_engine::platform::reveal(oni_engine::platform::Platform::THIS);
            self.notice.act(word, move |_, _| oni_engine::system::reveal(Path::new(&folder)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::asked;
    use oni_library::roll_folder;

    #[test]
    fn the_confirm_names_the_folder_made_and_counts_every_file_moved() {
        let scans = std::env::temp_dir().join(format!("oni-studio-new-roll-{}", std::process::id())).join("Scans");
        std::fs::create_dir_all(&scans).unwrap();
        for (name, bytes) in [("A.tif", "a"), ("B.tif", "b"), ("A.tif.xmp", "darktable"), ("B.tif.pp3", "rawtherapee")] {
            std::fs::write(scans.join(name), bytes).unwrap();
        }
        let photo = |n: &str| scans.join(n).to_string_lossy().into_owned();
        let parent = scans.to_string_lossy().into_owned();
        let now = oni_settings::Date::now();
        let plan = roll_folder::plan(&[photo("A.tif"), photo("B.tif")], now, &parent);
        let (title, message, [key, _]) = asked(&plan);
        assert_eq!(title, "Move 2 Photos into a New Roll?");
        assert!(message.contains(&format!("“{}” in “Scans”", roll_folder::dated(now))) && message.contains("moves 4 files into it"), "{message}");
        assert_eq!(key, "Move 2 Photos");
        // Twin: one photo is named alone, with the two files that move with it.
        let (title, message, [key, _]) = asked(&roll_folder::plan(&[photo("A.tif")], now, &parent));
        assert_eq!((title.as_str(), key.as_str()), ("Move This Photo into a New Roll?", "Move Photo"));
        assert!(message.contains("moves 2 files into it"), "{message}");
        let _ = std::fs::remove_dir_all(scans.parent().unwrap());
    }
}
