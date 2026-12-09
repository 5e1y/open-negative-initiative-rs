//! The editor: the open photo's store and history, its canvas, the panel laid from the parameters' registry, and the keys that walk them.

use crate::canvas::{CanvasView, Job, Renderer};
use crate::eyes::{self, Reader};
use crate::geom;
use gpui::{Context, Entity, FocusHandle, KeyDownEvent, MouseDownEvent, Pixels, Point, Window};
use oni_engine::viewport::Viewport;
use oni_core::auto::Modes;
use oni_core::{Command, EditorStore};
use oni_params::{Automation, Opening, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

/// What a bracket key or a brush key moves the brush by, in pixels of the scan, as the app's Bigger Brush does.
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
    pub chosen: Vec<crate::history::Choice>,
    pub folded: HashSet<&'static str>,
    /// The open photo's folds of blocks its state decides, as the hand or a mode's step left them.
    pub photo_folds: std::collections::HashMap<&'static str, bool>,
    /// Each photo's settings as the journal last read them, so a rest notes the rows it moved.
    pub year_last: std::collections::HashMap<String, PipelineSettings>,
    /// The slider a hand holds.
    pub drag: Option<&'static str>,
    /// The choice whose list is open.
    pub listing: Option<&'static str>,
    /// The automation reading the photo, its key shown busy.
    pub reading: Option<&'static str>,
    pub notice: Option<String>,
    /// The photos waiting on a Prepare, by index, and the roll's Prepare.
    pub unprepared: std::collections::BTreeSet<usize>,
    pub prepare: crate::preparing::Prepare,
    pub roll: Option<crate::prepared_roll::Scope>,
    /// The photos of the folder in the ONI Trash, and whether the gallery shows them alone.
    pub trashed: std::collections::BTreeSet<String>,
    pub trash_open: bool,
    pub settings_open: bool,
    pub marking: bool,
    pub panel_hidden: bool,
    pub menus_laid: Option<crate::menus::Titles>,
    /// The choices Settings holds that a parameter's showing reads.
    pub prefs: Prefs,
    /// The part of the photo the canvas shows.
    pub viewport: Viewport,
    /// Where a hand pressed on the canvas last, in window points, while it pans.
    pub grab: Option<Point<Pixels>>,
    pub histogram: Entity<crate::histogram::HistogramView>,
    /// Whether the editor shows, else the gallery.
    pub editing: bool,
    pub tiles: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    /// Edit Together's thread and the frames it drew.
    pub sheet: crate::together::Sheet,
    pub sheet_frames: std::collections::HashMap<String, std::sync::Arc<gpui::RenderImage>>,
    pub sides: crate::navigator::Sides,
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
    pub held: Option<crate::cropping::Held>,
    /// The gallery's selection, the photo at `index` always in it.
    pub selected: std::collections::BTreeSet<usize>,
    /// The support folder, where the export settings and the ledger of earlier exports live.
    pub support: std::path::PathBuf,
    /// An export under way, its Stop raised between files, and the engine apart from the canvas's that writes them.
    pub exporting: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Each photo's medal, as the tiles wear it, and the medal the gallery keeps, none for every photo.
    pub medals: std::collections::HashMap<String, oni_settings::Medal>,
    pub filter: Option<oni_settings::Medal>,
    pub export_sheet: crate::export_sheet::Sheet,
    pub wrapped: crate::wrapped::Wrapped,
    pub welcome: Option<crate::welcome::Welcome>,
    pub shelf: crate::shelf::Shelf,
    pub finder: crate::finding::Finder,
    pub apart: std::sync::Arc<std::sync::OnceLock<oni_engine::render::Shared>>,
}

impl Studio {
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
        self.renderer.offer(Job { path: self.path().to_string(), settings, size: self.size.get().0, viewport: self.viewport, reference });
    }

    pub fn command(&mut self, c: Command, cx: &mut Context<Self>) {
        let applied = self.store.apply(c);
        self.medal_reread();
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
            self.notice = Some(eyes::said(&failure));
            cx.notify();
        }
    }

    /// The photo `by` places along the roll, the open one's step recorded and its sidecar written first.
    pub fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = self.shown_from(self.index, by).unwrap_or(self.index);
        if next == self.index {
            return;
        }
        self.index = next;
        self.reading = None;
        if self.unprepared.contains(&next) {
            // A photo whose roll waits on a Prepare opens nothing: the gallery comes back on it, its column on the film.
            self.back(cx);
            self.notice = Some(oni_i18n::tr("To edit this photograph, prepare the roll first").to_string());
            return;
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
        self.notice = opened.as_ref().err().map(|e| eyes::said(&e.to_string()));
        if opened.is_ok() {
            self.journal_opened();
        }
        self.arm_for_tab();
        self.read_scope();
        for a in waiting {
            self.read_for_opening(a, cx);
        }
        self.offer();
        cx.notify();
    }

    /// `a`'s reading for the photo just opened, laid unrecorded once it lands on the photo still open as it was read.
    fn read_for_opening(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("opening".into())
            .spawn(move || {
                let _ = tx.send(a.read(&Reader, &path, &s).map(|_| (path, s)));
            })
            .expect("opening thread");
        cx.spawn(async move |this, cx| {
            let Ok(Some((path, read_on))) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.path() != path || *this.settings() != read_on {
                    return;
                }
                // What an opening lays is no step; a White point read is only kept, for the rests.
                if let Opening::Lays(next) = a.opening(&Reader, &path, &read_on) {
                    this.store.lay_read_balance(&path, &next);
                    this.offer();
                    this.write_at_rest(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn slider_of(id: &str) -> Option<&'static oni_params::Slider> {
        oni_params::get(id).and_then(|p| p.slider())
    }

    pub fn set(&mut self, id: &str, value: f32, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        if (k.knob.get(self.settings()) - value).abs() > 1e-7 {
            self.command(Command::Set { knob: k.knob, value }, cx);
        }
    }

    /// A press on a track: a double click lays the rest, a single one takes the knob where it lands.
    pub fn press_track(&mut self, id: &'static str, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(p) = oni_params::get(id) else { return };
        if e.click_count >= 2 {
            self.drag = None;
            if let Some(rest) = p.rest(self.settings(), Modes::current()) {
                self.set(id, rest, cx);
            }
            return;
        }
        self.store.hold();
        self.drag = Some(id);
        self.drag_to(e.position.x, cx);
    }

    pub fn drag_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(id) = self.drag else { return };
        let (Some(k), Some(b)) = (Self::slider_of(id), geom::get(&format!("track:{id}"))) else { return };
        let at = ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
        let v = k.at(self.settings(), at);
        self.set(id, v, cx);
    }

    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        self.store.release();
        self.write_at_rest(cx);
        cx.notify();
    }

    /// `−` and `+`: a notch on a notched slider, three steps on the others.
    pub fn nudge(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        let Some(k) = Self::slider_of(id) else { return };
        let s = self.settings();
        let steps = if k.levels(s).is_some() { 1 } else { 3 };
        let mut v = k.knob.get(s);
        for _ in 0..steps {
            v = k.stepped(s, v, up);
        }
        self.set(id, v, cx);
    }

    pub fn choose(&mut self, id: &str, key: Option<&str>, cx: &mut Context<Self>) {
        self.listing = None;
        let Some(c) = oni_params::get(id).and_then(|p| p.choice()) else { return };
        let next = (c.choose)(self.settings(), key);
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// An automation pressed: the photo read off the interface thread, what it found laid unless another photo opened since.
    pub fn automate(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        if self.reading.is_some() || !a.serves(self.settings()) {
            return;
        }
        if a.id().starts_with("balance.") {
            self.journal_note(oni_library::journal::Kind::Balanced, None, 0, 0);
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
            _ if self.typing(window, cx) => {}
            // The sheet holds the keys while it is open, Escape closing it.
            (key, false, _, _) if self.settings_open || self.export_sheet.open || self.shelf.editor.is_some() || crate::diagnostic::shown() => drop((key == "escape").then(|| self.close_sheets(cx))),
            (key, false, _, _) if self.wrapped.shown || self.welcome.is_some() => self.overlay_key(key, cx),
            ("left", false, _, true) => self.walk(-1, cx),
            ("right", false, _, true) => self.walk(1, cx),
            ("escape", false, _, true) => {
                if self.split.is_some() {
                    self.toggle_compare(cx);
                } else if !self.cancel_frame(cx) && !self.disarm(cx) {
                    self.back(cx);
                }
            }
            ("enter", false, _, false) => self.edit(cx),
            (n, false, false, _) if crate::medals::of_key(n).is_some() => self.lay_medal(crate::medals::of_key(n).unwrap_or_default(), cx),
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
        let value = if folded { "folded" } else { "open" };
        let key = format!("{}{block}", oni_app::app::folds::PREFIX);
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(&key, value.into());
        cx.notify();
    }
}

pub fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

