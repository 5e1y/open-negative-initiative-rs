//! Every project's photos resolved against the library index's rows once, all projects together as a photo stands for
//! one member at a time, and kept until the projects or the rows change: the tree lays them each frame its tab shows.

use crate::studio::Studio;
use oni_library::index::Entry;
use oni_library::project::{self, Project, Reach};
use oni_settings::{Id, Medal};
use std::collections::HashMap;

/// Each project's photos in its order, those in the trash left out, and the projects and the rows' read they stand on.
#[derive(Default)]
pub struct Resolved {
    on: Option<(Vec<Project>, u64)>,
    entries: HashMap<Id, Vec<Entry>>,
}

impl Resolved {
    /// Each of `projects`' photos as `rows`, read `read`, hold them, resolved again only once either changed.
    fn on(&mut self, projects: &[Project], rows: &[Entry], read: u64) -> &HashMap<Id, Vec<Entry>> {
        if self.on.as_ref().is_none_or(|(held, at)| *at != read || held.as_slice() != projects) {
            let kept = |rows: Vec<Option<&Entry>>| rows.into_iter().flatten().filter(|e| e.trashed_at.is_none()).cloned().collect();
            let resolved = project::resolve(projects, &Reach::rows(rows)).into_iter().map(kept);
            self.entries = projects.iter().map(|p| p.id).zip(resolved).collect();
            self.on = Some((projects.to_vec(), read));
        }
        &self.entries
    }
}

impl Studio {
    /// Every project's photos, by its identity, handed to `read`.
    pub(crate) fn with_resolved<T>(&self, read: impl FnOnce(&HashMap<Id, Vec<Entry>>) -> T) -> T {
        let mut resolved = self.projects.resolved.borrow_mut();
        read(resolved.on(&self.projects.file.projects, &self.projects.rows, self.projects.rows_read))
    }

    /// A project's photos in its order, those in the trash left out.
    pub fn project_entries(&self, id: Id) -> Vec<Entry> {
        self.with_resolved(|all| all.get(&id).cloned().unwrap_or_default())
    }

    /// A project's photos the gallery can show, in its order.
    pub fn project_paths(&self, id: Id) -> Vec<String> {
        self.with_resolved(|all| all.get(&id).into_iter().flatten().map(|e| e.path.clone()).collect())
    }

    /// A project's photos as the tree lays them, each with the medal its tile wears, else the one the index read; the
    /// list's filter kept, as the gallery's.
    pub fn tree_photos(&self, id: Id) -> Vec<(String, Medal)> {
        self.with_resolved(|all| self.tree_kept(all.get(&id).map_or(&[], Vec::as_slice)))
    }

    /// `entries` the list's filter keeps, each with its medal: the gallery's, which a hand moves, before the index's.
    pub(crate) fn tree_kept(&self, entries: &[Entry]) -> Vec<(String, Medal)> {
        let filter = &self.gallery.filter;
        let gear = oni_engine::library::Filter { medal: None, ..filter.clone() };
        let medal = |e: &Entry| self.gallery.medals.get(&e.path).copied().unwrap_or(e.label);
        let kept = entries.iter().map(|e| (e, medal(e))).filter(|(e, m)| filter.medal.is_none_or(|f| f == *m) && gear.admits(e));
        kept.map(|(e, m)| (e.path.clone(), m)).collect()
    }
}
