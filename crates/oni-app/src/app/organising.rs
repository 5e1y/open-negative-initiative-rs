//! The gallery's organising in the window (`GalleryEngine`, `CellMenu`, `InfoSidebar`): picks, the
//! cell menu, Archive and Projects, the ONI Trash laid as a grid, the medals and the info sidebar.

use super::{Ctl, Pending, State};
use crate::organise::{self, CellAction, CellFacts, CellLine, GridKey, Outcome, Picks, Shown};
use crate::{App, Confirm, Library, MenuGlyph, MenuLine, StockCount, TrashLine, TreeRow};
use crate::{library, picking, system};
use crate::tree_pick::TreePick;
use oni_library::Entry;
use oni_library::project::{self, Project};
use oni_library::project_tree::{self, Node, NodeId};
use oni_settings::film::{default_stock_id, film_stock};
use oni_settings::{Date, Film, Id, Medal};
use oni_i18n::{tr, trn};
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

mod grid;
mod presence;
pub(in crate::app) mod reach;
mod pointer;
mod grid_keys;
mod cell_menu;
mod projects;
mod oni_trash;
mod members;
mod status_bar;
pub(in crate::app) mod info_sidebar;
mod gear;
mod kit;
pub use kit::vault::{Folder as FolderVault, Vault};
mod resolving;
pub(in crate::app) mod roll_card;
mod band_rename;
mod tree_menu;

/// `DragGesture(minimumDistance: 4)`: a press moved this far is a drag, never a click.
pub const DRAG_DISTANCE: f32 = 4.0;
/// The drop line's thickness, `DS.Stroke.emphasis`.
const DROP_LINE: f32 = 2.0;

/// One band of the grid as shown: its key, its heading and its photos in order.
#[derive(Clone, Debug)]
pub struct Band {
    pub key: String,
    pub title: String,
    pub caption: String,
    pub entries: Vec<Entry>,
    /// The folder renaming the heading renames, `None` where a heading takes no name.
    pub naming: Option<String>,
    /// `explicitName`: the name the field opens on, empty for a folder no roll names.
    pub explicit: String,
}

/// What a line of the open context menu does.
#[derive(Clone, Debug)]
enum Act {
    Cell(CellLine),
    Edit(String),
    RenameProject(Id),
    DeleteProject(Id),
    Restore(Vec<String>),
    Reveal(Vec<String>),
    OpenTrash,
    RestoreAll,
    Folder(super::navigator::FolderAct, String),
}

#[derive(Clone, Debug)]
struct Item {
    line: MenuLine,
    act: Act,
}

/// A reorder under way: the photos it carries, the one under the pointer, the cell it would land
/// beside and whether past it, none where it changes nothing, the ghost's place in document coordinates.
#[derive(Clone, Debug)]
struct Reorder {
    sources: HashSet<String>,
    lead: String,
    size: (f32, f32),
    boundary: Option<(usize, bool)>,
    /// The cell and side last pointed at, which `boundary` was weighed for.
    pointed: Option<(usize, bool)>,
    at: (f32, f32),
}

/// The roll the info sidebar stands on, and where writing it goes: the folder's marker, or every
/// member's sidecar.
#[derive(Clone, Debug, PartialEq)]
struct Roll {
    film: Film,
    marker: Option<String>,
    paths: Vec<String>,
    first: Option<Entry>,
}

/// The lists of the library column a click lands on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Archive,
    Projects,
    Trash,
}

#[derive(Default)]
pub struct Organising {
    pub projects_surface: bool,
    /// The person's bodies and lenses, as the support folder keeps them.
    pub collection: oni_library::collection::Collection,
    /// The Kit on The Lens DB: its copy, the sign-in, the search and the changes waiting for Validate.
    pub kit: kit::KitState,
    /// The collection in the column: a click on the gallery's empty room shows it, until a photo is
    /// picked or a folder opened, whatever drops that pick after.
    pub gear_shown: bool,
    pub trash_open: bool,
    pub trash_unfolded: bool,
    /// The ONI Trash's picked row: `""` the trash itself, else a folder's path.
    pub trash_picked: Option<String>,
    /// Every photo in the ONI Trash, whichever folder holds it.
    pub trashed: Vec<Entry>,
    /// The folder each trash row shows, by row, as last published: a click names the row it landed on.
    pub trash_lines: Vec<String>,
    pub projects: Vec<Project>,
    /// The version the projects' file was read at: a newer build's is shown and never written.
    pub projects_version: i64,
    /// The projects' members the index holds beyond the opened folder's rows.
    pub standing: Vec<Entry>,
    /// Where the last read found each member its own path no longer shows.
    pub found: project::Found,
    /// The roll marker of each member's folder beyond the opened one, `None` for a plain folder.
    pub member_rolls: HashMap<String, Option<Film>>,
    pub project_ring: Option<NodeId>,
    /// `editingProject`: the first project holding the photo opened on the Projects tab, which the
    /// editor's walk follows.
    pub editing_project: Option<Id>,
    pub project_expanded: HashSet<NodeId>,
    pub project_nodes: Vec<NodeId>,
    pub bands: Vec<Band>,
    /// The photos shown whose original is not there, from `presence` alone.
    pub missing: HashSet<String>,
    /// `tile_flags` of the bands and the missing above, cut once each time they are laid.
    pub flags: HashMap<String, (i32, bool, bool)>,
    /// Every thumbnail drawn and landed since launch, a redraw included.
    pub thumbnails_landed: usize,
    /// Each photo's state as the reads and the looks off this thread last published it.
    pub presence: HashMap<String, oni_library::presence::Presence>,
    pub opened_presence: oni_library::presence::Presence,
    pub seen: reach::Seen,
    /// The volumes gone since the last listing, whose paths stay offline whatever lands later.
    pub left: Vec<String>,
    /// The opened folder's reads started, which the checks count.
    pub reads: usize,
    /// The opened folder's reads that landed whole, which the checks count.
    pub reads_whole: usize,
    menu: Vec<Item>,
    sub_menu: Vec<Item>,
    menu_path: Option<String>,
    menu_lists: (Vec<(Id, String)>, Vec<(Id, String)>),
    press: Option<(f32, f32)>,
    reorder: Option<Reorder>,
    /// The library column's last row clicked, its list and when, which tells a double click's second.
    row_click: Option<(Column, usize, Instant)>,
    /// What the sidebar's fields were last loaded from, so a refresh never overwrites typing.
    info_loaded: Option<String>,
    /// The name typed over in the sidebar's title, and the roll or project it was typed for.
    title_draft: Option<(String, String)>,
    /// The surface last laid: 0 the archive, 1 the projects, 2 the ONI Trash.
    laid_surface: Option<u8>,
    /// `renaming` and `draft`: the folder whose heading is typed over, and what its field holds now.
    pub(in crate::app) renaming: Option<(String, String)>,
    /// The heading last clicked and when, which tells a double click's second.
    heading_click: Option<(usize, Instant)>,
    /// `TreeEngine`'s own picks on the archive and on the projects, apart from the ring.
    pub(in crate::app) tree_pick: TreePick<oni_library::archive_tree::NodeId>,
    pub(in crate::app) project_pick: TreePick<NodeId>,
    /// The archive tree's rows as published, which a pick and its menu read.
    pub(in crate::app) tree_ids: Vec<oni_library::archive_tree::NodeId>,
    /// What the row typed over holds now, and the project typed over in the projects' tree.
    pub(in crate::app) tree_draft: Option<String>,
    pub(in crate::app) project_renaming: Option<Id>,
    /// A drag in the projects' tree under way.
    pub(in crate::app) project_drag: Option<super::project_drop::Drag>,
    /// The folder the notice's Show in Finder key reveals.
    pub(in crate::app) told_folder: Option<String>,
    /// The mark of the gallery step the notice's Undo key walks back, while it is the last.
    pub(in crate::app) told_step: Option<u64>,
    /// The notice's Open Roll Settings key, after a stock fell back on its type's generic one.
    pub(in crate::app) told_roll: bool,
    /// The ONI Trash folder whose Restore, once landed, says what came back, with Undo; with its photos.
    pub(in crate::app) restore_told: Option<(String, Vec<String>)>,
    /// The gesture whose writes or moves run off this thread, named; the others wait for it.
    pub(in crate::app) disk_busy: Option<String>,
    /// Its frames done as it runs, and their number, where it counts them.
    pub(in crate::app) disk_progress: Option<(std::sync::Arc<std::sync::atomic::AtomicUsize>, usize)>,
    /// What waits for every disk gesture to land, as it would read or write the frames they write or move.
    pub(in crate::app) after_disk: Vec<(Vec<String>, Box<dyn FnOnce(&std::rc::Rc<crate::app::Ctl>, Vec<String>)>)>,
    /// The roll shown, by key, and the open photo's bearing it was read on, with what its frames
    /// say, `None` while a first read runs; `frames_due` once a write may have changed them.
    pub(in crate::app) frames: Option<((String, String), Option<roll_card::Frames>)>,
    pub(in crate::app) frames_due: bool,
}

impl Organising {
    pub fn new(browse: Box<dyn Fn(&str)>, tldb: super::TldbSite, vault: Option<std::sync::Arc<dyn Vault>>, support: &std::path::Path) -> Organising {
        Organising { kit: kit::KitState::new(browse, tldb, vault, support), ..Organising::default() }
    }
}

/// Seconds on a clock that only goes forward, as `systemUptime` is.
fn uptime() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn menu_line(glyph: MenuGlyph, text: &str, enabled: bool, rule: bool, opens: bool) -> MenuLine {
    MenuLine { glyph, text: text.into(), enabled, rule, opens, ..MenuLine::default() }
}

impl State {
    /// The picks the grid shows: the ONI Trash keeps its own, which no other gesture reaches.
    pub(super) fn shown_picks(&self) -> &Picks {
        if self.trash_shown() { &self.trash_picks } else { &self.picks }
    }

    fn shown_picks_mut(&mut self) -> &mut Picks {
        if self.trash_shown() { &mut self.trash_picks } else { &mut self.picks }
    }

    /// Slint sends a double click as two clicks then `double-clicked`: the second click, on the row
    /// the first hit within the interval, is the double click's own and does nothing by itself.
    pub(super) fn second_click(&mut self, column: Column, row: usize) -> bool {
        let now = Instant::now();
        let second = self.org.row_click.is_some_and(|(c, r, at)| (c, r) == (column, row) && now - at < system::double_click());
        self.org.row_click = if second { None } else { Some((column, row, now)) };
        second
    }

    /// `case .library where trashOpen`: the trash is the archive's, never the projects'.
    pub(super) fn trash_shown(&self) -> bool {
        self.org.trash_open && !self.org.projects_surface
    }

    /// The photos selected, in the order the grid shows them.
    pub(super) fn selected(&self) -> Vec<String> {
        let picks = &self.picks.selection;
        let mut out: Vec<String> = self.order.iter().filter(|p| picks.contains(*p)).cloned().collect();
        let shown: HashSet<&String> = out.iter().collect();
        let mut rest: Vec<String> = picks.iter().filter(|p| !shown.contains(p)).cloned().collect();
        rest.sort();
        out.extend(rest);
        out
    }

    fn band_keys(&self) -> Vec<(String, Vec<String>)> {
        self.org.bands.iter().map(|b| (b.key.clone(), b.entries.iter().map(|e| e.path.clone()).collect())).collect()
    }

    fn entry(&self, path: &str) -> Option<&Entry> {
        self.rows().iter().chain(&self.org.standing).chain(&self.org.trashed).find(|e| e.path == path)
    }

    fn bands(&self) -> Vec<Band> {
        if self.org.projects_surface {
            return self.project_bands();
        }
        if self.org.trash_open {
            return oni_library::trash::groups(&self.org.trashed, &self.nav.computer)
                .into_iter()
                .map(|g| Band {
                    title: g.heading_title(),
                    caption: g.trail().unwrap_or_default(),
                    entries: g.entries,
                    key: g.folder,
                    naming: None,
                    explicit: String::new(),
                })
                .collect();
        }
        self.archive
            .as_ref()
            .map(|a| {
                a.groups
                    .iter()
                    .enumerate()
                    .map(|(i, g)| Band {
                        key: format!("{i}:{}", g.title),
                        title: g.header.clone(),
                        caption: g.caption.clone(),
                        entries: g.entries.clone(),
                        naming: g.folder.clone(),
                        explicit: g.film.as_ref().map(|f| f.name.clone()).unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}


impl Ctl {
    pub(super) fn wire_organising(me: &Rc<Ctl>, window: &crate::MainWindow) {
        me.load_projects();
        Ctl::wire_gear(me);
        Ctl::wire_kit(me, window);
        let lib = window.global::<Library>();
        let index = |i: i32| i.max(0) as usize;
        let p = me.clone();
        lib.on_surface_picked(move |i| p.surface_picked(i));
        let p = me.clone();
        lib.on_gallery_shown(move || {
            p.land_gallery();
            p.wrapped_in_gallery();
        });
        Ctl::wire_band_rename(me, &lib);
        let p = me.clone();
        lib.on_row_double_clicked(move |i| p.row_double_clicked(index(i)));
        let p = me.clone();
        lib.on_row_folded(move |i| p.row_folded(index(i)));
        let p = me.clone();
        lib.on_project_row_folded(move |i| p.project_row_folded(index(i)));
        let p = me.clone();
        lib.on_project_row_clicked(move |i, command, shift| {
            let (command, shift) = crate::system::held(command, shift);
            p.project_row_clicked(index(i), command, shift);
        });
        let p = me.clone();
        lib.on_row_menu(move |i| p.row_menu(index(i)));
        let p = me.clone();
        lib.on_tree_empty_clicked(move || p.tree_empty_clicked());
        let p = me.clone();
        lib.on_project_row_double_clicked(move |i| p.project_row_double_clicked(index(i)));
        let p = me.clone();
        lib.on_project_row_menu(move |i| p.project_row_menu(index(i)));
        Ctl::wire_project_drop(me, &lib);
        let p = me.clone();
        lib.on_project_fold_all(move || p.project_fold_all());
        let p = me.clone();
        lib.on_project_centre(move || p.project_centre_key());
        let p = me.clone();
        lib.on_trash_row_clicked(move |i| p.trash_row_clicked(index(i)));
        let p = me.clone();
        lib.on_trash_row_folded(move |i| p.trash_row_folded(index(i)));
        let p = me.clone();
        lib.on_trash_row_restore(move |i| p.trash_row_restore(index(i)));
        let p = me.clone();
        lib.on_trash_row_menu(move |i| p.trash_row_menu(index(i)));
        let p = me.clone();
        lib.on_trash_restore(move || p.trash_restore());
        let p = me.clone();
        lib.on_pointer_down(move |x, y, _, _| p.pointer_down(x, y));
        let p = me.clone();
        lib.on_pointer_moved(move |x, y| p.pointer_moved(x, y));
        let p = me.clone();
        lib.on_pointer_up(move |x, y, command, shift| {
            let (command, shift) = crate::system::held(command, shift);
            p.pointer_up(x, y, command, shift);
        });
        let p = me.clone();
        lib.on_context(move |x, y| p.context(x, y));
        let p = me.clone();
        lib.on_menu_chosen(move |i| p.menu_chosen(index(i)));
        let p = me.clone();
        lib.on_menu_opened(move |i| p.menu_opened(usize::try_from(i).ok()));
        let p = me.clone();
        lib.on_menu_sub_chosen(move |i| p.menu_sub_chosen(index(i)));
        let p = me.clone();
        lib.on_empty_acted(move || if p.state.borrow().org.projects_surface { p.new_empty_project() } else { p.act(crate::Act::Open) });
        let p = me.clone();
        lib.on_new_project(move || p.new_empty_project());
        let p = me.clone();
        lib.on_medal_picked(move |m| p.medal_picked(m));
        let p = me.clone();
        lib.on_tile_medal_picked(move |i, m| p.tile_medal_picked(i.max(0) as usize, m));
        let p = me.clone();
        lib.on_filter_picked(move |m| p.filter_picked(m));
        let p = me.clone();
        lib.on_filter_line_picked(move |at| p.filter_line_picked(at));
        let p = me.clone();
        lib.on_title_committed(move |t| p.title_committed(&t));
        let p = me.clone();
        lib.on_title_edited(move |t| p.title_edited(&t));
        let p = me.clone();
        lib.on_select_roll_type(move || p.act(crate::Act::SelectRollType));
        let p = me.clone();
        lib.on_shot_date_committed(move |m, d, y| p.shot_date_committed(&m, &d, &y));
        let p = me.clone();
        lib.on_shot_date_cleared(move || p.shot_date_cleared());
        let p = me.clone();
        lib.on_camera_body_committed(move |t| p.camera_body_committed(&t));
        let p = me.clone();
        lib.on_roll_lens_committed(move |t| p.roll_lens_committed(&t));
        let p = me.clone();
        lib.on_description_committed(move |t| p.description_committed(&t));
    }
}
