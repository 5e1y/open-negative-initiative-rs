//! The gallery's library column, as `oni_library::navigator` walks it: the library's folders under
//! their heading, each unfolded one listed off the interface thread, a click opening its folder in the gallery.

use crate::studio::Studio;
use gpui::{Context, Window};
use oni_library::navigator::{Navigation, is_heading};
use std::collections::HashMap;
use oni_library::paths;
use oni_library::places::{Places, VERSION};
use oni_library::roots::Roots;
use std::path::Path;

/// The library's walk, its folders, and the rows laid from them.
pub struct Nav {
    pub(crate) model: Navigation,
    pub(crate) library: Places,
    /// Whether the library was read from its file, which it is then written back to; else it lives this run alone.
    pub(crate) kept: bool,
    /// The folder the gallery shows, which the walk reveals.
    pub(crate) shown: String,
    pub(crate) rows: Vec<(String, usize)>,
    /// The folder whose name is being typed, in its row.
    pub renaming: Option<(String, gpui::Entity<crate::ds::text_field::Field>)>,
    /// Each folder's roll and reach, as its last listing found them.
    pub(crate) facts: HashMap<String, crate::library::tree::Facts>,
    /// The folds as last written to the preferences.
    pub(crate) remembered: Option<(Vec<String>, Vec<String>)>,
    /// The archive's tree beside a photo, the folders a hand folded in it, each roll's stock once read.
    pub(crate) archive: crate::library::column::rows::Tree,
    pub(crate) archive_on: Option<ArchiveOn>,
    pub(crate) folded: std::collections::HashSet<String>,
    pub(crate) stocks: HashMap<String, Option<&'static str>>,
    /// The trees' layouts in the gallery and beside a photo, each kept in the preferences.
    pub(crate) layouts: [oni_engine::sidebar::Layout; 2],
    /// The column's room under its tabs, and the folders' height over the photos beside a photo, with where a drag of
    /// the line under them began and their height then.
    pub(crate) room: f32,
    pub(crate) height: f32,
    pub(crate) dividing: Option<(f32, f32)>,
    /// The keys the folders hold after a press on them, and whether a key has acted since, ringing its row.
    pub(crate) focus: gpui::FocusHandle,
    pub(crate) ringed: bool,
    /// The keys the projects' tree holds after a press on it.
    pub(crate) project_keys: gpui::FocusHandle,
}

/// What the archive's rows were laid on: the photos listed, shown and placed, the rolls, the folds, the stocks read, the
/// photos open and the tree's layout and height; they are laid again only once one of these moves.
pub(crate) struct ArchiveOn {
    pub paths: Vec<String>,
    pub shown: Vec<usize>,
    pub places: Vec<(usize, usize)>,
    pub rolls: Option<crate::gallery::bands::Bands>,
    pub folded: std::collections::HashSet<String>,
    pub stocks: usize,
    pub open: std::collections::BTreeSet<usize>,
    pub layout: oni_engine::sidebar::Layout,
    pub height: f32,
}

/// The gallery's two columns, the library on the left and the roll's Info on the right, and the rolls between them.
#[derive(Default)]
pub struct Sides {
    pub bands: Option<crate::gallery::bands::Bands>,
    /// The home and the disks mounted, none until first read.
    pub mounted: Option<Vec<String>>,
    pub nav: Option<Nav>,
    pub info: Option<crate::gallery::info::Info>,
    pub project: Option<crate::gallery::side_column::ProjectInfo>,
    /// The library's places the launch could not bring from the former app, never written this run.
    pub places_due: bool,
}

impl Studio {
    /// Both columns laid on the folder the gallery shows.
    pub fn lay_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A gallery showing no photo has no roll to describe.
        match self.paths.is_empty() {
            true => self.gallery.sides.info = None,
            false => self.lay_info(window, cx),
        }
        self.lay_project_info(window, cx);
        self.lay_nav(cx);
        self.lay_archive(cx);
        self.lay_projects_tree();
    }

    /// The walk made once, the folder shown joining the library as one opened in the app does, the rows laid and the
    /// folders they unfold read.
    fn lay_nav(&mut self, cx: &mut Context<Self>) {
        let (support, due, folder) = (self.support.clone(), self.gallery.sides.places_due, self.shown_folder());
        let away = self.gallery.unreached.as_ref().is_some_and(|(_, p)| !p.is_present());
        let mut making = None;
        let nav = self.gallery.sides.nav.get_or_insert_with(|| {
            let read = Places::load(&support);
            let kept = read.is_some() && !due;
            // No library stands: the favourites shown until the one made from them lands.
            let library = match read {
                Some(read) => read,
                None if due => Places { version: VERSION, places: Vec::new() },
                None => making.insert(Places::favourites(&support).unwrap_or_else(|| Places::seeded(&Roots::load(&support)))).clone(),
            };
            let model = crate::library::tree::remembered(&oni_engine::preferences::Preferences::load(&support));
            let remembered = Some(model.remembered());
            let (layouts, height) = crate::library::column::stored(&support);
            let archive = crate::library::column::rows::Tree::new(crate::library::column::rows::Which::Archive, layouts[1]);
            let (folded, stocks, facts, focus) = (Default::default(), HashMap::new(), HashMap::new(), cx.focus_handle());
            let (room, dividing, ringed, project_keys) = (0.0, None, false, cx.focus_handle());
            let (rows, shown) = (Vec::new(), String::new());
            Nav { model, library, kept, shown, rows, renaming: None, facts, remembered, archive, archive_on: None, folded, stocks, layouts, room, height, dividing, focus, ringed, project_keys }
        });
        let revealed = nav.shown != folder;
        if revealed {
            // Another folder opens with every one of its folders unfolded.
            nav.folded.clear();
            if !away && nav.library.admit(&folder) && nav.kept && let Err(e) = nav.library.save(&support) {
                self.notice.tell(oni_i18n::tr("Something Went Wrong"), oni_i18n::tr!("The library cannot be saved: {error}", error = e));
            }
            nav.model.reveal(&folder, &nav.library.by_name());
            nav.shown = folder;
        }
        nav.rows = nav.model.rows(&nav.library.by_name());
        // The folder asked brought into the list's view.
        if let Some(i) = nav.rows.iter().position(|(p, _)| *p == nav.shown).filter(|_| revealed) {
            crate::ds::scroller::handle(crate::library::column::FOLDERS).scroll_to_item(i);
        }
        // Each row shown is read ahead, so a folder holding none shows no chevron.
        for (path, _) in nav.rows.iter().filter(|(p, _)| !is_heading(p)) {
            nav.model.list(path, false);
        }
        for wanted in nav.model.take_wanted() {
            let (tx, rx) = futures::channel::oneshot::channel();
            // One thread a folder: a disk asleep holds its own listing, never another's.
            let reading = wanted.clone();
            let _ = std::thread::Builder::new().name("listing".into()).spawn(move || drop(tx.send(crate::library::tree::listed(&reading))));
            cx.spawn(async move |this, cx| {
                let Ok((listed, facts)) = rx.await else { return };
                let _ = this.update(cx, |this, cx| {
                    if let Some(nav) = this.gallery.sides.nav.as_mut() {
                        nav.facts.insert(wanted.clone(), facts);
                        let _ = match listed {
                            Some(found) => nav.model.listed(&wanted, found),
                            None => nav.model.refused(&wanted),
                        };
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        if let Some(favourites) = making {
            self.make_library(favourites, cx);
        }
    }

    /// A row pressed: the heading folds the library, a folder opens in the gallery.
    pub(crate) fn nav_clicked(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        nav.ringed = false;
        if is_heading(row) {
            nav.model.toggle_section(row);
            self.remember_folds();
            return cx.notify();
        }
        if let Some(folder) = nav.model.click(row, 1) {
            self.open_folder(Path::new(&folder), cx);
        }
        cx.notify();
    }

    /// A row's chevron: its folders shown under it, or folded away.
    pub(crate) fn nav_folded(&mut self, row: &str, cx: &mut Context<Self>) {
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            nav.model.toggle(row);
        }
        self.remember_folds();
        cx.notify();
    }

    /// A row pressed or folded by its folder's name, for a scripted step.
    pub fn nav_step(&mut self, name: &str, fold: bool, cx: &mut Context<Self>) {
        let rows = self.gallery.sides.nav.as_ref().map(|n| n.rows.clone()).unwrap_or_default();
        let named = |p: &String| if is_heading(p) { name == "library" } else { paths::name(p) == name };
        if let Some((row, _)) = rows.iter().find(|(p, _)| named(p)) {
            if fold { self.nav_folded(row, cx) } else { self.nav_clicked(row, cx) }
        }
    }

    /// A folder made inside another: its parent unfolds and lists it again, the new row picked.
    pub fn nav_made(&mut self, folder: &str) {
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            nav.model.made(folder);
            nav.model.renaming = None;
        }
    }

    /// The column's folders by name, as a check reads them.
    pub fn library_rows(&self) -> Vec<String> {
        let rows = self.gallery.sides.nav.as_ref().map(|n| n.rows.clone()).unwrap_or_default();
        rows.into_iter().filter(|(p, _)| !is_heading(p)).map(|(p, _)| paths::name(&p)).collect()
    }

    /// Whether the library lists `path` itself, which Remove from Library takes off it.
    pub fn listed(&self, path: &str) -> bool {
        self.gallery.sides.nav.as_ref().is_some_and(|n| n.library.contains(path))
    }

    /// The row's folder the column names `name`, for a scripted step.
    pub fn folder_named(&self, name: &str) -> Option<String> {
        let rows = &self.gallery.sides.nav.as_ref()?.rows;
        rows.iter().map(|(p, _)| p).find(|p| !is_heading(p) && paths::name(p) == name).cloned()
    }

    /// A library's own folder taken off it, its files left as they are, said with the Undo that puts it back as it was.
    pub fn unlist(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(place) = self.gallery.sides.nav.as_mut().and_then(|nav| nav.library.remove(path)) else { return };
        if !self.library_saved() {
            return cx.notify();
        }
        let said = oni_i18n::tr!("“{name}” is no longer in the library. No file was touched.", name = oni_i18n::named(&paths::name(path)));
        self.notice.tell(oni_i18n::tr("Removed from the Library"), said);
        self.notice.act(oni_i18n::tr("Undo"), move |this, _w, cx| {
            let back = this.gallery.sides.nav.as_mut().is_some_and(|nav| nav.library.put_back(place.clone()));
            if back {
                this.library_saved();
            }
            cx.notify();
        });
        cx.notify();
    }

    /// The library written where this run keeps it, a refusal told; whether nothing was refused.
    pub(crate) fn library_saved(&mut self) -> bool {
        let support = self.support.clone();
        let Some(nav) = self.gallery.sides.nav.as_ref().filter(|nav| nav.kept) else { return true };
        let Err(e) = nav.library.save(&support) else { return true };
        self.notice.tell(oni_i18n::tr("Something Went Wrong"), oni_i18n::tr!("The library cannot be saved: {error}", error = e));
        false
    }

    /// A folder renamed on the disk: the library, its rows and the folder shown follow it; the library written where it
    /// was read from a file.
    pub fn nav_followed(&mut self, old: &str, new: &str) -> Option<String> {
        let support = self.support.clone();
        let nav = self.gallery.sides.nav.as_mut()?;
        nav.model.follow(old, new);
        nav.library.follow(old, new);
        if paths::holds(old, &nav.shown) {
            nav.shown = paths::moved(&nav.shown, old, new);
        }
        let failed = nav.kept.then(|| nav.library.save(&support).err()).flatten();
        failed.map(|e| oni_i18n::tr!("The library cannot be saved: {error}", error = e))
    }
}
