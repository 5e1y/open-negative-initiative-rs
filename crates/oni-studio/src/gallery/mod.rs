//! The gallery: the roll's photos as tiles, each its sidecar developed as every gallery of ONI draws it
//! (`oni_engine::thumbnails::drawn`), on an engine apart from the canvas's and kept in the support folder.

pub mod bands;
pub mod empty;
pub mod filter;
pub mod medals;
pub mod tile_drag;
pub mod info;
pub mod reset_roll;
pub mod trash;
pub mod side_column;

use crate::editor::reader;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, ObjectFit, ParentElement, RenderImage, SharedString, Styled, StyledImage, Window, div, img, prelude::*};
use crate::ds::theme::px;
use oni_engine::display::Screen;
use oni_engine::gallery::Metrics;
use oni_engine::render::{self, Previews};
use oni_engine::thumbnails;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// A tile landed: its photo and its picture.
pub type Tile = (String, Arc<RenderImage>);

/// The tiles rendered since launch, a tile read back from the disk's cache left out, which the flows read.
pub static DRAWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The gallery's own state, apart from the folder's photos and selection the editor shares.
pub struct Gallery {
    /// The photos of the folder in the ONI Trash, and whether the gallery shows them alone.
    pub trashed: std::collections::BTreeSet<String>,
    pub trash_open: bool,
    /// The Kit asked by a press on the gallery's ground, in the roll's column until a photo is picked.
    pub kit_asked: bool,
    pub sides: crate::library::navigator::Sides,
    /// Each photo's tile by its path, as GPUI holds it until it is let go.
    pub tiles: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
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
}

impl Gallery {
    /// The gallery of `paths`, their medals, trash and gear read, on `columns`, `bands` the folder's rolls when it holds them.
    pub fn new(paths: &[String], drawer: Drawer, bands: Option<crate::gallery::bands::Bands>, columns: usize) -> Gallery {
        let (medals, trashed, gear) = medals::read(paths);
        let sides = crate::library::navigator::Sides { bands, ..Default::default() };
        Gallery { trashed, trash_open: false, kit_asked: false, sides, tiles: Default::default(), drawer, columns, kept_press: None, medals, filter: Default::default(), gear }
    }
}

/// The photos waiting for their tile, the latest asked for first.
#[derive(Clone, Default)]
pub struct Drawer {
    queue: Arc<(Mutex<VecDeque<String>>, Condvar)>,
}

impl Drawer {
    /// Starts the thread drawing the tiles once the canvas's engine exists, each sent on `landed`.
    pub fn start(engine: Arc<OnceLock<render::Shared>>, support: PathBuf, landed: futures::channel::mpsc::UnboundedSender<Tile>) -> Drawer {
        let drawer = Drawer::default();
        let queue = drawer.queue.clone();
        let run = move || {
            // A tile's decode yields to any the hand waits on.
            oni_engine::decode_gate::in_background();
            let editor = loop {
                if let Some(e) = engine.get() {
                    break e.clone();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            // Its own engine on the canvas's device, so the canvas's renders wait one submission, never a tile.
            let engine = apart(&editor);
            let previews = Arc::new(Mutex::new(Previews::default()));
            let mut seed = 0u32;
            loop {
                let path = {
                    let (held, ready) = &*queue;
                    let mut q = held.lock().expect("tiles");
                    if q.is_empty()
                        && let Ok(mut e) = engine.lock()
                    {
                        // Idle, the textures sized to the last photo's decode go back to the GPU.
                        e.purge();
                    }
                    while q.is_empty() {
                        q = ready.wait(q).expect("tiles");
                    }
                    q.pop_front().expect("a photo")
                };
                let Some(fingerprint) = oni_library::relink::fingerprint(Path::new(&path)) else { continue };
                seed = seed.wrapping_add(1);
                match thumbnails::drawn(&engine, &previews, &path, Screen::DisplayP3, seed, (&support, &fingerprint)) {
                    Ok((jpeg, (rgba, w, h))) => {
                        if jpeg.is_some() {
                            DRAWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        if let Some(jpeg) = jpeg
                            && let Err(e) = thumbnails::persist(&support, &fingerprint, &jpeg)
                        {
                            eprintln!("oni-studio: a tile not kept: {e}");
                        }
                        if let Some(tile) = picture(rgba, w, h)
                            && landed.unbounded_send((path, tile)).is_err()
                        {
                            return;
                        }
                    }
                    Err(e) => eprintln!("oni-studio: a tile: {}", reader::said(&e)),
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("tiles".into()).spawn(run) {
            eprintln!("oni-studio: no thread for the tiles: {e}");
        }
        drawer
    }

    /// `path`'s tile drawn after those asked before it.
    pub fn ask(&self, path: &str) {
        self.asked(path, false);
    }

    /// `path`'s tile drawn next.
    pub fn ask_first(&self, path: &str) {
        self.asked(path, true);
    }

    fn asked(&self, path: &str, first: bool) {
        let (held, ready) = &*self.queue;
        let Ok(mut q) = held.lock() else { return };
        q.retain(|p| p != path);
        if first {
            q.push_front(path.to_string());
        } else {
            q.push_back(path.to_string());
        }
        ready.notify_one();
    }
}

/// An engine apart on the canvas's device, laying the canvas's proof, so a tile or a frame shows as the canvas does.
pub fn apart(editor: &render::Shared) -> render::Shared {
    let Ok(apart) = editor.apart() else { return editor.clone() };
    let proof = editor.lock().ok().and_then(|e| e.proof.wanted.clone());
    if let Ok(mut e) = apart.lock() {
        e.proof.wanted = proof;
    }
    apart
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
    /// The tiles in rows of `columns`, the selected ones ringed; a double click opens one.
    pub fn gallery_screen(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let m = Metrics::GALLERY;
        let column = (self.roll_waits() || self.prepare.asked) && self.projects.showing.is_none();
        let kit = self.selected.is_empty() && !column && (self.gallery.kit_asked || self.paths.is_empty());
        let info = match () {
            _ if kit => Some(self.kit_column(cx)),
            _ if self.gallery.trash_open => Some(self.trash_column(cx)),
            _ if self.projects.showing.is_some() => self.project_column(cx),
            _ => self.info_column(cx).filter(|_| !column),
        };
        let right = if column || info.is_some() { theme::PANEL_WIDTH } else { 0.0 };
        let width = f32::from(window.viewport_size().width) - theme::LIBRARY_WIDTH - right;
        let bands = self.gallery_bands(&self.shown());
        let counts: Vec<(String, String, usize)> = bands.iter().map(|(t, c, b)| (t.clone(), c.clone(), b.len())).collect();
        let layout = oni_engine::gallery::Layout::new(&counts, self.gallery.columns, width, m);
        // Whole points, rounded down so a row never passes the width the layout shared out.
        let (w, h) = (layout.tile.0.floor(), layout.tile.1.round());
        let mut sections = Vec::new();
        for (title, trail, shown) in bands {
            let mut grid = div().flex().flex_wrap().gap(px(m.gutter)).px(px(m.margin)).pb(px(m.padding));
            for i in shown {
                let path = &self.paths[i];
                let carried = self.carried(i);
                let picked = self.selected.contains(&i);
                let mut tile = div()
                    .id(SharedString::from(format!("tile-{i}")))
                    .w(px(w))
                    .h(px(h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::radius_card())
                    .bg(c(theme::TILE))
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        let plain = e.modifiers == Modifiers::default();
                        if e.modifiers.control {
                            this.tile_menu(i, e.position, cx)
                        } else if !this.press_kept(i, e.click_count, plain) {
                            this.pick(i, e.click_count, e.modifiers, cx)
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(move |this, _e, _w, cx| this.released(i, cx)))
                    .on_drag(crate::gallery::tile_drag::Dragged(i), move |_d, _at, _w, cx| cx.new(|_| crate::gallery::tile_drag::Badge(carried)))
                    .child(crate::ds::geom::probe(format!("tile-{i}")))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.tile_menu(i, e.position, cx);
                    }));
                if let Some(t) = self.gallery.tiles.get(path) {
                    tile = tile.child(img(t.clone()).size_full().object_fit(ObjectFit::Contain));
                }
                let group = SharedString::from(format!("tile-group-{i}"));
                let badge = self.gallery.medals.get(path).copied().and_then(|m| crate::gallery::medals::badge(m, group.clone()));
                let keys = (!self.gallery.trash_open).then(|| self.tile_keys(i, group.clone(), cx));
                tile = tile.relative().group(group).children(badge).children(keys);
                if picked {
                    let inner = div().absolute().inset(px(2.0)).rounded(px(10.0)).border_1().border_color(c(theme::SCRIM));
                    tile = tile.child(div().absolute().inset_0().rounded(theme::radius_card()).border_2().border_color(c(theme::SELECTED)).child(inner));
                }
                grid = grid.child(tile);
            }
            sections.push(self.band_heading(title, trail, m).into_any_element());
            sections.push(grid.into_any_element());
        }
        let tiles = match self.prepare.placing {
            Some(_) => self.window_card(cx),
            None => {
                // A press on the ground between the tiles picks none, and the Kit takes the roll's column.
                let scroll = div().id("gallery").relative().size_full().pt(px(m.padding)).overflow_y_scroll().child(crate::ds::geom::probe("gallery")).children(sections);
                let scroll = scroll.children(self.empty_grid(cx));
                let scroll = scroll.on_mouse_down(MouseButton::Left, cx.listener(|this, _e, _w, cx| {
                    this.selected.clear();
                    this.gallery.kit_asked = true;
                    cx.notify();
                }));
                div().flex_1().h_full().flex().flex_col().child(crate::app::card::card().child(scroll)).child(self.status_line(cx)).into_any_element()
            }
        };
        div().flex_1().min_h_0().flex().children(self.nav_column(cx)).child(tiles).when(column, |d| d.child(self.prepare_column(cx))).children(info)
    }

    /// A press on a tile: it alone is selected, a double click opening it; ⌘ adds or takes it away, ⇧ selects every
    /// tile from the photo at `index` to it, as the Finder does.
    pub fn pick(&mut self, i: usize, clicks: usize, m: Modifiers, cx: &mut Context<Self>) {
        self.gallery.kit_asked = false;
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
        if self.prepare.unprepared.contains(&self.index) {
            self.notice = Some(oni_i18n::tr("To edit this photograph, prepare the roll first").to_string());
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
        self.gallery.drawer.ask_first(self.path());
        cx.notify();
    }

    /// Every tile let go of, in GPUI's atlas too, which keeps a picture until told.
    pub fn drop_tiles(&mut self, cx: &mut Context<Self>) {
        for (_, tile) in self.gallery.tiles.drain() {
            cx.drop_image(tile, None);
        }
    }

    /// A tile landed, shown.
    pub fn tile_landed(&mut self, (path, tile): Tile, cx: &mut Context<Self>) {
        // GPUI's atlas keeps a picture until it is let go.
        if let Some(old) = self.gallery.tiles.insert(path, tile) {
            cx.drop_image(old, None);
        }
        cx.notify();
    }

    /// The photo selected moved one tile, or one row up or down; with ⇧ the tile reached joins the selection.
    pub fn select_by(&mut self, key: &str, shift: bool, cx: &mut Context<Self>) {
        let by = match key {
            "left" => -1,
            "right" => 1,
            "up" => -(self.gallery.columns as isize),
            _ => self.gallery.columns as isize,
        };
        let Some(next) = self.shown_from(self.index, by) else { return };
        self.index = next;
        if !shift {
            self.selected.clear();
        }
        self.selected.insert(self.index);
        cx.notify();
    }

    /// ⌘+ and ⌘−: the gallery's tiles one rung larger or smaller.
    pub fn zoom_gallery(&mut self, by: i32, cx: &mut Context<Self>) {
        self.gallery.columns = oni_engine::gallery::column_step(self.gallery.columns, by);
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::GALLERY_COLUMNS, self.gallery.columns.into());
        cx.notify();
    }
}
