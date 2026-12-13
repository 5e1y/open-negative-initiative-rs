//! The Projects tab's gallery: every project holding a photo, one band each under its name, newest first, the rating
//! filter kept; the archive it stands over laid back as it was once the tab goes back to the Archive.

use crate::gallery::Moves;
use crate::gallery::bands::Bands;
use crate::studio::Studio;
use gpui::Context;
use oni_library::{paths, project};
use oni_settings::Id;
use std::collections::{BTreeSet, HashMap, HashSet};

/// The archive as the Projects tab found it: its photos, rolls, view and gear filter, and its marks, shown at once on
/// the way back while they are read again; the folder whose read the tab cut short, read again on the way back.
pub struct Left {
    paths: Vec<String>,
    bands: Option<Bands>,
    index: usize,
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    scroll: f32,
    gear: (Option<String>, Option<String>),
    seals: HashMap<String, crate::gallery::reading::Seal>,
    away: HashMap<String, oni_library::presence::Presence>,
    cloud: BTreeSet<String>,
    companions: HashMap<String, String>,
    medals: HashMap<String, oni_settings::Medal>,
    trashed: BTreeSet<String>,
    marked_gear: HashMap<String, oni_library::Entry>,
    waiting: BTreeSet<String>,
    reading: Option<String>,
}

/// What `projects.showing` holds while the gallery lays every project: an identity no project bears.
pub fn every_project() -> Id {
    Id::of_bytes(b"oni-projects-surface")
}

impl Studio {
    /// The library column's Archive or Projects tab: the gallery laid on every project, or back on the archive.
    pub fn show_projects(&mut self, on: bool, cx: &mut Context<Self>) {
        (self.projects.tab, self.projects.pick) = (on, Default::default());
        if on && self.projects.showing.is_none() {
            self.lay_surface(cx);
        } else if !on {
            self.leave_surface(cx);
        }
        cx.notify();
    }

    /// Every project's photos the gallery lists, newest project first, each photo once and none in the ONI Trash.
    fn surface_listing(&self) -> Vec<(Id, Vec<String>)> {
        let mut seen = HashSet::new();
        let groups = project::grouped(&self.projects.file.projects, &oni_library::project::Reach::rows(&self.projects.rows));
        let listed = groups.into_iter().map(|g| {
            let photos = g.entries.into_iter().filter(|e| e.trashed_at.is_none()).map(|e| e.path);
            (g.id, photos.filter(|p| seen.insert(p.clone())).collect::<Vec<_>>())
        });
        listed.filter(|(_, photos)| !photos.is_empty()).collect()
    }

    /// The projects listed again for the gallery as they stand, each band's photos kept for its heading.
    pub fn projects_listed(&mut self) -> Vec<String> {
        self.projects.surface = self.surface_listing();
        self.projects.surface.iter().flat_map(|(_, photos)| photos.iter().cloned()).collect()
    }

    /// The photo the editor shows; none in the gallery.
    pub(crate) fn open_photo(&self) -> Option<String> {
        self.editing.then(|| self.path().to_string()).filter(|p| !p.is_empty())
    }

    /// `listed` as the gallery lays it while the editor shows `open`: a photo it leaves out kept last, so no listing
    /// changes the photo under the editor, until the gallery comes back (`let_go_kept`).
    pub(crate) fn keeping(&mut self, mut listed: Vec<String>, open: Option<String>) -> Vec<String> {
        let kept = open.filter(|p| !listed.contains(p));
        listed.extend(kept.clone());
        self.projects.kept = kept;
        listed
    }

    /// The gallery's own listing, the photo kept for the editor left out.
    fn listing_alone(&self) -> Vec<String> {
        self.paths.iter().filter(|p| self.projects.kept.as_ref() != Some(*p)).cloned().collect()
    }

    /// The photo kept for the editor let go as the gallery comes back, which lays its listing alone, none picked.
    pub fn let_go_kept(&mut self) {
        let Some(kept) = self.projects.kept.take() else { return };
        let Some(i) = self.paths.iter().position(|p| *p == kept) else { return };
        let waiting = self.named(&self.prepare.unprepared);
        self.paths.remove(i);
        self.store.set_archive_paths(self.paths.clone());
        self.index = self.index.min(self.paths.len().saturating_sub(1));
        self.select(BTreeSet::new(), None, self.index, Moves::NONE);
        (self.gallery.aim, self.gallery.homing) = (None, None);
        self.unprepared_laid(self.named_at(&waiting));
    }

    /// The Roll tab's scope read on the listing laid, the photo open keeping its roll; none in the gallery.
    fn scope_laid(&mut self) {
        if self.editing { self.read_scope() } else { self.roll = None }
    }

    /// The gallery on every project: the archive kept aside, the gear filter with it, the medal kept; the photo open
    /// stays open, kept apart where no project holds it.
    fn lay_surface(&mut self, cx: &mut Context<Self>) {
        let listed = self.surface_listing();
        self.flush(cx);
        // A read under way would lay its folder over the projects: it is left, and made again on the way back.
        let reading = self.loading.reading.take().filter(|r| r.generation == self.gallery.reading).map(|_| self.shown_folder());
        self.leave_read();
        let (open, left) = (self.open_photo(), self.listing_alone());
        let paths = self.keeping(listed.iter().flat_map(|(_, photos)| photos.iter().cloned()).collect(), open.clone());
        let waiting = self.named(&self.prepare.unprepared);
        let g = &mut self.gallery;
        let gear = (g.filter.body.take(), g.filter.lens.take());
        // The archive's marks stand for the photos the projects share with it until their own are read.
        let (seals, away, cloud, companions) = (g.seals.clone(), g.away.clone(), g.cloud.clone(), g.companions.clone());
        let (medals, trashed, marked_gear) = (g.medals.clone(), g.trashed.clone(), g.gear.clone());
        let (bands, scroll) = (g.sides.bands.take(), std::mem::replace(&mut g.scroll, 0.0));
        let (index, selected, anchor) = (self.index, std::mem::take(&mut self.selected), self.anchor());
        self.paths = paths;
        let held = Left { paths: left, bands, index, selected, anchor, scroll, gear, seals, away, cloud, companions, medals, trashed, marked_gear, waiting, reading };
        self.projects.left = Some(held);
        (self.projects.surface, self.projects.showing) = (listed, Some(every_project()));
        self.index = open.and_then(|p| self.paths.iter().position(|q| *q == p)).unwrap_or(0);
        match self.editing {
            true => self.select_alone(self.index, Moves::NONE),
            false => self.select(BTreeSet::new(), None, self.index, Moves::NONE),
        }
        (self.gallery.trash_open, self.gallery.trash_picked) = (false, None);
        self.prepare.clear();
        self.prepare.unprepared = self.named_at(&self.projects.left.as_ref().map(|l| l.waiting.clone()).unwrap_or_default());
        self.store.set_archive_paths(self.paths.clone());
        self.info_stale();
        self.scope_laid();
        self.ask_undrawn();
        self.ask_tree_tiles();
        self.read_marks(cx);
    }

    /// The photos shown at `at`, by path.
    pub(crate) fn named(&self, at: &BTreeSet<usize>) -> BTreeSet<String> {
        at.iter().filter_map(|&i| self.paths.get(i).cloned()).collect()
    }

    /// Where the photos `named` stand among those shown.
    pub(crate) fn named_at(&self, named: &BTreeSet<String>) -> BTreeSet<usize> {
        self.paths.iter().enumerate().filter(|(_, p)| named.contains(*p)).map(|(i, _)| i).collect()
    }

    /// The archive laid back as the Projects tab found it, its medals and the ONI Trash's marks read again as a gesture
    /// on the projects may have moved them; the photo open stays open, kept apart where the archive leaves it out.
    fn leave_surface(&mut self, cx: &mut Context<Self>) {
        let Some(left) = self.projects.left.take() else { return };
        if self.projects.showing.take().is_none() {
            return;
        }
        self.projects.surface = Vec::new();
        self.flush(cx);
        let open = self.open_photo();
        let g = &mut self.gallery;
        (g.filter.body, g.filter.lens) = left.gear;
        (g.seals, g.away, g.cloud, g.companions) = (left.seals, left.away, left.cloud, left.companions);
        (g.medals, g.trashed, g.gear) = (left.medals, left.trashed, left.marked_gear);
        (g.sides.bands, g.scroll) = (left.bands, left.scroll);
        self.paths = self.keeping(left.paths, open.clone());
        self.index = open.and_then(|p| self.paths.iter().position(|q| *q == p)).unwrap_or(left.index.min(self.paths.len().saturating_sub(1)));
        let mut picked = if self.editing { BTreeSet::from([self.index]) } else { left.selected };
        picked.retain(|&i| i < self.paths.len());
        self.store.set_archive_paths(self.paths.clone());
        self.select(picked, left.anchor.filter(|&a| a < self.paths.len()), self.index, Moves::REVEAL);
        // Shown at once as the tab found them; a gesture on the projects may have moved them, so they are read again.
        (self.prepare.unprepared, self.prepare.marks_read) = (self.named_at(&left.waiting), false);
        self.info_stale();
        self.keep_on_shown(Moves::NONE);
        self.scope_laid();
        self.ask_undrawn();
        match left.reading {
            Some(folder) => self.read_folder(std::path::Path::new(&folder), false, cx),
            None => self.read_marks(cx),
        }
    }

    /// The projects' bands, the photo kept for the editor and the archive the tab stands over carried where the disk
    /// moved their photos, so a band keeps its photo and the archive comes back on the files as they lie.
    pub(super) fn surface_follow(&mut self, moves: &[(String, String)]) {
        let moved = |p: &str| moves.iter().find(|(from, _)| paths::holds(from, p)).map(|(from, to)| paths::moved(p, from, to));
        let carry = |p: &mut String| {
            if let Some(to) = moved(p) {
                *p = to;
            }
        };
        self.projects.surface.iter_mut().flat_map(|(_, photos)| photos.iter_mut()).for_each(carry);
        self.projects.kept.iter_mut().for_each(carry);
        let Some(left) = self.projects.left.as_mut() else { return };
        left.paths.iter_mut().chain(left.reading.iter_mut()).chain(left.companions.values_mut()).for_each(carry);
        let keyed = |p: String| moved(&p).unwrap_or(p);
        left.seals = std::mem::take(&mut left.seals).into_iter().map(|(p, s)| (keyed(p), s)).collect();
        left.away = std::mem::take(&mut left.away).into_iter().map(|(p, a)| (keyed(p), a)).collect();
        left.companions = std::mem::take(&mut left.companions).into_iter().map(|(p, c)| (keyed(p), c)).collect();
        left.cloud = std::mem::take(&mut left.cloud).into_iter().map(keyed).collect();
        left.medals = std::mem::take(&mut left.medals).into_iter().map(|(p, m)| (keyed(p), m)).collect();
        left.marked_gear = std::mem::take(&mut left.marked_gear).into_iter().map(|(p, e)| (keyed(p), e)).collect();
        left.trashed = std::mem::take(&mut left.trashed).into_iter().map(keyed).collect();
        left.waiting = std::mem::take(&mut left.waiting).into_iter().map(keyed).collect();
        if let Some(bands) = left.bands.as_mut() {
            carry(&mut bands.folder);
            for r in &mut bands.rolls {
                if let Some(to) = moved(&r.folder) {
                    (r.title, r.folder) = (paths::name(&to), to);
                }
            }
        }
    }

    /// A press in the gallery, on a tile or its ground: the project ringed and the tree's rows gathered let go, so the
    /// column follows the photos the gallery picks.
    pub fn chosen_in_gallery(&mut self) {
        self.projects.open = None;
        self.projects.pick.clear();
    }

    /// The project the column describes: the one ringed, else the one holding the photo last pressed among those
    /// picked; none while neither stands.
    pub fn described_project(&self) -> Option<Id> {
        let stands = |id: &Id| self.projects.file.projects.iter().any(|p| p.id == *id);
        if let Some(id) = self.projects.open.filter(stands) {
            return Some(id);
        }
        let anchor = self.paths.get(self.index).filter(|_| self.editing || self.selected.contains(&self.index))?;
        self.projects.surface.iter().find(|(_, photos)| photos.contains(anchor)).map(|(id, _)| *id)
    }

    /// A project's row pressed: the project ringed, the photos picked let go, the gallery on every project as it lies;
    /// beside a photo, the project's first photo opened, its row shown under the project.
    pub fn open_project(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.projects.showing.is_none() {
            self.show_projects(true, cx);
        }
        self.projects.open = Some(id);
        let first = self.projects.surface.iter().find(|(p, _)| *p == id).and_then(|(_, photos)| photos.first().cloned());
        match first.and_then(|p| self.paths.iter().position(|q| *q == p)).filter(|_| self.editing) {
            Some(i) => {
                self.projects.expanded.insert(id);
                self.walk_to(i, cx);
            }
            None if !self.editing => self.select(BTreeSet::new(), None, self.index, Moves::NONE),
            None => {}
        }
        cx.notify();
    }
}
