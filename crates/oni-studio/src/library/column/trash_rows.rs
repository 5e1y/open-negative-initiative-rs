//! The ONI Trash's rows under the folders: its own, its count while it holds photos, folding onto the folders its photos
//! were taken from, latest first; under the hand each row offers to restore what it holds, a right click its menu.

use super::head::Choice;
use super::rows::cut_title;
use super::{glyph, row};
use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::ds;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Stateful, div, prelude::*};
use oni_engine::platform::{self, Platform};
use oni_i18n::{tr, trn};
use oni_library::paths;
use std::collections::BTreeSet;

/// The trash's own row in the navigator's folds, which keep it open or folded across launches.
pub(crate) const TRASH_ROW: &str = "oni-trash";

/// The folders the trash's photos were taken from, each with its photos: in the order `latest` lists them, latest
/// first, then those it does not know yet.
pub(crate) fn trash_folders(held: &BTreeSet<String>, latest: &[String]) -> Vec<(String, Vec<String>)> {
    let mut folders: Vec<(String, Vec<String>)> = Vec::new();
    let known = latest.iter().filter(|p| held.contains(*p));
    for path in known.chain(held.iter().filter(|p| !latest.contains(p))) {
        let folder = paths::parent(path);
        match folders.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, photos)) => photos.push(path.clone()),
            None => folders.push((folder, vec![path.clone()])),
        }
    }
    folders
}

impl Studio {
    /// The trash's row, then while it is open the folders its photos were taken from.
    pub(super) fn trash_rows(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let held = self.trash_held();
        let open = self.gallery.sides.nav.as_ref().is_some_and(|n| n.model.unfolded.contains(TRASH_ROW)) && !held.is_empty();
        let fold = (!held.is_empty()).then(|| super::rows::chevron("oni-trash", open, tr("ONI Trash")));
        let chevron = div().id("oni-trash-fold").w(px(theme::CHEVRON_ZONE)).flex_none().children(fold);
        let chevron = chevron.child(crate::ds::geom::probe("oni-trash-fold"));
        let chevron = chevron.on_click(cx.listener(|this, _e, _w, cx| {
            cx.stop_propagation();
            this.trash_folded(cx);
        }));
        let help = (!held.is_empty()).then(|| tr("Restore every photo in the ONI Trash").to_string());
        let own = row(SharedString::from("oni-trash"), 0, self.gallery.trash_open).mt(px(theme::SPACE_SM)).group("oni-trash");
        let own = own.child(chevron).child(glyph("trash")).child(div().flex_1().min_w_0().child(tr("ONI Trash")));
        let own = self.restoring(own, "oni-trash", help, Choice::RestoreAll, held.len(), cx);
        // Its own row opens the trash and, pressed again, leaves it for the folder it hid.
        let own = own.on_click(cx.listener(|this, _e, _w, cx| this.toggle_trash(cx)));
        let own = own.on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.trash_menu(None, e.position, cx)));
        let mut rows = vec![own.into_any_element()];
        if !open {
            return rows;
        }
        for (k, (folder, photos)) in trash_folders(&held, &self.projects.trashed).into_iter().enumerate() {
            let id = format!("oni-trash-{k}");
            let face = row(SharedString::from(id.clone()), 1, false).group(SharedString::from(id.clone())).child(div().w(px(theme::CHEVRON_ZONE)).flex_none());
            let face = face.child(glyph("folder")).child(cut_title(&paths::name(&folder)));
            let help = trn("Restore this photo", "Restore these {n} photos", photos.len() as u64).to_string();
            let face = ds::Told::told(self.restoring(face, &id, Some(help), Choice::RestoreFolder(folder.clone()), photos.len(), cx), folder.clone());
            let face = face.on_click(cx.listener(|this, _e, _w, cx| this.open_trash(cx)));
            let asked = folder.clone();
            let face = face.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.trash_menu(Some(asked.clone()), e.position, cx)));
            rows.push(face.into_any_element());
        }
        rows
    }

    /// A trash row's count, and under the hand its Restore key with what it restores said: the count while it holds none.
    fn restoring(&self, face: Stateful<Div>, id: &str, help: Option<String>, choice: Choice, count: usize, cx: &Context<Self>) -> Stateful<Div> {
        let count = (count > 0).then(|| div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(count.to_string()));
        let key = help.map(|help| {
            let key = ds::mini(SharedString::from(format!("{id}-restore")), None, Some(tr("Restore").into()), true);
            let key = key.invisible().group_hover(SharedString::from(id.to_string()), |s| s.visible());
            let key = key.on_click(cx.listener(move |this, _e, window, cx| {
                cx.stop_propagation();
                this.library_chosen(choice.clone(), window, cx);
            }));
            ds::Told::told(key, help)
        });
        face.children(key).children(count)
    }

    /// The trash's rows as the checks read them: whether open, then each folder's name and count.
    pub(super) fn trash_state(&self) -> serde_json::Value {
        let open = self.gallery.sides.nav.as_ref().is_some_and(|n| n.model.unfolded.contains(TRASH_ROW));
        let folders = trash_folders(&self.trash_held(), &self.projects.trashed).into_iter().map(|(f, p)| serde_json::json!({ "name": paths::name(&f), "count": p.len() }));
        serde_json::json!({ "open": open, "count": self.trash_held().len(), "folders": folders.collect::<Vec<_>>() })
    }

    /// The trash's chevron: its folders shown under it or folded away, kept across launches.
    fn trash_folded(&mut self, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        if !nav.model.unfolded.remove(TRASH_ROW) {
            nav.model.unfolded.insert(TRASH_ROW.to_string());
        }
        self.remember_folds();
        cx.notify();
    }

    /// The trash's view opened, its own row and a folder's alike.
    pub(crate) fn open_trash(&mut self, cx: &mut Context<Self>) {
        if !self.gallery.trash_open {
            self.toggle_trash(cx);
        }
    }

    /// A folder's photos in the trash back in it, at once, as its row's key says.
    pub(crate) fn restore_trash_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        let photos = trash_folders(&self.trash_held(), &self.projects.trashed).into_iter().find(|(f, _)| f == folder).map(|(_, p)| p);
        self.restore_paths(folder.to_string(), photos.unwrap_or_default(), cx);
    }

    /// The trash's row's menu, Open then Restore All…, or a folder's, the trash opened, its photos restored or shown.
    pub(super) fn trash_menu(&mut self, folder: Option<String>, at: Point<Pixels>, cx: &mut Context<Self>) {
        let held = self.trash_held();
        let library = |c: Choice| Act::Library(c);
        let entries = match folder {
            None => {
                let open = Entry::new(tr("Open"), library(Choice::OpenTrash)).glyph("folder-open");
                vec![open, Entry::new(tr("Restore All…"), library(Choice::RestoreAll)).glyph("undo").enabled(!held.is_empty()).ruled(true)]
            }
            Some(folder) => {
                let n = trash_folders(&held, &self.projects.trashed).into_iter().find(|(f, _)| *f == folder).map_or(0, |(_, p)| p.len());
                vec![
                    Entry::new(tr("Open the ONI Trash"), library(Choice::OpenTrash)).glyph("trash"),
                    Entry::new(trn("Restore Photo", "Restore {n} Photos", n as u64), library(Choice::RestoreFolder(folder.clone()))).glyph("undo").ruled(true),
                    Entry::new(platform::reveal(Platform::THIS), Act::RevealFolder(folder)).glyph("search"),
                ]
            }
        };
        self.popup = Some(Popup::new(Spot::At(at), entries, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trash_lists_its_folders_latest_first() {
        let held: BTreeSet<String> = ["/a/1.nef", "/a/2.nef", "/b/3.nef", "/c/4.nef"].map(String::from).into();
        let latest = ["/b/3.nef", "/a/2.nef", "/a/1.nef"].map(String::from);
        let folders = trash_folders(&held, &latest);
        let laid: Vec<(&str, usize)> = folders.iter().map(|(f, p)| (f.as_str(), p.len())).collect();
        assert_eq!(laid, [("/b", 1), ("/a", 2), ("/c", 1)], "the folder deleted from last first, one the index lacks after");
        // Twin: in the paths' own order the folders would not stand latest first.
        assert_ne!(trash_folders(&held, &[]).first().map(|(f, _)| f.as_str()), Some("/b"));
    }
}
