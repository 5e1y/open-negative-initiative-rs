//! The ONI Trash's rows under the folders: its own, its count while it holds photos, folding onto the folders its photos
//! were taken from, latest first; under the hand each row offers to restore what it holds, a right click its menu.

use super::head::Choice;
use super::rows::cut_title;
use super::{Lit, glyph, lit_row};
use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::ds;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Stateful, div, prelude::*};
use oni_engine::platform::{self, Platform};
use oni_i18n::{tr, trn};

/// The trash's own row in the navigator's folds, which keep it open or folded across launches.
pub(crate) const TRASH_ROW: &str = "oni-trash";

impl Studio {
    /// The trash's row, then while it is open the folders its photos were taken from, latest deletion first, each under
    /// its name and the folders above it where two names clash; a folder whose disk is away greyed, the one pressed lit.
    pub(super) fn trash_rows(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let held = self.trash_held();
        let open = self.trash_unfolded() && !held.is_empty();
        let fold = (!held.is_empty()).then(|| super::rows::chevron("oni-trash", open, tr("ONI Trash")));
        let chevron = div().id("oni-trash-fold").w(px(theme::CHEVRON_ZONE)).flex_none().children(fold);
        let chevron = chevron.child(crate::ds::geom::probe("oni-trash-fold"));
        let chevron = chevron.on_click(cx.listener(|this, _e, _w, cx| {
            cx.stop_propagation();
            this.trash_folded(cx);
        }));
        let help = (!held.is_empty()).then(|| tr("Restore every photo in the ONI Trash").to_string());
        let own = lit_row(SharedString::from("oni-trash"), 0, self.trash_lit("")).mt(px(theme::SPACE_SM)).group("oni-trash");
        let own = own.child(chevron).child(glyph("trash")).child(div().flex_1().min_w_0().child(tr("ONI Trash")));
        let own = self.restoring(own, "oni-trash", help, Choice::RestoreAll, held.len(), cx);
        // Its own row opens the trash and picks it, as a folder's opens the folder; pressed again it stays open.
        let own = own.on_click(cx.listener(|this, _e, _w, cx| this.trash_pressed(String::new(), cx)));
        let own = own.on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.trash_menu(None, e.position, cx)));
        let mut rows = vec![own.into_any_element()];
        if !open {
            return rows;
        }
        for (k, g) in self.gallery.frame.trash.iter().enumerate() {
            let id = format!("oni-trash-{k}");
            let (folder, n, title, trail) = (g.folder.clone(), g.entries.len(), g.heading_title(), g.trail());
            let (away, lit) = (!self.folder_presence(&folder).is_present(), self.trash_lit(&folder));
            let face = lit_row(SharedString::from(id.clone()), 1, lit).group(SharedString::from(id.clone())).child(div().w(px(theme::CHEVRON_ZONE)).flex_none());
            let face = face.when(away, |d| d.text_color(c(theme::TEXT_TERTIARY)));
            let trail = trail.map(|t| div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(format!("{t}/")));
            let face = face.child(glyph("folder")).children(trail).child(cut_title(&title));
            let help = trn("Restore this photo", "Restore these {n} photos", n as u64).to_string();
            let face = ds::Told::told(self.restoring(face, &id, Some(help), Choice::RestoreFolder(folder.clone()), n, cx), folder.clone());
            let pressed = folder.clone();
            let face = face.on_click(cx.listener(move |this, _e, _w, cx| this.trash_pressed(pressed.clone(), cx)));
            let face = face.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.trash_menu(Some(folder.clone()), e.position, cx)));
            rows.push(face.into_any_element());
        }
        rows
    }

    /// Whether the trash's row lies unfolded onto its folders.
    pub(crate) fn trash_unfolded(&self) -> bool {
        self.gallery.sides.nav.as_ref().is_some_and(|n| n.model.unfolded.contains(TRASH_ROW))
    }

    /// Whether the trash's row of `folder`, `""` its own, was the one last pressed while the trash shows.
    fn trash_picked(&self, folder: &str) -> bool {
        self.gallery.trash_open && self.gallery.trash_picked.as_deref() == Some(folder)
    }

    /// How the trash's row of `folder` is lit, `""` its own: its own selected while the trash shows, a folder's held
    /// once pressed, as it opens nothing of its own.
    fn trash_lit(&self, folder: &str) -> Option<Lit> {
        match folder {
            "" => self.gallery.trash_open.then_some(Lit::Selected),
            _ => self.trash_picked(folder).then_some(Lit::Held),
        }
    }

    /// A trash row pressed: the trash opened with no photo picked, the row lit; the row lit pressed again changes nothing.
    pub(crate) fn trash_pressed(&mut self, folder: String, cx: &mut Context<Self>) {
        if self.trash_picked(&folder) {
            return;
        }
        self.open_trash(cx);
        self.gallery.trash_picked = Some(folder);
        cx.notify();
    }

    /// A trash row's count, and under the hand its Restore key with what it restores said: the count while it holds none.
    fn restoring(&self, face: Stateful<Div>, id: &str, help: Option<String>, choice: Choice, count: usize, cx: &Context<Self>) -> Stateful<Div> {
        let count = (count > 0).then(|| div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(count.to_string()));
        let key = help.map(|help| {
            let key = ds::mini(SharedString::from(format!("{id}-restore")), None, Some(tr("Restore").into()), true);
            // Laid under the hand alone, so at rest the row's words run to its count.
            let key = key.hidden().group_hover(SharedString::from(id.to_string()), |s| s.flex());
            let key = key.on_click(cx.listener(move |this, _e, window, cx| {
                cx.stop_propagation();
                this.library_chosen(choice.clone(), window, cx);
            }));
            ds::Told::told(key, help)
        });
        face.children(key).children(count)
    }

    /// The trash's rows as the checks read them: whether unfolded, then each folder's name, trail, count, whether its
    /// disk answers and whether its row is lit; the gallery's bands and its column's key while the trash shows.
    pub(super) fn trash_state(&self) -> serde_json::Value {
        let open = self.gallery.sides.nav.as_ref().is_some_and(|n| n.model.unfolded.contains(TRASH_ROW));
        let folders = self.trash_groups().into_iter().map(|g| {
            let (present, picked) = (self.folder_presence(&g.folder).is_present(), self.trash_picked(&g.folder));
            let lit = self.trash_lit(&g.folder).map(|l| format!("{l:?}"));
            serde_json::json!({ "name": g.heading_title(), "trail": g.trail(), "count": g.entries.len(), "present": present, "picked": picked, "lit": lit })
        });
        let shown = self.shown();
        let bands = self.gallery.trash_open.then(|| self.gallery_bands(&shown).into_iter().map(|(t, c, p)| serde_json::json!([t, c, p.len()])).collect::<Vec<_>>());
        let key = self.gallery.trash_open.then(|| self.trash_key().map(|(words, _)| words));
        serde_json::json!({ "open": open, "count": self.trash_held().len(), "folders": folders.collect::<Vec<_>>(), "own_picked": self.trash_picked(""), "bands": bands, "key": key,
            "own_lit": self.trash_lit("").map(|l| format!("{l:?}")),
            "prepare_column": self.prepare_column_shown() })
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

    /// The trash's view opened, its own row and a folder's alike, the photos picked let go as a fresh opening's are.
    pub(crate) fn open_trash(&mut self, cx: &mut Context<Self>) {
        if !self.gallery.trash_open {
            self.toggle_trash(cx);
        }
        self.select(Default::default(), None, self.index, crate::gallery::Moves::NONE);
    }

    /// A folder's photos in the trash back in it, at once, as its row's key says.
    pub(crate) fn restore_trash_folder(&mut self, folder: &str, cx: &mut Context<Self>) {
        let photos = self.trash_groups().into_iter().find(|g| g.folder == folder).map(|g| g.entries.into_iter().map(|e| e.path).collect());
        self.restore_paths(folder.to_string(), photos.unwrap_or_default(), cx);
    }

    /// The trash's row's menu, Open then Restore All… while it holds a photo, or a folder's, the trash opened, its photos
    /// restored, then the folder shown apart.
    pub(super) fn trash_menu(&mut self, folder: Option<String>, at: Point<Pixels>, cx: &mut Context<Self>) {
        let held = self.trash_held();
        let library = |c: Choice| Act::Library(c);
        let entries = match folder {
            None => {
                let open = Entry::new(tr("Open"), library(Choice::OpenTrash)).glyph("folder-open");
                let all = (!held.is_empty()).then(|| Entry::new(tr("Restore All…"), library(Choice::RestoreAll)).glyph("undo"));
                std::iter::once(open).chain(all).collect()
            }
            Some(folder) => {
                let n = self.trash_groups().into_iter().find(|g| g.folder == folder).map_or(0, |g| g.entries.len());
                let present = self.folder_presence(&folder).is_present();
                vec![
                    Entry::new(tr("Open the ONI Trash"), library(Choice::OpenTrash)).glyph("folder-open"),
                    Entry::new(trn("Restore Photo", "Restore {n} Photos", n as u64), library(Choice::RestoreFolder(folder.clone()))).glyph("undo"),
                    Entry::new(platform::reveal(Platform::THIS), Act::RevealFolder(folder)).glyph("folder-search").enabled(present).ruled(true),
                ]
            }
        };
        self.popup = Some(Popup::new(Spot::At(at), entries, cx));
        cx.notify();
    }
}
