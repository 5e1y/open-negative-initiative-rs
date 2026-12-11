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
pub mod reach;
pub mod reading;
pub mod tile_marks;
pub mod tiles;

pub use drawer::{DRAWN, Drawer, Tile};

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
    /// The photos in view the drawer was last told to draw first.
    pub viewed: Vec<String>,
    /// The folder read under way, a newer one leaving an older one's landings unlaid.
    pub reading: u64,
    /// Each RGB frame's seal, each original out of reach, each RAW's paired JPEG, as the photos' marks were last read.
    pub seals: std::collections::HashMap<String, reading::Seal>,
    pub away: std::collections::HashMap<String, oni_library::presence::Presence>,
    pub companions: std::collections::HashMap<String, String>,
    /// The folder opened out of reach and its state as read, its kept thumbnails under the banner that says so.
    pub unreached: Option<(String, oni_library::presence::Presence)>,
    /// The library's field for a folder's name while a band's heading holds it.
    pub band_field: Option<gpui::EntityId>,
    /// The tile the grid's keys stand on, ringed, since the last arrow; a press puts it down.
    pub cursor: Option<usize>,
    /// The medals a hand just gave or took off, landing or leaving on their tiles.
    pub struck: std::collections::HashMap<String, striking::Struck>,
}

impl Gallery {
    /// The gallery of `bands` on `columns`, its marks laid once read.
    pub fn new(drawer: Drawer, bands: Option<crate::gallery::bands::Bands>, columns: usize) -> Gallery {
        let sides = crate::library::navigator::Sides { bands, ..Default::default() };
        Gallery {
            trashed: Default::default(),
            trash_open: false,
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
            viewed: Vec::new(),
            reading: 0,
            seals: Default::default(),
            away: Default::default(),
            companions: Default::default(),
            unreached: None,
            band_field: None,
            cursor: None,
            struck: Default::default(),
        }
    }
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
        let column = (self.roll_waits() || self.prepare.asked) && self.projects.showing.is_none();
        let kit = self.selected.is_empty() && !column && (self.gallery.kit_asked || self.paths.is_empty());
        let info = match () {
            _ if kit => Some(self.kit_column(cx)),
            _ if self.gallery.trash_open => Some(self.trash_column(cx)),
            _ if self.projects.showing.is_some() => self.project_column(cx),
            _ => self.info_column(cx).filter(|_| !column),
        };
        let right = if column || info.is_some() { theme::PANEL_WIDTH } else { 0.0 };
        let estimate = f32::from(window.viewport_size().width) - theme::LIBRARY_WIDTH - right;
        self.lay_grid(self.gallery.area.map_or(estimate, |a| f32::from(a.size.width)));
        let tiles = match self.prepare.placing {
            Some(_) => self.window_card(cx),
            None => {
                let grid = div().relative().flex_1().min_h_0().child(self.grid(window, cx));
                let card = crate::app::card::card().flex().flex_col().children(self.reach_banner(cx)).child(grid);
                div().flex_1().h_full().flex().flex_col().child(card).child(self.status_line(cx)).into_any_element()
            }
        };
        // Back from the export, the columns travel in from the window's sides as the bar comes down.
        let away = self.travel();
        let nav = self.nav_column(cx).map(|n| div().relative().left(theme::px((-away * theme::LIBRARY_WIDTH).round())).child(n));
        let info = info.map(|i| div().relative().left(theme::px((away * theme::PANEL_WIDTH).round())).child(i));
        div().flex_1().min_h_0().flex().children(nav).child(tiles).when(column, |d| d.child(self.prepare_column(cx))).children(info)
    }

    /// A press on a tile: it alone is selected, a double click opening it; ⌘ adds or takes it away, ⇧ selects every
    /// tile from the photo at `index` to it, as the Finder does.
    pub fn pick(&mut self, i: usize, clicks: usize, m: Modifiers, cx: &mut Context<Self>) {
        (self.gallery.kit_asked, self.gallery.cursor) = (false, None);
        if m.shift {
            self.selected = self.shown().into_iter().filter(|&j| j >= self.index.min(i) && j <= self.index.max(i)).collect();
        } else if m.platform && self.selected.contains(&i) && self.selected.len() > 1 {
            self.selected.remove(&i);
            self.index = if self.index == i { self.selected.first().copied().unwrap_or(i) } else { self.index };
        } else if m.platform {
            self.selected.insert(i);
            self.index = i;
        } else {
            self.selected = BTreeSet::from([i]);
            self.index = i;
            match clicks >= 2 {
                true => self.edit(cx),
                false => {
                    self.balance_selected();
                    self.decode_selected();
                }
            }
        }
        cx.notify();
    }

    /// The selected photo opened in the editor.
    pub fn edit(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            return;
        }
        if self.waits_on_prepare(self.index) {
            self.notice.set(Some(oni_i18n::tr("To edit this photograph, prepare the roll first").to_string()));
            return cx.notify();
        }
        if self.writes_said() {
            return cx.notify();
        }
        self.editing = true;
        self.editor.viewport.next_photo(oni_engine::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed));
        self.open(cx);
        self.join_selection(cx);
    }

    /// Back to the gallery, the photo's sidecar written and its tile drawn again first.
    pub fn back(&mut self, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        self.store.close();
        self.leave_together(cx);
        self.lay_split(None, cx);
        self.editing = false;
        self.canvas.update(cx, |c, _| c.standing.left());
        self.selected = BTreeSet::from([self.index]);
        self.editor.panel.drag = None;
        self.listing = None;
        self.gallery.aim = Some(self.index);
        self.gallery.drawer.ask_first(self.path());
        cx.notify();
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
