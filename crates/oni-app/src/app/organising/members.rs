//! What a project reaches: the opened folder's rows and every member the index holds beyond them,
//! so the Projects tab and every project gesture read the whole library, whatever folder is open.

use super::*;
use oni_library::index::LibraryIndex;
use oni_library::project_standing::{Standing, learn, standing};
use std::borrow::Cow;

impl State {
    /// The rows projects resolve against: the opened folder's first, then the members beyond it.
    pub(in crate::app) fn reach(&self) -> Cow<'_, [Entry]> {
        if self.org.standing.is_empty() {
            return Cow::Borrowed(self.rows());
        }
        Cow::Owned(self.rows().iter().chain(&self.org.standing).cloned().collect())
    }

    /// Every project with the rows its members stand for this read, newest first.
    pub(in crate::app) fn project_groups(&self) -> Vec<project::ProjectGroup> {
        let rows = self.reach();
        project::grouped(&self.org.projects, &project::Reach::new(&rows, &self.org.found))
    }

    /// Whether `sources` dropped beside the grid's cell `cell`, past it or before, change its project:
    /// the line shows only where the drop acts.
    pub(in crate::app) fn reorders(&self, sources: &HashSet<String>, cell: usize, past: bool) -> bool {
        let Some(target) = self.order.get(cell) else { return false };
        let rows = self.reach();
        project::reorder_drop(&mut self.org.projects.clone(), &project::Reach::new(&rows, &self.org.found), sources, target, past)
    }

    /// Every roll marker known, by folder: the opened folder's survey, then those read for the
    /// projects' members beyond it.
    pub(in crate::app) fn roll_markers(&self) -> HashMap<String, Film> {
        let beyond = self.org.member_rolls.iter().filter_map(|(folder, film)| Some((folder.clone(), film.clone()?)));
        beyond.chain(self.survey().rolls.iter().map(|(folder, film)| (folder.clone(), film.clone()))).collect()
    }
}

/// Whether the shown folder's survey covers `folder`, which reads its marker afresh.
fn surveyed(opened: Option<&str>, folder: &str) -> bool {
    opened.is_some_and(|opened| oni_library::paths::holds(opened, folder))
}

impl Ctl {
    /// `checkProjectPhotos`: the members beyond the opened folder read again off the index, off this thread, where one is
    /// found this read's; a print a member learns off its file is kept once it lands, for later launches.
    pub(in crate::app) fn read_standing(&self) {
        self.read_index_library(false);
    }

    /// The ONI Trash, when `trash`, and the projects' members, read through the index's keeper; the grid laid again
    /// once they land, where they moved.
    fn read_index_library(&self, trash: bool) {
        let (projects, held, found) = {
            let s = self.state.borrow();
            // The opened folder's rows stand for themselves, so its members read no row of the index.
            let held = if s.org.projects.is_empty() { Vec::new() } else { s.rows().to_vec() };
            (s.org.projects.clone(), held, s.org.found.clone())
        };
        let read = move |index: &LibraryIndex| {
            let trashed = trash.then(|| index.trashed_frames());
            if projects.is_empty() {
                return (trashed, Standing::default(), None);
            }
            let (mut learned, stood) = (projects.clone(), standing(&projects, &held, index, &found));
            if !learn(&mut learned, &held, index, &stood) {
                return (trashed, stood, None);
            }
            // A member that learned its print is found by it: the read looks again.
            (trashed, standing(&learned, &held, index, &found), Some((projects, learned)))
        };
        self.ask_index(read, |c, (trashed, stood, learned)| c.library_read(trashed, stood, learned));
    }

    /// The library's read landed: the projects take the prints learned unless a hand changed them meanwhile, whose own
    /// read follows; the grid is laid again where the ONI Trash or the members moved.
    fn library_read(self: &Rc<Self>, trashed: Option<Vec<Entry>>, stood: Standing, learned: Option<(Vec<Project>, Vec<Project>)>) {
        let (moved, learned) = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            let learned = learned.filter(|(asked, _)| *asked == s.org.projects).map(|(_, learned)| s.org.projects = learned).is_some();
            let mut moved = learned;
            if let Some(trashed) = trashed.filter(|t| *t != s.org.trashed) {
                (s.org.trashed, moved) = (trashed, true);
            }
            if stood.rows != s.org.standing || stood.found != s.org.found {
                (s.org.standing, s.org.found, moved) = (stood.rows, stood.found, true);
            }
            (moved, learned)
        };
        if learned {
            self.save_projects();
        }
        self.read_member_rolls();
        // The grid keeps the picks it still shows, and the bar and the menus act on what it keeps.
        if moved {
            self.lay_grid();
            self.publish_bar();
        }
    }

    /// The roll markers of the members' folders beyond the opened one, read once each off this
    /// thread; one the survey covers is read again once left, its marker perhaps changed meanwhile.
    fn read_member_rolls(&self) {
        let unread: Vec<String> = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            let opened = s.folder.as_ref().map(|f| f.path.as_str());
            s.org.member_rolls.retain(|folder, _| !surveyed(opened, folder));
            let members = s.org.projects.iter().flat_map(|p| &p.members);
            let standing = members.filter_map(|m| s.org.found.get(m).or(m.path.as_ref()));
            let folders: HashSet<String> = standing.map(|path| oni_library::paths::parent(path)).collect();
            folders.into_iter().filter(|f| !surveyed(opened, f) && !s.org.member_rolls.contains_key(f)).collect()
        };
        if unread.is_empty() {
            return;
        }
        let _ = std::thread::Builder::new().name("member rolls".into()).spawn(move || {
            let read = unread.into_iter().map(|folder| {
                let film = oni_library::folders::roll(&folder);
                (folder, film)
            });
            let read: Vec<(String, Option<Film>)> = read.collect();
            crate::app::with_shell(move |c| {
                c.state.borrow_mut().org.member_rolls.extend(read);
                c.publish_info();
            });
        });
    }

    /// The ONI Trash and the projects' members, read for the whole library: a launch with no
    /// folder open lists them as one that opens a folder does.
    pub(in crate::app) fn read_library(&self) {
        self.read_index_library(true);
    }
}
