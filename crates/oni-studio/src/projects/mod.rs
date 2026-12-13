//! Projects: a curated selection across rolls kept in `State/projects.json` (`oni_library::project`), each
//! member by its path and its print, resolved against the library index this studio keeps for the folders it reads.

pub mod drops;
pub mod pick;
pub mod surface;
mod tree;
pub mod view;

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::ds::text_field::{Committed, Field, Reverted};
use crate::studio::Studio;
use gpui::{AppContext, Context, Entity, SharedString, Window};
use oni_i18n::{tr, trn};
use oni_library::index::{Entry, LibraryIndex};
use oni_library::project::{self, Joined, Project, ProjectsFile, Reach};
use oni_core::store::Members;
use oni_settings::{Date, Id};
use std::collections::HashSet;

/// The tidy runs once a launch, on the first rows the gallery laid.
static TIDIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The index's dead rows pruned and the thumbnails no row claims swept (`oni_engine::library::tidy`); the folder shown
/// and the library's places keep their rows for Locate and Forget.
fn tidied(index: &LibraryIndex, at: &std::path::Path, support: &std::path::Path, shown: String) {
    use oni_engine::library::tidy;
    let places = oni_library::places::Places::load(support).map(|p| p.paths()).unwrap_or_default();
    let kept: Vec<String> = std::iter::once(shown).chain(places).filter(|p| !p.is_empty()).collect();
    let computer = oni_library::navigator::Computer::system();
    let done = tidy::tidy(index, support, &computer, &kept, tidy::settled(index, at));
    oni_engine::timing::line(&format!("tidy: {} rows pruned, {} thumbnails swept", done.pruned, done.swept));
}

#[derive(Default)]
pub struct Projects {
    pub file: ProjectsFile,
    /// The library index's rows the members resolve against, read off this thread.
    pub rows: Vec<Entry>,
    /// Those rows in the ONI Trash, latest deletion first, read as the rows land.
    pub trashed: Vec<Entry>,
    /// The project the column rings, which Rename and Delete Project act on and the info column describes.
    pub open: Option<Id>,
    /// Some while the gallery lays every project (`surface::every_project`), none on the archive.
    pub showing: Option<Id>,
    /// Each project's photos the gallery lists, in its bands' order, and the archive it stands over.
    pub surface: Vec<(Id, Vec<String>)>,
    pub left: Option<surface::Left>,
    /// The photo the editor shows where the gallery's listing leaves it out, kept last in it until the gallery is back.
    pub kept: Option<String>,
    /// The library's column on its Projects tab, and the tree's rows its ⌘ and ⇧ presses gather.
    pub tab: bool,
    pub pick: pick::TreePick<(Id, Option<String>)>,
    pub renaming: Option<(Id, Entity<Field>)>,
    /// The projects the column's tree lays open onto their photos.
    pub expanded: HashSet<Id>,
    /// The tree laid, and each of its rows' project and photo.
    pub tree: crate::library::column::rows::Tree,
    pub nodes: Vec<(Id, Option<String>)>,
    /// The former projects' import the launch could not finish: their file is never written until it is.
    pub due: bool,
}

impl Studio {
    /// What the launch's migration left: a notice to say, and the files it could not bring, never written this run;
    /// then the sweep of sidecars, and the volumes watched so a disk back takes up what it held.
    pub fn brought(&mut self, brought: oni_engine::migration::Brought, cx: &mut Context<Self>) {
        self.projects.due = brought.projects_due;
        self.gallery.sides.places_due = brought.places_due;
        if let Some(notice) = brought.notice {
            self.notice.tell(tr("Favourites and Projects"), tr(notice));
        }
        self.migrate(brought.tell, cx);
        self.watch_volumes(cx);
    }

    /// The projects read, then the shown folder's photos indexed off this thread so members resolve against them.
    pub fn load_projects(&mut self, cx: &mut Context<Self>) {
        self.projects.file = project::load(&self.support);
        self.index_shown(cx);
    }

    /// The gallery's photos read into the library index, then every row read back.
    pub fn index_shown(&mut self, cx: &mut Context<Self>) {
        self.index_shown_after(Vec::new(), cx);
    }

    /// `index_shown`, the index's rows first carried where the disk moved them, `from` to `to`; the first of a launch
    /// tidies the index and the thumbnails after.
    pub fn index_shown_after(&mut self, moves: Vec<(String, String)>, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        let tidy = (!TIDIED.swap(true, std::sync::atomic::Ordering::Relaxed)).then(|| (self.support.clone(), self.shown_folder()));
        let read = cx.background_executor().spawn(async move {
            let at = LibraryIndex::default_path(&oni_engine::system::caches());
            let index = LibraryIndex::open(&at)?;
            if !moves.is_empty() {
                let _ = index.moved(&moves);
            }
            let rows: Vec<Entry> = paths.iter().filter_map(|p| oni_library::library::indexed(p)).collect();
            let _ = index.upsert_all(&rows);
            if let Some((support, shown)) = tidy {
                tidied(&index, &at, &support, shown);
            }
            Some(index.all())
        });
        cx.spawn(async move |this, cx| {
            let rows = read.await;
            let _ = this.update(cx, |this, cx| {
                let Some(rows) = rows else { return this.notice.tell(tr("Something Went Wrong"), tr("The library index cannot be opened")) };
                this.projects.trashed = oni_library::index::trashed(&rows);
                this.projects.rows = rows;
                cx.notify();
            });
        })
        .detach();
    }

    /// The projects' members found at their new paths, their prints kept, and the file written; a file a newer ONI
    /// wrote, or one not brought yet, is left as it is.
    pub fn projects_follow(&mut self, moves: &[(String, String)]) {
        self.surface_follow(moves);
        let carried = project::moved(&self.projects.file.projects, moves);
        if carried == self.projects.file.projects || self.projects.due || self.projects.file.is_newer() {
            return;
        }
        self.projects.file.projects = carried;
        if let Err(e) = project::save(&self.support, &self.projects.file) {
            self.notice.tell(tr("Something Went Wrong"), oni_i18n::tr!("The projects could not be saved: {error}", error = e));
        }
    }

    fn rows_reach(&self) -> Reach<'_> {
        Reach::rows(&self.projects.rows)
    }

    fn project_named(&self, id: Id) -> String {
        self.projects.file.projects.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default()
    }

    /// A project's photos the gallery can show, in its order: each member's row, a trashed one left out.
    pub fn project_paths(&self, id: Id) -> Vec<String> {
        self.project_entries(id).into_iter().map(|e| e.path).collect()
    }

    /// A project's photos in its order, those in the trash left out.
    pub fn project_entries(&self, id: Id) -> Vec<Entry> {
        let Some(p) = self.projects.file.projects.iter().find(|p| p.id == id) else { return Vec::new() };
        let resolved = project::resolve(std::slice::from_ref(p), &self.rows_reach());
        resolved.into_iter().flatten().flatten().filter(|e| e.trashed_at.is_none()).cloned().collect()
    }

    /// Whether the projects' file may not be written, said: its import unfinished, or written by a newer build.
    pub(crate) fn projects_held(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.projects.due && !self.projects.file.is_newer() {
            return false;
        }
        let refused = if self.projects.due { tr(oni_engine::migration::NOT_BROUGHT).to_string() } else { oni_library::state::left_newer().to_string() };
        self.notice.tell(tr("Something Went Wrong"), refused);
        cx.notify();
        true
    }

    /// The projects' file written, a refusal said.
    pub(crate) fn projects_saved(&mut self) {
        if let Err(e) = project::save(&self.support, &self.projects.file) {
            self.notice.tell(tr("Something Went Wrong"), oni_i18n::tr!("The projects could not be saved: {error}", error = e));
        }
    }

    /// A gesture on the projects written at once, one step of the history where it moves members; a file a newer ONI
    /// wrote is shown and never changed.
    fn regroup(&mut self, label: &str, change: impl FnOnce(&mut Vec<Project>, &Reach) -> bool, cx: &mut Context<Self>) -> bool {
        if self.projects_held(cx) {
            return false;
        }
        let (rows, before) = (std::mem::take(&mut self.projects.rows), project::rosters(&self.projects.file.projects));
        let changed = change(&mut self.projects.file.projects, &Reach::rows(&rows));
        self.projects.rows = rows;
        if changed {
            self.store.record_members(Members { before, after: project::rosters(&self.projects.file.projects) }, label);
        }
        if changed {
            self.projects_saved();
        }
        if changed && self.projects.showing.is_some() {
            self.relist();
        }
        cx.notify();
        changed
    }

    /// An undo or a redo of a gesture on the projects: what its step changed laid on the projects as they stand, saved.
    pub fn regrouped_back(&mut self, undone: bool, cx: &mut Context<Self>) {
        let Some((from, to)) = self.store.regrouped.take() else { return };
        let found = self.projects.file.projects.clone();
        project::regroup(&mut self.projects.file.projects, &from, &to);
        self.store.walked(undone, &found, &self.projects.file.projects);
        let projects = &self.projects.file.projects;
        self.projects.open = self.projects.open.filter(|id| projects.iter().any(|p| p.id == *id));
        if let Err(e) = project::save(&self.support, &self.projects.file) {
            self.notice.tell(tr("Something Went Wrong"), oni_i18n::tr!("The projects could not be saved: {error}", error = e));
        }
        // The archive lists its folder whatever the projects hold.
        if self.projects.showing.is_some() {
            self.relist();
        }
        cx.notify();
    }

    /// New Project: the photos picked, each leaving the project it sat in, else an empty one; `empty` makes it empty
    /// whatever is picked, as the Projects column's key does.
    pub fn new_project(&mut self, empty: bool, cx: &mut Context<Self>) -> Option<Id> {
        let picked: HashSet<String> = if empty { HashSet::new() } else { self.reach().into_iter().collect() };
        let mut made = None;
        self.regroup(
            tr("New Project"),
            |projects, reach| {
                made = project::new_from(projects, reach, &picked, Date::now()).or_else(|| Some(project::new_empty(projects, Date::now())));
                true
            },
            cx,
        );
        self.projects.open = made.or(self.projects.open);
        made
    }

    /// Add to Project, asked first when it takes photos from another project, as a photo sits in one.
    pub fn add_to_project(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(id) = self.projects.file.projects.get(at).map(|p| p.id) else { return };
        let picked: HashSet<String> = self.reach().into_iter().collect();
        let target = self.project_named(id);
        let leaving = project::leaving(&self.projects.file.projects, &self.rows_reach(), &picked, id);
        let lines: Vec<String> = leaving
            .iter()
            .map(|(p, n)| trn("One photo leaves “{project}”.", "{n} photos leave “{project}”.", *n as u64).replace("{project}", &p.name))
            .collect();
        if lines.is_empty() {
            return self.join(id, picked, cx);
        }
        let title = oni_i18n::tr!("Move to “{project}”?", project = target);
        let message = oni_i18n::tr!("{lines} A photo sits in one project at a time; a project left empty stays.", lines = lines.join(" "));
        let asked = Ask::confirm(title, message, tr("Move"), Role::Confirm);
        self.ask(asked, move |this, at, cx| if at == Some(0) { this.join(id, picked, cx) }, cx);
    }

    pub fn join(&mut self, id: Id, picked: HashSet<String>, cx: &mut Context<Self>) {
        let mut joined = Joined::default();
        self.regroup(
            tr("Add to Project"),
            |projects, reach| {
                joined = project::add_to(projects, reach, &picked, id);
                joined.added > 0
            },
            cx,
        );
        let project = self.project_named(id);
        let said = match joined {
            Joined { added: 0, already } => trn("The photo is already in “{project}”.", "The {n} photos are already in “{project}”.", already as u64),
            Joined { added, already: 0 } => trn("One photo added to “{project}”.", "{n} photos added to “{project}”.", added as u64),
            Joined { added, already } => format!(
                "{} {}",
                trn("One photo added to “{project}”.", "{n} photos added to “{project}”.", added as u64),
                trn("One was already in it.", "{n} were already in it.", already as u64)
            ),
        };
        let said = said.replace("{project}", &project);
        match joined.added {
            0 => self.notice.tell(tr("Add to Project"), said),
            _ => self.told_step(tr("Add to Project"), said),
        }
    }

    /// The menu bar's Remove from Project: the photos picked leave the project the column describes.
    pub fn remove_from_project(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.described_project() {
            self.remove_from(id, cx);
        }
    }

    /// The photos picked leave project `id`, said with where one still shows; the project left empty stays.
    pub fn remove_from(&mut self, id: Id, cx: &mut Context<Self>) {
        let (picked, name): (HashSet<String>, _) = (self.reach().into_iter().collect(), self.project_named(id));
        let mut said = String::new();
        self.regroup(
            tr("Remove from Project"),
            |projects, reach| {
                let gone = project::remove_from(projects, reach, &picked, id);
                said = project::removed_said(&name, gone.len(), &project::shown_in(projects, reach, &gone.iter().cloned().collect()));
                !gone.is_empty()
            },
            cx,
        );
        if !said.is_empty() {
            self.told_step(tr("Remove from Project"), said);
        }
    }

    /// Delete Project, asked first as real curation work, counting what it shows; the photos stay where they are.
    pub fn ask_delete_project(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.projects.open else { return };
        let shadowed = project::shadowed(&self.projects.file.projects, &self.rows_reach());
        let Some((title, message, key)) = self.projects.file.projects.iter().zip(shadowed).find(|(p, _)| p.id == id).map(|(p, n)| project::delete_prompt(p, n))
        else {
            return;
        };
        self.ask(Ask::confirm(title, message, key, Role::Destructive), move |this, at, cx| if at == Some(0) { this.delete_project(id, cx) }, cx);
    }

    pub fn delete_project(&mut self, id: Id, cx: &mut Context<Self>) {
        self.regroup(
            tr("Delete Project"),
            |projects, _| {
                project::delete(projects, id);
                true
            },
            cx,
        );
        self.projects.open = self.projects.open.filter(|o| *o != id);
    }

    /// The project's name open to type in its row; a commit renames it, an empty one keeps the name it had.
    pub fn rename_project(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.project_named(id);
        let field = cx.new(|cx| Field::new(&name, SharedString::from(tr("Project name")), window, cx));
        cx.subscribe(&field, move |this, _f, Committed(text), cx| this.renamed(id, text.trim().to_string(), cx)).detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| {
            this.projects.renaming = None;
            cx.notify();
        })
        .detach();
        window.focus(&gpui::Focusable::focus_handle(field.read(cx), cx), cx);
        self.projects.renaming = Some((id, field));
        cx.notify();
    }

    pub fn renamed(&mut self, id: Id, name: String, cx: &mut Context<Self>) {
        self.projects.renaming = None;
        if !name.is_empty() {
            self.regroup(tr("Rename"), |projects, _| project::rename(projects, id, &name), cx);
        }
        cx.notify();
    }

    /// Whether the gallery shows a roll: a project mixes rolls, which no roll's gesture (Prepare, Reset, a new roll,
    /// Paste to Roll) may span.
    pub fn on_a_roll(&self) -> bool {
        self.projects.showing.is_none()
    }

    /// The projects' names, the menus' Add to Project lists them.
    pub fn project_names(&self) -> Vec<String> {
        self.projects.file.projects.iter().map(|p| p.name.clone()).collect()
    }
}
