//! The menus the studio lays itself: a photo's on the selection, a library folder's, the export's presets and a line
//! field's choices.

use super::{Act, Entry, Popup, Spot};
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent, Pixels, Point, SharedString, Window};
use oni_engine::export_card::kept::summary;
use oni_engine::platform::{self, Platform};
use oni_i18n::tr;

impl Studio {
    /// A tile's menu, on the selection: a tile outside it is selected alone first, as the Finder does. Its sections:
    /// the look, the roll and projects, the files, Reset, the ONI Trash last; in the ONI Trash, Restore and the Finder.
    pub fn tile_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.cell_menu(i, at, true, cx);
    }

    /// A right click on the canvas: the open photo's menu, on the photos selected with it, Edit left out.
    pub fn canvas_menu(&mut self, e: &MouseDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.cell_menu(self.index, e.position, false, cx);
    }

    /// A photo's menu on the photos the gestures reach, `i` made one of them first: selected alone outside the gallery's
    /// selection, the keys standing on it; in the editor, a tree row's photo alone, the open one left as it is; Edit offered on one photo, from the
    /// gallery and on a row whose photo is not the open one.
    pub(super) fn cell_menu(&mut self, i: usize, at: Point<Pixels>, edit: bool, cx: &mut Context<Self>) {
        self.cell_menu_on(i, at, edit, None, cx);
    }

    /// `cell_menu`, on the photo rows the projects' tree gathered when `gathered` names them. A photo whose original is
    /// out of reach is counted first, and each verb that writes beside an original or moves it counts the others.
    pub(crate) fn cell_menu_on(&mut self, i: usize, at: Point<Pixels>, edit: bool, gathered: Option<Vec<String>>, cx: &mut Context<Self>) {
        let Some(photo) = self.paths.get(i).cloned() else { return };
        let scope = gathered.or_else(|| (self.editing && i != self.index).then(|| vec![photo]));
        if !self.editing && !self.selected.contains(&i) {
            self.selected = [i].into();
            (self.index, self.gallery.cursor) = (i, Some(i));
        }
        let edit = edit && scope.as_ref().map_or(!self.editing, |s| s.len() == 1);
        let reached = scope.clone().unwrap_or_else(|| self.targets());
        let counted = |count: usize, one: &'static str, many: String| SharedString::from(if count > 1 { many } else { tr(one).to_string() });
        if self.gallery.trash_open {
            let n = reached.len();
            let restore = Entry::new(counted(n, "Restore", oni_i18n::tr!("Restore {count} Photos", count = n)), Act::Restore).glyph("undo");
            let entries = vec![restore, Entry::new(platform::reveal(Platform::THIS), Act::Reveal).glyph("folder-search").ruled(true)];
            self.popup = Some(Popup { scope, ..Popup::new(Spot::At(at), entries, cx) });
            return cx.notify();
        }
        let here: Vec<&String> = reached.iter().filter(|p| !self.gallery.away.contains_key(*p)).collect();
        let (all, n) = (reached.len(), here.len());
        let (gone, any) = (all - n, n > 0);
        let mut entries = Vec::new();
        if gone > 0 {
            entries.push(Entry::new(oni_i18n::trn("{n} photo missing", "{n} photos missing", gone as u64), Act::Heading).glyph("warning"));
        }
        if edit {
            entries.push(Entry::new(oni_i18n::trc("photo", "Edit"), Act::Edit).glyph("pencil").ruled(gone > 0));
        }
        self.board_in();
        let can_paste = self.store.board.settings.is_some();
        entries.push(Entry::new(tr("Copy Settings…"), Act::Copy).glyph("copy").enabled(n == 1 && gone == 0).ruled(edit || gone > 0));
        let paste = counted(n, "Paste Settings", oni_i18n::tr!("Paste Settings ({count} photos)", count = n));
        entries.push(Entry::new(paste, Act::Paste).glyph("paste").enabled(can_paste && any));
        let new_roll = counted(n, "Move into a New Roll…", oni_i18n::tr!("Move into a New Roll… ({count} photos)", count = n));
        entries.push(Entry::new(new_roll, Act::NewRoll).glyph("film-roll").enabled(any).ruled(true));
        // Ungroup counts the photos a roll holds, as their sidecars name it.
        let indexed = |p: &str| self.projects.rows.iter().find(|e| e.path == p).is_some_and(|e| e.film.is_some());
        let j = here.iter().filter(|p| self.gallery.gear.get(p.as_str()).map_or_else(|| indexed(p), |e| e.film.is_some())).count();
        entries.push(Entry::new(counted(j, "Ungroup", oni_i18n::tr!("Ungroup ({count} photos)", count = j)), Act::Ungroup).glyph("arrow-expand").enabled(j > 0));
        let new_project = counted(all, "New Project from This Photo", oni_i18n::tr!("New Project from {count} Photos", count = all));
        entries.push(Entry::new(new_project, Act::NewProject).glyph("sticky-note"));
        let to_project = |(k, name): (usize, String)| Entry::new(name, Act::AddToProject(k)).glyph("sticky-note");
        if !self.projects.file.projects.is_empty() {
            let projects = self.project_names().into_iter().enumerate().map(to_project).collect();
            entries.push(Entry::new(tr("Add to Project"), Act::AddTo).glyph("plus").opening(projects));
        }
        let members = self.member_projects(&reached);
        if !members.is_empty() {
            let projects = members.into_iter().map(|(id, name)| Entry::new(name, Act::RemoveFromProject(id)).glyph("sticky-note")).collect();
            entries.push(Entry::new(tr("Remove from Project"), Act::AddTo).glyph("minus").opening(projects));
        }
        entries.push(Entry::new(counted(n, "Export…", oni_i18n::tr!("Export… ({count} photos)", count = n)), Act::Export).glyph("share-ios").enabled(any).ruled(true));
        let reveal = if n > 1 { platform::reveal_photos(Platform::THIS, n) } else { platform::reveal(Platform::THIS).to_string() };
        entries.push(Entry::new(reveal, Act::Reveal).glyph("folder-search").enabled(any));
        let reset = counted(n, "Reset Settings", oni_i18n::tr!("Reset Settings ({count} photos)", count = n));
        entries.push(Entry::new(reset, Act::Reset).glyph("history").enabled(any).ruled(true));
        let trash = counted(n, "Move to ONI Trash", oni_i18n::tr!("Move {count} Photos to ONI Trash", count = n));
        entries.push(Entry::new(trash, Act::Trash).glyph("trash").enabled(any).ruled(true));
        let entries = entries.into_iter().map(|e| match chord(&e.act, Platform::THIS) {
            Some(keys) => e.chord(keys),
            None => e,
        });
        self.popup = Some(Popup { scope, ..Popup::new(Spot::At(at), entries.collect(), cx) });
        cx.notify();
    }

    /// The projects showing any of `photos`, as (id, name) in the file's order: those Remove from Project offers.
    fn member_projects(&self, photos: &[String]) -> Vec<(oni_settings::Id, String)> {
        let photos = photos.iter().cloned().collect();
        let reach = oni_library::project::Reach::rows(&self.projects.rows);
        oni_library::project::shown_in(&self.projects.file.projects, &reach, &photos).into_iter().map(|(p, _)| (p.id, p.name.clone())).collect()
    }

    /// Reset Settings on a tree row's photos, the open photo left as it is: each back to its rests and what its
    /// automations keep, as the gallery resets its selection; a photo whose original is away left out, said.
    pub(super) fn reset_scope(&mut self) {
        if self.moving_said(tr("Reset Settings")) {
            return;
        }
        let targets = self.targets();
        self.store.reset_frames_read(&targets, oni_engine::measuring::kept, oni_engine::measuring::white::kept);
        self.failure_told(tr("Reset Settings"));
        targets.iter().for_each(|t| self.gallery.drawer.ask_first(t));
    }

    /// Edit on a menu's photo: a tree row's opened in the open one's place, else the gallery's photo opened.
    pub(super) fn edit_scope(&mut self, cx: &mut Context<Self>) {
        match self.scope.take().and_then(|s| s.first().and_then(|p| self.paths.iter().position(|q| q == p))) {
            Some(i) => self.walk_to(i, cx),
            None => self.edit(cx),
        }
    }

    /// `photos` out of their roll's group, one step, their gear read again from what it wrote so the line and its count
    /// follow them; a photo whose original is away left out, said under the gesture's name.
    pub(crate) fn ungroup(&mut self, photos: Vec<String>, cx: &mut Context<Self>) {
        if self.moving_said(tr("Ungroup")) {
            return cx.notify();
        }
        let changed = self.store.apply_film(&photos, None, tr("Ungroup")) > 0;
        self.failure_told(tr("Ungroup"));
        if changed {
            self.gallery.gear.extend(crate::gallery::medals::read(&photos).2);
            if self.scope.is_some() { self.landed(cx) } else { self.pasted(cx) }
        }
    }

    /// A library folder's menu: Open, Rename…, the roll, New Folder Inside, Show in Finder, then a library's own folder
    /// taken off it; out of reach, the lines that would write under it shown out of reach, the folder above it standing
    /// in for it in the Finder; a folder gone offers Locate… and Remove from Library….
    pub fn folder_menu(&mut self, path: String, at: Point<Pixels>, cx: &mut Context<Self>) {
        let presence = self.folder_presence(&path);
        let (present, gone) = (presence.is_present(), presence == oni_library::presence::Presence::Missing);
        let roll = oni_library::folders::roll(&path).is_some();
        let shown = match present {
            true => Entry::new(platform::reveal(Platform::THIS), Act::RevealFolder(path.clone())).glyph("folder-search"),
            false => Entry::new(tr("Show the Parent Folder"), Act::RevealFolder(oni_library::paths::parent(&path))).glyph("arrow-up"),
        };
        let mut entries = vec![Entry::new(tr("Open"), Act::Open(path.clone())).glyph("folder-open")];
        if gone {
            entries.push(Entry::new(tr("Locate…"), Act::Locate(path.clone())).glyph("folder-search"));
        }
        let (glyph, word) = if roll { ("folder", tr("Back to a Folder")) } else { ("film-roll", tr("Make a Roll")) };
        entries.extend([
            Entry::new(tr("Rename…"), Act::Rename(path.clone())).glyph("pencil").enabled(present).ruled(true),
            Entry::new(word, Act::Roll(path.clone(), !roll)).glyph(glyph).enabled(present),
            Entry::new(tr("New Folder Inside"), Act::NewFolder(path.clone())).glyph("folder-plus").enabled(present),
            shown.ruled(true),
        ]);
        // A disk away keeps its folders whatever: only a folder gone from a disk that answers is forgotten.
        if gone {
            entries.push(Entry::new(tr("Remove from Library…"), Act::Forget(path)).glyph("minus").ruled(true));
        } else if self.listed(&path) {
            entries.push(Entry::new(tr("Remove from Library"), Act::Unlist(path)).glyph("minus").ruled(true));
        }
        self.popup = Some(Popup::new(Spot::At(at), entries, cx));
        cx.notify();
    }

    /// The export's presets under their picker, the built-in ones then those saved, each over what it writes, the one
    /// the settings equal checked; then the saved one lit renamed or removed, and the settings saved, out of reach
    /// while a preset holds them already.
    pub fn preset_menu(&mut self, _at: Point<Pixels>, cx: &mut Context<Self>) {
        use oni_export::presets::Preset;
        let (s, kept) = (self.export_kept(), self.kept_presets());
        let lit = Self::lit_preset(&kept, &s);
        let built = Preset::ALL.iter().map(|p| (tr(p.raw_value()).to_string(), p.applied(&s)));
        let presets = built.chain(kept.iter().map(|k| (k.name.clone(), k.settings.clone()))).enumerate().map(|(i, (name, settings))| {
            Entry::new(name, Act::Preset(i)).note(summary(&settings)).checked(lit == Some(i)).ruled(i == Preset::ALL.len())
        });
        let mut actions: Vec<Entry> = self.preset_actions().into_iter().map(|(line, at, remove)| {
            Entry::new(line, if remove { Act::RemovePreset(at.unwrap_or(0)) } else { Act::NamePreset(at) })
        }).collect();
        if !actions.iter().any(|e| matches!(e.act, Act::NamePreset(None))) {
            actions.push(Entry::new(tr("Save as Preset…"), Act::NamePreset(None)).enabled(false));
        }
        let actions = actions.into_iter().enumerate().map(|(k, e)| e.ruled(k == 0));
        self.popup = Some(Popup::new(Spot::Under("export-preset".into()), presets.chain(actions).collect(), cx));
        cx.notify();
    }

    /// The flat-field masks under their picker, the open photo's or the roll's: none, the shipped one while it is
    /// chosen, a missing one, then each loaded.
    pub fn mask_menu(&mut self, cx: &mut Context<Self>) {
        let (entries, shown) = (oni_engine::flat_fields::entries(&self.support), self.mask_shown());
        let lines = oni_engine::masks::mask_options(&shown, &entries).into_iter();
        let lines = lines.map(|(line, title)| Entry::new(title, Act::Mask(line))).collect();
        self.popup = Some(Popup::new(Spot::Under(self.mask_picker().into()), lines, cx));
        cx.notify();
    }

    /// A line field's list under its chevron, its choice written as if typed.
    pub fn line_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let entries = self.line_choices(i).into_iter().map(|choice| Entry::new(choice.clone(), Act::Line(i, choice))).collect();
        self.popup = Some(Popup::new(Spot::At(at), entries, cx));
        cx.notify();
    }
}

/// The chord the menu bar answers for a photo menu's line, as `platform` prints it; none where the bar has none.
fn chord(act: &Act, platform: Platform) -> Option<String> {
    let k = platform::keys(platform);
    Some(match act {
        Act::Copy => format!("{}C", k.command),
        Act::Paste => format!("{}V", k.command),
        Act::Reset => format!("{}R", k.command_shift),
        Act::NewRoll => format!("{}G", k.command_shift),
        Act::Ungroup => format!("{}G", k.option_command_shift),
        Act::Export => format!("{}E", k.command),
        Act::Trash => format!("{}{}", k.command, k.delete),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Mac chord as the key bindings write it: Command, Option, Shift, then the key.
    fn bound(chord: &str) -> String {
        let mut keys: Vec<String> = [('⌘', "cmd"), ('⌥', "alt"), ('⇧', "shift")].iter().filter(|(m, _)| chord.contains(*m)).map(|(_, k)| k.to_string()).collect();
        let key = chord.trim_start_matches(['⌘', '⌥', '⇧']);
        keys.push(if key == "⌫" { "backspace".into() } else { key.to_lowercase() });
        keys.join("-")
    }

    #[test]
    fn each_photo_line_prints_the_chord_the_menu_bar_answers() {
        let bar = include_str!("../menus.rs");
        let acts = [
            (Act::Copy, "CopySettings"),
            (Act::Paste, "PasteSettings"),
            (Act::Reset, "ResetSettings"),
            (Act::NewRoll, "NewRoll"),
            (Act::Ungroup, "Ungroup"),
            (Act::Export, "Export"),
            (Act::Trash, "Remove"),
        ];
        for (act, action) in acts {
            let printed = chord(&act, Platform::Mac).expect("a chord");
            assert!(bar.contains(&format!("KeyBinding::new(\"{}\", {action},", bound(&printed))), "{printed} is not {action}'s binding");
        }
        assert_eq!(chord(&Act::Ungroup, Platform::Windows).as_deref(), Some("Ctrl+Alt+Shift+G"));
        assert_eq!(chord(&Act::Edit, Platform::Mac), None, "Edit has no chord of its own");
        // Twin: a chord the bar binds to nothing is told apart.
        assert!(!bar.contains(&format!("KeyBinding::new(\"{}\", Export,", bound("⇧⌘E"))));
    }
}
