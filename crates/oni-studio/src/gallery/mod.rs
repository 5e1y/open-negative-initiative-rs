//! The gallery: the roll's photos as tiles, each its sidecar developed as every gallery of ONI draws it
//! (`oni_engine::thumbnails::drawn`), on an engine apart from the canvas's and kept in the support folder.

pub mod bands;
pub mod drawer;
pub mod empty;
pub mod filter;
pub mod medals;
pub mod tile_drag;
pub mod info;
pub mod reset_roll;
pub mod trash;
pub mod side_column;
pub mod striking;
pub mod grid;
pub mod heading;
pub mod keys;
pub mod listing;
pub mod marks;
pub mod reach;
pub mod reading;
pub mod tile_marks;
pub mod tiles;

pub use drawer::{DRAWN, Drawer, Tile};
pub use keys::Moves;

use crate::studio::Studio;
use crate::ds::theme;
use gpui::{Context, IntoElement, Modifiers, ParentElement, RenderImage, Styled, Window, div, prelude::*};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The gallery's own state, apart from the folder's photos and selection the editor shares.
pub struct Gallery {
    /// The photos of the folder in the ONI Trash, and whether the gallery shows them alone.
    pub trashed: std::collections::BTreeSet<String>,
    pub trash_open: bool,
    /// The ONI Trash's row last pressed in the column, lit while the trash shows: `""` its own, else a folder's.
    pub trash_picked: Option<String>,
    /// The Kit asked by a press on the gallery's ground, in the roll's column until a photo is picked.
    pub kit_asked: bool,
    pub sides: crate::library::navigator::Sides,
    /// Each photo's tile by its path, as GPUI holds it until it is let go, the least recently shown let go first.
    pub tiles: tiles::Tiles,
    pub drawer: crate::gallery::Drawer,
    /// The gallery's columns, a rung of `oni_engine::gallery::COLUMN_STEPS`.
    pub columns: usize,
    /// The tile a plain press left in a wider selection, narrowed to it on a release with no drag.
    pub kept_press: Option<usize>,
    /// Each photo's medal, as the tiles wear it, and the medal the gallery keeps, none for every photo.
    pub medals: std::collections::HashMap<String, oni_settings::Medal>,
    pub filter: oni_engine::library::Filter,
    /// Each photo's gear as the library reads it, which the filter's bodies and lenses come from.
    pub gear: std::collections::HashMap<String, oni_library::Entry>,
    /// The grid's scroll from its document's top, its room on screen as last laid, and the layout laid there.
    pub scroll: f32,
    pub area: Option<gpui::Bounds<gpui::Pixels>>,
    pub laid: Option<grid::Laid>,
    /// The photo the next grid laid shows, scrolled the least to reveal it.
    pub aim: Option<usize>,
    /// The photo the editor showed last, which Show the Selected Photo finds with none picked while the gallery shows it.
    pub opened: Option<String>,
    /// The photos in view the drawer was last told to draw first.
    pub viewed: Vec<String>,
    /// The folder read under way, a newer one leaving an older one's landings unlaid.
    pub reading: u64,
    /// Each RGB frame's seal, each original out of reach or in the cloud, each RAW's paired JPEG, as the photos' marks
    /// were last read.
    pub seals: std::collections::HashMap<String, reading::Seal>,
    pub away: std::collections::HashMap<String, oni_library::presence::Presence>,
    pub cloud: std::collections::BTreeSet<String>,
    pub companions: std::collections::HashMap<String, String>,
    /// The folder opened that landed no roll and its state as read: one there holding no photo, or one out of reach, its
    /// kept thumbnails under the banner that says so.
    pub unreached: Option<(String, oni_library::presence::Presence)>,
    /// Where that folder seems to be now, and the identities the library's folders were last read with.
    pub leads: crate::library::leads::Leads,
    /// The watches on the folder shown and the library's folders, and whether the folder shown is owed a read.
    pub fresh: crate::library::watching::Fresh,
    /// The photo a drop named, opened in the editor once its folder's read lands, and the files the Finder carries over
    /// the window, opened where they are let go.
    pub opening: Option<crate::library::opening::Opening>,
    pub carried: Option<gpui::ExternalPaths>,
    /// The library's field for a folder's name while a band's heading holds it.
    pub band_field: Option<gpui::EntityId>,
    /// The tile the grid's keys stand on, ringed: the one last pressed or reached, while the selection holds it.
    pub cursor: Option<usize>,
    /// Where ⇧ runs from: the photo last pressed alone or with ⌘, or reached by a key; none once a press on the ground
    /// outside the ONI Trash let it go, ⇧ then picking alone until a photo is picked again.
    pub anchor: Option<usize>,
    /// The medals a hand just gave or took off, landing or leaving on their tiles.
    pub struck: std::collections::HashMap<String, striking::Struck>,
    /// The history's revision last read, and the photos its steps wrote since, their tiles drawn again at rest.
    pub written: (u64, BTreeSet<String>),
    /// The photo left in the editor flying back into its tile, which stays blank under it until it lands.
    pub homing: Option<crate::editor::stand_in::Homing>,
    /// The scroll the knob was last laid at, so a drag of it is told from a scroll the grid made.
    pub knob: f32,
    /// The listing the frame being laid reads, worked out at its top.
    pub frame: crate::gallery::listing::Listing,
    /// The home folder and the volumes' mount, read once at launch, which every disk's presence is told against.
    pub computer: oni_library::navigator::Computer,
}

impl Gallery {
    /// The gallery of `bands` on `columns`, its marks laid once read.
    pub fn new(drawer: Drawer, bands: Option<crate::gallery::bands::Bands>, columns: usize) -> Gallery {
        let sides = crate::library::navigator::Sides { bands, ..Default::default() };
        Gallery {
            trashed: Default::default(),
            trash_open: false,
            trash_picked: None,
            kit_asked: false,
            sides,
            tiles: Default::default(),
            drawer,
            columns,
            kept_press: None,
            medals: Default::default(),
            filter: Default::default(),
            gear: Default::default(),
            scroll: 0.0,
            area: None,
            laid: None,
            aim: None,
            opened: None,
            viewed: Vec::new(),
            reading: 0,
            seals: Default::default(),
            away: Default::default(),
            cloud: Default::default(),
            companions: Default::default(),
            unreached: None,
            leads: Default::default(),
            fresh: Default::default(),
            opening: None,
            carried: None,
            band_field: None,
            cursor: None,
            anchor: None,
            struck: Default::default(),
            written: Default::default(),
            homing: None,
            knob: 0.0,
            frame: Default::default(),
            computer: oni_library::navigator::Computer::system(),
        }
    }
}

/// What the gallery's right column shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Trash,
    Project,
    Kit,
    Info,
}

/// RGBA bytes as GPUI's image, which it holds in B, G, R, A order.
pub(crate) fn picture(mut rgba: Vec<u8>, w: usize, h: usize) -> Option<Arc<RenderImage>> {
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

impl Studio {
    /// The grid of the photos shown between the library and the roll's column, or the window step's card.
    pub fn gallery_screen(&mut self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let column = self.prepare_column_shown();
        let info = match self.side() {
            Some(Side::Trash) => Some(self.trash_column(cx)),
            Some(Side::Project) => self.project_column(cx),
            Some(Side::Kit) => Some(self.kit_column(cx)),
            Some(Side::Info) => self.info_column(cx),
            None => None,
        };
        let right = if column || info.is_some() { theme::PANEL_WIDTH } else { 0.0 };
        let estimate = f32::from(window.viewport_size().width) - theme::LIBRARY_WIDTH - right;
        self.lay_grid(self.gallery.area.map_or(estimate, |a| f32::from(a.size.width)));
        let tiles = match self.prepare.placing {
            Some(_) => self.window_card(cx),
            None => {
                let grid = div().relative().flex_1().min_h_0().child(self.grid(window, cx));
                let card = crate::app::card::card().flex().flex_col().children(self.reach_banner(cx)).child(grid);
                // No least width of its own: a banner's long words wrap in the middle instead of pushing the right column out.
                div().flex_1().min_w_0().h_full().flex().flex_col().child(card).child(self.status_line(cx)).into_any_element()
            }
        };
        // Back from the export, the columns travel in from the window's sides as the bar comes down.
        let away = self.travel();
        let nav = self.nav_column(cx).map(|n| div().relative().left(theme::px((-away * theme::LIBRARY_WIDTH).round())).child(n));
        let info = info.map(|i| div().relative().left(theme::px((away * theme::PANEL_WIDTH).round())).child(i));
        div().flex_1().min_h_0().flex().children(nav).child(tiles).when(column, |d| d.child(self.prepare_column(cx))).children(info)
    }

    /// Whether Prepare's film step stands in the gallery's column, a roll waiting on it or a Prepare asked; the ONI
    /// Trash and the projects are no roll, so they keep their own column.
    pub(crate) fn prepare_column_shown(&self) -> bool {
        (self.roll_waits() || self.prepare.asked) && self.projects.showing.is_none() && !self.gallery.trash_open
    }

    /// The gallery's right column: the ONI Trash and a project keep their own; in a folder the Kit stands in for the
    /// roll's Info while nothing is picked after a press on the ground or no photo shows; none beside Prepare's.
    pub fn side(&self) -> Option<Side> {
        match () {
            _ if self.gallery.trash_open => Some(Side::Trash),
            _ if self.projects.showing.is_some() => Some(Side::Project),
            _ if self.prepare_column_shown() => None,
            _ if self.selected.is_empty() && (self.gallery.kit_asked || self.paths.is_empty()) => Some(Side::Kit),
            _ => Some(Side::Info),
        }
    }

    /// A press on a tile, where the keys then stand: it alone is selected and anchored, a double click opening it, read
    /// ahead outside the ONI Trash; the command key (⌘ on a Mac, Ctrl elsewhere) takes it in or out, ⇧ adds the run from
    /// the anchor in the order shown (`keys::picked`).
    pub fn pick(&mut self, i: usize, clicks: usize, m: Modifiers, cx: &mut Context<Self>) {
        let anchor = self.anchor();
        self.chosen_in_gallery();
        let order = self.gallery.laid.as_ref().map_or_else(|| self.shown(), |l| l.order.clone());
        if let Some((selected, anchor)) = keys::picked(&self.selected, anchor, &order, i, m.secondary(cx), m.shift) {
            self.select(selected, Some(anchor), i, Moves::RING);
        } else {
            self.select_alone(i, Moves::RING);
            match clicks >= 2 {
                true => self.edit(cx),
                false if !self.gallery.trash_open => {
                    self.balance_selected();
                    self.decode_selected();
                }
                false => {}
            }
        }
        cx.notify();
    }

    /// The selected photo opened in the editor.
    pub fn edit(&mut self, cx: &mut Context<Self>) {
        let at = self.to_edit();
        // A gallery showing no photo, empty or its folder still being read, has none to open; the ONI Trash's open none.
        if self.editing || self.paths.get(at).is_none_or(|p| self.gallery.trashed.contains(p)) {
            return;
        }
        self.gallery.homing = None;
        if self.waits_on_prepare(at) {
            self.notice.tell(oni_i18n::tr("Prepare the Roll"), oni_i18n::tr("To edit this photograph, prepare the roll first"));
            return cx.notify();
        }
        if self.moving_said(oni_i18n::tr("Edit")) {
            return cx.notify();
        }
        // The photo opened stands as the open one, in place of the one Prepare's window held.
        self.index = at;
        self.editing = true;
        self.editor.viewport.next_photo(oni_engine::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed));
        self.open(cx);
        self.join_selection(self.selected.clone(), cx);
    }

    /// The photo an opening opens: the one the gallery stands on, or while Prepare's window holds that one the photo
    /// picked, as `select` moves the open photo only as a photo opens.
    fn to_edit(&self) -> usize {
        if self.prepare.placing.is_none() {
            return self.index;
        }
        let order = self.gallery.laid.as_ref().map_or(&[][..], |l| l.order.as_slice());
        keys::to_open(&self.selected, self.gallery.cursor.unwrap_or(self.index), self.gallery.cursor, order)
    }

    /// Back to the gallery, the photo's sidecar written and its tile drawn again first, the photo flying into its tile.
    pub fn back(&mut self, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        self.gallery.homing = self.homing(cx);
        self.gallery.opened = Some(self.path().to_string());
        self.store.close();
        self.leave_together(cx);
        self.lay_split(None, cx);
        self.editing = false;
        self.canvas.update(cx, |c, cx| c.leave(cx));
        self.select_alone(self.index, Moves::NONE);
        // A filter laid in the editor may have left the open photo out: the gallery lands on the next it shows.
        self.keep_on_shown(Moves::REVEAL);
        self.editor.panel.drag = None;
        self.listing = None;
        self.redraw_written();
        self.gallery.drawer.ask_first(self.path());
        self.let_go_kept();
        cx.notify();
    }

    /// The photos the history's newest steps wrote, read as each lands, an undo's and a redo's included.
    pub fn note_written(&mut self) {
        let history = self.store.history();
        if history.revision() == self.gallery.written.0 {
            return;
        }
        self.gallery.written.1.extend(history.undo_paths().into_iter().chain(history.redo_paths()));
        self.gallery.written.0 = history.revision();
    }

    /// Each photo a step wrote has its tile drawn again ahead of the folder's, so no tile keeps a look its photo left.
    pub fn redraw_written(&mut self) {
        self.note_written();
        for path in std::mem::take(&mut self.gallery.written.1) {
            self.gallery.drawer.ask_first(&path);
        }
    }

    /// The tiles of the photos listed that never landed asked after the others; one landed, held or let go, is not drawn
    /// again, as the view asks a tile it lacks and a step asks the tiles it wrote.
    pub fn ask_undrawn(&self) {
        let tiles = &self.gallery.tiles;
        self.paths.iter().filter(|p| !tiles.made(p)).for_each(|p| self.gallery.drawer.ask(p));
    }

    /// Every tile let go of, in GPUI's atlas too, which keeps a picture until told.
    pub fn drop_tiles(&mut self, cx: &mut Context<Self>) {
        for tile in self.gallery.tiles.drain() {
            cx.drop_image(tile, None);
        }
    }

    /// A tile landed, shown; one that cannot be made counted done, never asked again.
    pub fn tile_landed(&mut self, (path, tile): Tile, cx: &mut Context<Self>) {
        let Some(tile) = tile else {
            self.gallery.tiles.failed(path);
            return cx.notify();
        };
        // GPUI's atlas keeps a picture until it is let go.
        let in_view = self.gallery.viewed.contains(&path);
        for gone in self.gallery.tiles.insert(path, tile, in_view) {
            cx.drop_image(gone, None);
        }
        cx.notify();
    }

    /// ⌘+ and ⌘−: the gallery's tiles one rung larger or smaller.
    pub fn zoom_gallery(&mut self, by: i32, cx: &mut Context<Self>) {
        self.gallery.columns = oni_engine::gallery::column_step(self.gallery.columns, by);
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::GALLERY_COLUMNS, self.gallery.columns.into());
        cx.notify();
    }
}
