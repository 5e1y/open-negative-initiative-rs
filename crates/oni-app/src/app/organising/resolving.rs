//! What the info sidebar and the roll gestures stand on: the roll the gallery shows, by folder marker
//! or sidecar film, and the ringed project.

use super::*;
use oni_settings::film::FilmStockKind;

impl Roll {
    /// The roll as the sidebar keys its fields: its folder, else its film, as a folder's film is
    /// only made by the first field written.
    pub(super) fn key(&self) -> String {
        match &self.marker {
            Some(folder) => format!("folder {folder}"),
            None => format!("film {}", self.film.id),
        }
    }
}

impl State {
    /// The stock the info sidebar's roll carries, picked by a hand or none.
    pub(in crate::app) fn roll_stock(&self) -> Option<String> {
        self.roll().and_then(|r| r.film.stock)
    }

    /// The stock of the open photo's roll: a digital photo's film, else its folder's marker, else the roll
    /// its sidecar names.
    pub(in crate::app) fn open_stock(&self) -> Option<FilmStockKind> {
        if let Some(film) = self.store.settings().film() {
            return film_stock(Some(film.stock.catalogue_id())).filter(|_| film.stock.is_known());
        }
        let folder = oni_library::paths::parent(self.open_path()?);
        let rolls = &self.survey().rolls;
        let marker = rolls.get(&folder).or_else(|| rolls.iter().find(|(f, _)| oni_library::paths::same(f, &folder)).map(|(_, film)| film));
        film_stock(marker.or(self.store.settings().film.as_ref())?.stock.as_deref())
    }

    /// The archive's band the gallery stands on: the folder of the anchor shown, else the opened
    /// folder; the whole roll, as the medal filter keeps the gallery and never the roll.
    fn shown_band(&self) -> Option<library::Group> {
        if self.org.projects_surface || self.trash_shown() {
            return None;
        }
        let archive = self.archive.as_ref()?;
        let anchored = self.picks.anchor.as_deref().filter(|a| self.order.iter().any(|p| p == a));
        anchored.and_then(|a| archive.band(&oni_library::paths::parent(a))).or_else(|| archive.band(self.shown()?))
    }

    /// The roll the gallery stands on. A folder is one: its marker, else the roll every member's
    /// sidecar names, else a roll its first field written makes, named after the folder.
    pub(super) fn roll(&self) -> Option<Roll> {
        Self::roll_of(self.shown_band()?)
    }

    /// The roll of `path`'s folder in the archive, as `roll` reads the gallery's.
    /// The stock of the roll `path` lies in.
    pub(in crate::app) fn roll_stock_at(&self, path: &str) -> Option<String> {
        self.roll_at(path).and_then(|r| r.film.stock)
    }

    pub(super) fn roll_at(&self, path: &str) -> Option<Roll> {
        Self::roll_of(self.archive.as_ref()?.band(&oni_library::paths::parent(path))?)
    }

    /// The marker that makes the folder holding `path` a roll on `stock`, the one it has if none; none for a roll its
    /// frames alone name.
    pub(in crate::app) fn roll_marker_at(&self, path: &str, stock: Option<&str>) -> Option<oni_library::history::Marker> {
        let roll = self.roll_at(path)?;
        let folder = roll.marker?;
        let before = oni_library::folders::roll(&folder);
        let mut film = before.clone().unwrap_or(roll.film);
        film.stock = stock.map(str::to_string).or(film.stock);
        Some(oni_library::history::Marker { folder, before, after: Some(film) })
    }

    /// A roll its frames alone name, `stock` picked on it: its film with the stock, its frames, and the stock whose dyes
    /// they take where it names another; `None` for a roll its folder marks.
    pub(in crate::app) fn roll_named_stock(&self, path: &str, stock: &str) -> Option<(Film, Vec<String>, Option<String>)> {
        let roll = self.roll_at(path).filter(|r| r.marker.is_none())?;
        let changed = roll.film.stock.as_deref() != Some(stock);
        let mut film = roll.film;
        film.stock = Some(stock.to_string());
        let named = Some(stock.to_string()).filter(|k| changed && oni_settings::dyes::dye_set(k).is_some());
        Some((film, roll.paths, named))
    }

    fn roll_of(group: library::Group) -> Option<Roll> {
        let paths: Vec<String> = group.entries.iter().map(|e| e.path.clone()).collect();
        let first = group.entries.first().cloned();
        let folder = group.folder.clone();
        if let Some(film) = group.film {
            return Some(Roll { film, marker: folder, paths, first });
        }
        let named = group.entries.first().and_then(|e| e.film.clone()).filter(|film| group.entries.iter().all(|e| e.film.as_ref().is_some_and(|f| f.id == film.id)));
        if let Some(film) = named {
            return Some(Roll { film, marker: None, paths, first });
        }
        let folder = folder?;
        Some(Roll { film: Film::new(&oni_library::paths::name(&folder)), marker: Some(folder), paths, first })
    }

    /// The photos a roll gesture acts on: the targets, else in the gallery the roll it stands on.
    pub(in crate::app) fn roll_targets(&self, gallery: bool) -> Vec<String> {
        let targets = self.targets_in(gallery);
        if !targets.is_empty() || !gallery {
            return targets;
        }
        self.shown_band().map(|g| g.entries.iter().map(|e| e.path.clone()).collect()).unwrap_or_default()
    }

    /// The photo the editor opens from the gallery: the anchor while shown, else the first photo
    /// shown, else the one open; never a photo of the ONI Trash.
    pub(in crate::app) fn editor_subject(&self) -> Option<String> {
        let shown = |p: &String| self.order.contains(p);
        let gallery = (!self.trash_shown()).then(|| self.picks.anchor.clone().filter(shown).or_else(|| self.order.first().cloned()));
        gallery.flatten().or_else(|| self.open_path().map(str::to_string))
    }

    pub(super) fn project_group(&self) -> Option<project::ProjectGroup> {
        let ring = match &self.org.project_ring {
            Some(NodeId::Project(id)) => Some(*id),
            Some(NodeId::Photo { project, .. }) => Some(*project),
            None => None,
        };
        let rows = self.reach();
        oni_library::info::resolved_project(&self.org.projects, &project::Reach::new(&rows, &self.org.found), ring, self.picks.anchor.as_deref())
    }
}
