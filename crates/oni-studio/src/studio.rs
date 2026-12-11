//! The editor: the open photo's store and history, its canvas, the panel laid from the parameters' registry, and the keys that walk them.

use crate::editor::canvas::{CanvasView, Job, Renderer};
use crate::editor::reader::{self, Reader};
use gpui::{Context, Entity, FocusHandle, KeyDownEvent, Pixels, Point, Window};
use oni_engine::viewport::Viewport;
use oni_core::{Command, EditorStore};
use oni_params::{Automation, Opening, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

/// What a bracket key or a brush key moves the brush by, in pixels of the scan.
pub const BRUSH_STEP: f64 = 4.0;

pub struct Studio {
    pub store: EditorStore,
    pub paths: Vec<String>,
    pub index: usize,
    pub renderer: Renderer,
    pub canvas: Entity<CanvasView>,
    pub size: Rc<Cell<((u32, u32), f32)>>,
    pub focus: FocusHandle,
    pub tab: Tab,
    /// Compare's split, a fraction of the canvas's width, none while Compare is off; whether the hand holds it.
    pub split: Option<f32>,
    pub splitting: bool,
    /// The history column shown, and the states its keys chose, two of them compared.
    pub history_shown: bool,
    /// The slider whose value is typed over, and its field.
    pub typing: Option<(&'static str, gpui::Entity<crate::ds::text_field::Field>)>,
    /// The measuring window Copy Window took, for Paste Window.
    pub window_board: Option<oni_settings::cg::Rect>,
    /// The channel More Colour Settings shows, 0 for red.
    pub channel_tab: usize,
    /// The tab a canvas tool opened from, with the open photo and its settings then, whose part the tool moves Cancel
    /// puts back.
    pub tool_entry: Option<(Tab, usize, oni_settings::PipelineSettings)>,
    pub chosen: Vec<crate::editor::history::Choice>,
    pub folded: HashSet<&'static str>,
    /// The open photo's folds of blocks its state decides, as the hand or a mode's step left them.
    pub photo_folds: std::collections::HashMap<&'static str, bool>,
    /// Each photo's settings as the journal last read them, so a rest notes the rows it moved.
    pub year_last: std::collections::HashMap<String, PipelineSettings>,
    /// The slider a hand holds, and where it took its knob.
    pub drag: Option<&'static str>,
    pub grip: crate::editor::panel::sliding::Grip,
    /// Where the hand took Straighten's dial and the angle it held then.
    pub dial: Option<(gpui::Pixels, f32)>,
    /// The Details tab's loupe: its ratio and the picture last landed.
    pub details: crate::editor::panel::details_band::DetailsBand,
    /// The Per-Channel Levels block's channel, handle held and plot.
    pub levels: crate::editor::panel::levels::LevelsState,
    pub editors: crate::editor::panel::plots::EditorsState,
    pub copying: crate::editor::copy_sheet::Copying,
    /// The choice whose list is open.
    pub listing: Option<&'static str>,
    pub stock_search: Option<crate::editor::panel::stock_search::StockSearch>,
    /// The automation reading the photo, its key shown busy.
    pub reading: Option<&'static str>,
    pub notice: Option<String>,
    /// The photos waiting on a Prepare, by index, and the roll's Prepare.
    pub unprepared: std::collections::BTreeSet<usize>,
    pub prepare: crate::prepare::Prepare,
    pub roll: Option<crate::editor::panel::prepared_roll::Scope>,
    /// The photos of the folder in the ONI Trash, and whether the gallery shows them alone.
    pub trashed: std::collections::BTreeSet<String>,
    pub trash_open: bool,
    pub settings_open: bool,
    /// The page Settings shows, kept while the app runs so the sheet opens where it was left.
    pub settings_page: usize,
    pub panel_hidden: bool,
    /// The Kit asked by a press on the gallery's ground, in the roll's column until a photo is picked.
    pub kit_asked: bool,
    /// The editor's library column folded away by the canvas's toggle.
    pub library_hidden: bool,
    /// The editor's film strip one photo a row, else two.
    pub strip_singles: bool,
    pub menus_laid: Option<crate::app::menus::Titles>,
    /// The choices Settings holds that a parameter's showing reads.
    pub prefs: Prefs,
    /// The part of the photo the canvas shows.
    pub viewport: Viewport,
    /// Where a hand pressed on the canvas last, in window points, while it pans.
    pub grab: Option<Point<Pixels>>,
    pub histogram: Entity<crate::editor::histogram::HistogramView>,
    /// Whether the editor shows, else the gallery.
    pub editing: bool,
    pub tiles: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    /// Edit Together's thread and the frames it drew.
    pub sheet: crate::editor::tools::sheet::Sheet,
    pub sheet_frames: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    pub sides: crate::library::navigator::Sides,
    pub drawer: crate::gallery::Drawer,
    /// The gallery's columns, a rung of `oni_engine::gallery::COLUMN_STEPS`.
    pub columns: usize,
    /// The mode a press on the photo serves.
    pub armed: Option<&'static str>,
    /// Counts the changes, so a write waits `WRITE_DELAY` past the last.
    pub changes: u64,
    /// The armed mode's gesture so far: each point on the window and in fractions of the frame shown.
    pub stroke: Vec<(Point<Pixels>, (f64, f64))>,
    /// A stroke under way, from its press to its release.
    pub painting: bool,
    /// Where the pointer last was over the canvas, for the brush drawn under it.
    pub pointer: Option<Point<Pixels>>,
    /// The frame a hand holds on the canvas.
    pub held: Option<crate::editor::tools::crop::Held>,
    /// The gallery's selection, the photo at `index` always in it.
    pub selected: std::collections::BTreeSet<usize>,
    pub popup: Option<crate::app::popup::Popup>,
    /// The tile a plain press left in a wider selection, narrowed to it on a release with no drag.
    pub kept_press: Option<usize>,
    /// The gesture moving or renaming files off the interface thread, which every other gesture on the disk waits for.
    pub disk_busy: Option<String>,
    /// The support folder, where the export settings and the ledger of earlier exports live.
    pub support: std::path::PathBuf,
    /// An export under way, its Stop raised between files, and the engine apart from the canvas's that writes them.
    pub exporting: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// The photos the export under way has written, and how many it writes.
    pub exported: (usize, usize),
    /// Each photo's medal, as the tiles wear it, and the medal the gallery keeps, none for every photo.
    pub medals: std::collections::HashMap<String, oni_settings::Medal>,
    pub filter: oni_engine::library::Filter,
    /// Each photo's gear as the library reads it, which the filter's bodies and lenses come from.
    pub gear: std::collections::HashMap<String, oni_library::Entry>,
    pub export_sheet: crate::export::sheet::Sheet,
    pub wrapped: crate::wrapped::Wrapped,
    pub welcome: Option<crate::welcome::Welcome>,
    pub shelf: crate::presets::shelf::Shelf,
    pub finder: crate::editor::tools::dedust::auto::Finder,
    pub apart: std::sync::Arc<std::sync::OnceLock<oni_engine::render::Shared>>,
    pub updates: crate::app::updating::Updates,
    pub report: crate::app::reporting::Report,
    pub projects: crate::projects::Projects,
    /// The library's places the launch could not bring from the former app, never written this run.
    pub places_due: bool,
    pub migrating: crate::app::migrating::Migrating,
    /// The title of the question the last close asked, for the state a check reads.
    pub close_asked: Option<String>,
    pub converting: crate::library::converting::Converting,
    pub kit: crate::kit::Kit,
}

impl Studio {
    /// A sheet holds the keys while it is open, Escape closing it.
    pub fn sheet_up(&self) -> bool {
        let (settings, export, presets) = (self.settings_open, self.export_sheet.open, self.shelf.editor.is_some());
        settings || export || presets || self.kit.picking || crate::help::diagnostic::shown() || self.report_open() || self.popup.is_some()
    }

    pub fn path(&self) -> &str {
        &self.paths[self.index]
    }

    pub fn settings(&self) -> &PipelineSettings {
        self.store.settings()
    }

    /// The photo as it stands, offered to the canvas while the editor shows.
    pub fn offer(&self) {
        if !self.editing {
            return;
        }
        if self.together() {
            return self.ask_sheet();
        }
        // A frame's mode shows the photo whole under the frame it moves.
        let mut settings = self.previewed();
        if self.armed_mode().is_some_and(|m| m.hand() == oni_params::Hand::Frame) {
            settings.geometry = settings.geometry.without_crop();
        }
        let reference = self.compared(&settings);
        self.renderer.offer(Job { path: self.path().to_string(), settings, size: self.size.get().0, viewport: self.viewport, reference, levels: self.levels_wanted(), loupe: self.loupe_wanted() });
    }

    pub fn command(&mut self, c: Command, cx: &mut Context<Self>) {
        // A medal moves only through the history: a slider's step leaves it, and the sidecar unread.
        let history = matches!(c, Command::Undo | Command::Redo);
        let applied = self.store.apply(c);
        if history {
            self.medal_reread();
        }
        if !applied.changed.is_empty() {
            self.offer();
            self.write_at_rest(cx);
            if !self.editing {
                self.relist();
            }
        }
        cx.notify();
    }

    /// The open photo's sidecar written once the hand has rested `WRITE_DELAY`, a hand still on a slider putting it off until its release.
    pub fn write_at_rest(&mut self, cx: &mut Context<Self>) {
        self.changes += 1;
        let due = self.changes;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(oni_settings::sidecar::WRITE_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.changes == due && this.drag.is_none() {
                    this.flush(cx);
                    this.balance_at_rest();
                }
            });
        })
        .detach();
    }

    /// The open photo's sidecar written now where the disk differs, a refusal told.
    pub fn flush(&mut self, cx: &mut Context<Self>) {
        let failure = self.store.flush();
        self.journal_settled();
        if let Some(failure) = failure {
            self.notice = Some(reader::said(&failure));
            cx.notify();
        }
    }

    /// The photo `by` places along the roll, the open one's step recorded and its sidecar written first.
    pub fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = self.shown_from(self.index, by).unwrap_or(self.index);
        if next == self.index {
            return;
        }
        if self.writes_said() {
            return cx.notify();
        }
        self.index = next;
        self.reading = None;
        if self.unprepared.contains(&next) {
            // A photo whose roll waits on a Prepare opens nothing: the gallery comes back on it, its column on the film
            // saying what to do, so no notice says it twice.
            return self.back(cx);
        }
        self.viewport.next_photo(oni_engine::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed));
        self.open(cx);
    }

    /// The photo at `index` opened, each automation laying what it lays as a photo opens on what is kept for it, those
    /// waiting on a reading read off the interface thread and laid as they land.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.leave_together();
        self.photo_folds.clear();
        self.chosen.clear();
        self.lay_split(None, cx);
        let path = self.path().to_string();
        let mut waiting = Vec::new();
        let opened = self.store.open_adjusted(&path, |s| {
            for a in oni_params::automations() {
                match a.opening(&Reader, &path, s) {
                    Opening::Lays(next) => *s = next,
                    Opening::Reads => waiting.push(a),
                    Opening::Stays => {}
                }
            }
        });
        self.notice = opened.as_ref().err().map(|e| reader::said(&e.to_string()));
        if opened.is_ok() {
            self.journal_opened();
        }
        self.arm_for_tab();
        self.opening_shown(cx);
        self.read_scope();
        self.balance_ahead();
        for a in waiting {
            self.read_for_opening(a, cx);
        }
        self.offer();
        cx.notify();
    }

    /// An automation pressed: the photo read off the interface thread, what it found laid unless another photo opened since.
    pub fn automate(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        if self.reading.is_some() || !a.serves(self.settings()) {
            return;
        }
        if a.id().starts_with("balance.") {
            self.journal_note(oni_library::journal::Kind::Balanced, None, 0, 0);
        }
        // A reading kept for the photo as it reads now lays within the press.
        if let Some(found) = a.read(&reader::Held, self.path(), self.settings()) {
            let next = a.lay(&found, self.settings());
            return self.command(Command::Write(Box::new(next)), cx);
        }
        self.reading = Some(a.id());
        cx.notify();
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("automation".into())
            .spawn(move || {
                let _ = tx.send(a.read(&Reader, &path, &s));
            })
            .expect("automation thread");
        let path = self.path().to_string();
        cx.spawn(async move |this, cx| {
            let found = rx.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                match found {
                    Some(f) if this.path() == path => {
                        let next = a.lay(&f, this.settings());
                        this.command(Command::Write(Box::new(next)), cx);
                    }
                    Some(_) => cx.notify(),
                    None => {
                        this.notice = Some(oni_i18n::tr("Nothing changed.").to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        match (k.key.as_str(), k.modifiers.platform, k.modifiers.shift, self.editing) {
            // A field typed in keeps its keys.
            _ if crate::ds::text_field::typing(window) => {}
            // The sheet holds the keys while it is open, Escape closing it.
            (key, false, _, _) if self.sheet_up() => drop((key == "escape").then(|| self.close_sheets(cx))),
            (key, false, _, _) if self.wrapped.shown || self.welcome.is_some() => self.overlay_key(key, window, cx),
            // A notice takes Escape before the view under it, as a sheet does.
            ("escape", false, _, _) if self.notice.is_some() => {
                self.notice = None;
                cx.notify();
            }
            // Beside a frame an arrow moves it; bare, it walks the photos.
            (arrow @ ("left" | "right" | "up" | "down"), false, shift, true) => {
                let alt = k.modifiers.alt;
                if !self.nudge_frame(arrow, shift, alt, cx) && !shift && !alt {
                    self.walk(if matches!(arrow, "left" | "up") { -1 } else { 1 }, cx);
                }
            }
            // Space fits the photo to the window, once while held; De-dust keeps it for its brush.
            ("space", false, false, true) if !e.is_held && self.tab != Tab::Dedust => self.zoom_fit(cx),
            ("escape", false, _, true) => {
                if self.split.is_some() {
                    self.toggle_compare(cx);
                } else if !self.cancel_frame(cx) && !self.disarm(cx) {
                    self.back(cx);
                }
            }
            ("enter", false, _, false) => self.edit(cx),
            // Return is a tool's Done, as Escape is its Cancel.
            ("enter", false, _, true) if self.tab.is_tool() => self.leave_tool(false, cx),
            (n, false, false, _) if crate::gallery::medals::of_key(n).is_some() => self.lay_medal(crate::gallery::medals::of_key(n).unwrap_or_default(), cx),
            ("]", false, _, true) => self.resize_brush(BRUSH_STEP, cx),
            ("[", false, _, true) => self.resize_brush(-BRUSH_STEP, cx),
            ("left" | "right" | "up" | "down", false, shift, false) if self.prepare.placing.is_some() => drop(self.window_key(&k.key, shift, k.modifiers.alt, cx)),
            ("left" | "right" | "up" | "down", false, shift, false) => self.select_by(&k.key, shift, cx),
            ("escape", false, _, false) if self.prepare.asked && self.unprepared.is_empty() => {
                self.prepare.asked = false;
                cx.notify();
            }
            _ => {}
        }
    }

    pub fn tab_to(&mut self, tab: Tab, cx: &mut Context<Self>) {
        // A tool works on one frame: frames together open none, their crops and specks each their own.
        if tab.is_tool() && self.together() { return }
        if tab.is_tool() && !self.tab.is_tool() {
            self.tool_entry = self.editing.then(|| (self.tab, self.index, self.settings().clone()));
        }
        if crate::editor::balance_ahead::read_on_leaving(self.tab) && tab != self.tab {
            self.balance_ahead();
        }
        self.tab = tab;
        self.listing = None;
        self.arm_for_tab();
        self.offer();
        cx.notify();
    }

    /// A block's title pressed: it folds or opens, kept under the app's own key for every launch.
    pub fn fold(&mut self, block: &'static str, cx: &mut Context<Self>) {
        if oni_params::mode::all().iter().any(|m| m.block() == block && m.folds(self.settings()).is_some()) {
            let folded = !self.block_folded(block);
            self.photo_folds.insert(block, folded);
            return cx.notify();
        }
        let folded = !self.folded.remove(block) && self.folded.insert(block);
        if !folded && self.levels_wanted() {
            self.offer();
        }
        let value = if folded { "folded" } else { "open" };
        let key = format!("{}{block}", oni_engine::folds::PREFIX);
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(&key, value.into());
        cx.notify();
    }
}

pub fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

