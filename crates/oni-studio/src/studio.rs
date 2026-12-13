//! The editor: the open photo's store and history, its canvas, the panel laid from the parameters' registry, and the keys that walk them.

use crate::editor::canvas::{CanvasView, Job, Renderer};
use crate::editor::reader::{self, Reader};
use gpui::{Context, Entity, FocusHandle, KeyDownEvent, Window};
use oni_core::{Command, EditorStore};
use oni_params::{Automation, Opening, Prefs, Tab};
use oni_settings::PipelineSettings;
use std::cell::Cell;
use std::rc::Rc;

pub struct Studio {
    pub store: EditorStore,
    pub paths: Vec<String>,
    pub index: usize,
    pub renderer: Renderer,
    pub canvas: Entity<CanvasView>,
    pub size: Rc<Cell<((u32, u32), f32)>>,
    pub focus: FocusHandle,
    /// The choice whose list is open.
    pub listing: Option<&'static str>,
    pub notice: crate::ds::notice::Told,
    /// The roll's Prepare, and the photos waiting on one.
    pub prepare: crate::prepare::Prepare,
    pub roll: Option<crate::editor::panel::prepared_roll::Scope>,
    pub settings_sheet: crate::app::settings::Sheet,
    pub menus_laid: Option<crate::app::menus::Titles>,
    /// The choices Settings holds that a parameter's showing reads.
    pub prefs: Prefs,
    /// Whether the editor shows, else the gallery.
    pub editing: bool,
    /// Counts the changes, so a write waits `WRITE_DELAY` past the last.
    pub changes: u64,
    /// The gallery's selection, the photo at `index` always in it.
    pub selected: std::collections::BTreeSet<usize>,
    pub popup: Option<crate::app::popup::Popup>,
    /// The photos a tree row's menu acts on in the editor, the open photo left as it is: the targets while its line runs.
    pub scope: Option<Vec<String>>,
    /// The gesture moving or renaming files off the interface thread, which every other gesture on the disk waits for.
    pub disk_busy: Option<String>,
    /// What waits for the disk gesture under way to land, each run in turn once it has.
    pub after_disk: crate::library::disk_gate::AfterDisk,
    /// The support folder, where the export settings and the ledger of earlier exports live.
    pub support: std::path::PathBuf,
    pub export: crate::export::Export,
    pub wrapped: crate::wrapped::Wrapped,
    pub welcome: Option<crate::welcome::Welcome>,
    pub shelf: crate::presets::shelf::Shelf,
    pub updates: crate::app::updating::Updates,
    pub report: crate::app::reporting::Report,
    pub projects: crate::projects::Projects,
    pub migrating: crate::app::migrating::Migrating,
    /// The title of the question the last close asked, for the state a check reads.
    pub close_asked: Option<String>,
    /// The question standing over the window, over every sheet.
    pub ask: Option<crate::app::asking::Ask>,
    pub converting: crate::library::converting::Converting,
    pub kit: crate::kit::Kit,
    /// The editor's own state: its tab, panel, canvas tools and what the hand holds on them.
    pub editor: crate::editor::Editor,
    /// The gallery's own state: its tiles' drawer, medals, filter and trash.
    pub gallery: crate::gallery::Gallery,
    /// The window's chrome: the lights' room, the bar's widths, the canvas tools' rings and the export's travel.
    pub chrome: crate::app::chrome::Chrome,
    /// What the load bar under the card follows: the opening, the full resolution, the balance run.
    pub loading: crate::app::load_bar::Loading,
}

impl Studio {
    /// A sheet holds the keys while it is open, Escape closing it: those the menus count, the export's and a menu's.
    pub fn sheet_up(&self) -> bool {
        self.sheets_shown() || self.export.sheet.open || self.popup.is_some()
    }

    /// Escape under the sheets: the kept edits kept for now, the new format's sheet read, the DNG's job stopped short of
    /// its choice, else every other sheet closed.
    fn sheet_escaped(&mut self, cx: &mut Context<Self>) {
        match (self.unsaved_named().is_some(), self.migrating.sheet, self.converting_shown()) {
            (true, _, _) => self.unsaved_answered(None, cx),
            (_, true, _) => self.migration_read(cx),
            (_, _, true) => self.dng_escaped(cx),
            _ => self.close_sheets(cx),
        }
    }

    /// The open photo's path; none on a gallery that shows no photo.
    pub fn path(&self) -> &str {
        self.paths.get(self.index).map_or("", String::as_str)
    }

    pub fn settings(&self) -> &PipelineSettings {
        self.store.settings()
    }

    /// The photo as it stands, offered to the canvas while the editor shows.
    pub fn offer(&self) {
        // A resize under way asks its one render once it rests.
        if !self.editing || self.editor.gesture.resizing() {
            return;
        }
        if self.together() {
            return self.renderer.offer(self.sheet_job());
        }
        // Crop shows the photo whole under the frame it moves.
        let mut settings = self.previewed();
        if self.editor.tab == Tab::Crop {
            settings.geometry = settings.geometry.without_crop();
        }
        let reference = self.compared(&settings);
        let (path, size, viewport) = (self.path().to_string(), self.size.get().0, self.editor.viewport);
        let coarse = self.editor.gesture.coarse();
        self.renderer.offer(Job { path, settings, size, viewport, reference, levels: self.levels_wanted(), loupe: self.loupe_wanted(), coarse, sheet: None });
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
        self.note_written();
        self.changes += 1;
        let due = self.changes;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(oni_settings::sidecar::WRITE_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.changes == due && this.editor.panel.drag.is_none() {
                    this.flush(cx);
                    this.redraw_written();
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
            self.say_in_status(reader::said(&failure), cx);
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
        // The photo walked to is all that is picked, as the column's ring and the canvas show.
        self.index = next;
        self.select_alone(next, crate::gallery::Moves::NONE);
        if self.waits_on_prepare(next) {
            // A photo whose roll waits on a Prepare opens nothing: the gallery comes back on it, its column on the film
            // saying what to do, so no notice says it twice.
            return self.back(cx);
        }
        self.editor.viewport.next_photo(oni_engine::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed));
        self.open(cx);
    }

    /// Photo `i` opened by walking to it among the photos shown; none while either is not shown.
    pub fn walk_to(&mut self, i: usize, cx: &mut Context<Self>) {
        let shown = self.shown();
        let at = |k: usize| shown.iter().position(|&j| j == k);
        if let (Some(from), Some(to)) = (at(self.index), at(i)) {
            self.walk(to as isize - from as isize, cx);
        }
    }

    /// The photo at `index` opened, each automation laying what it lays as a photo opens on what is kept for it, those
    /// waiting on a reading read off the interface thread and laid as they land.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.leave_together(cx);
        crate::ds::rail::place_all();
        self.editor.film_base.folded = None;
        self.editor.history.chosen.clear();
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
        // The photo left, written as the store let it go, has its tile drawn again.
        self.redraw_written();
        match &opened {
            Ok(_) => self.journal_opened(),
            Err(e) => self.say_in_status(reader::said(&e.to_string()), cx),
        }
        self.arm_for_tab();
        let around = self.around();
        self.opening_shown(&around, cx);
        self.read_scope();
        self.balance_ahead(&around);
        self.decode_neighbours(&around);
        self.read_for_opening(waiting, cx);
        self.offer();
        cx.notify();
    }

    /// An automation pressed: the photo read off the interface thread, what it found laid unless another photo opened since.
    pub fn automate(&mut self, a: &'static dyn Automation, cx: &mut Context<Self>) {
        if self.editor.reading.is_some() || !a.serves(self.settings()) {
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
        self.editor.reading = Some(a.id());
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
                this.editor.reading = None;
                match found {
                    Some(f) if this.path() == path => {
                        let next = a.lay(&f, this.settings());
                        this.command(Command::Write(Box::new(next)), cx);
                    }
                    Some(_) => cx.notify(),
                    None => {
                        this.say_in_status(oni_i18n::tr("Auto found nothing to read on this photo."), cx);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        // A key the window takes is claimed, so the menu item printing it never acts on it a second time.
        cx.stop_propagation();
        match (k.key.as_str(), k.modifiers.platform, k.modifiers.shift, self.editing) {
            // Tab walks the controls, Shift-Tab back, inside the top sheet while one stands.
            ("tab", false, back, _) if !(k.modifiers.control || k.modifiers.alt || self.wrapped.shown || self.welcome.is_some() || self.popup.is_some()) => {
                crate::ds::keycap::focus::walk(back, &self.focus, window, cx)
            }
            // A question holds every key, a field behind it included.
            _ if self.ask.is_some() => self.ask_key(k, e.is_held, cx),
            // An open help card is the innermost thing Escape closes.
            ("escape", false, _, _) if crate::help::card::open_subject().is_some() => crate::help::card::close(window),
            // A field typed in keeps its keys.
            _ if crate::ds::text_field::typing(window) => cx.propagate(),
            // The colour-space chooser closes on Escape wherever the keyboard lies, as a popover does.
            ("escape", false, _, _) if self.export.sheet.chooser.is_some() => self.close_space_chip(window, cx),
            // Save a Preset saves on Return and puts itself away on Escape.
            ("enter", false, _, _) if self.shelf.saving.is_some() => self.confirm_save(window, cx),
            ("escape", false, _, _) if self.shelf.saving.is_some() => self.cancel_save(window, cx),
            // The sheet holds the keys while it is open, Escape closing it.
            (key, false, _, _) if self.sheet_up() => drop((key == "escape").then(|| self.sheet_escaped(cx))),
            // A menu dropped holds the keys its field does not take.
            (key, false, _, _) if self.stock_menu_open() => self.stock_menu_key(key, cx),
            (key, false, _, _) if self.wrapped.shown || self.welcome.is_some() => self.overlay_key(key, window, cx),
            // A notice takes Escape before the view under it, as a sheet does.
            ("escape", false, _, _) if self.notice.is_some() => {
                self.notice.dismiss();
                cx.notify();
            }
            // Beside a frame an arrow moves it; bare, it walks the photos.
            (arrow @ ("left" | "right" | "up" | "down"), false, shift, true) => {
                let alt = k.modifiers.alt;
                if !self.nudge_frame(arrow, shift, alt, cx) && !shift && !alt {
                    self.walk(if matches!(arrow, "left" | "up") { -1 } else { 1 }, cx);
                }
            }
            // Space fits the photo to the window, once while held; in De-dust, held, a press pans past the brush.
            ("space", false, false, true) if self.editor.tab == Tab::Dedust => self.hold_space(true, cx),
            ("space", false, false, true) if !e.is_held => self.zoom_fit(cx),
            ("escape", false, _, true) => {
                if self.editor.split.is_some() {
                    self.toggle_compare(cx);
                } else if !self.cancel_frame(cx) && !self.disarm(cx) {
                    self.back(cx);
                }
            }
            // Return alone opens the tile the keys stand on, once while held.
            ("enter", false, false, false) if !e.is_held && !k.modifiers.alt && !k.modifiers.control => self.open_cursor(cx),
            // Return is a tool's Done, as Escape is its Cancel.
            ("enter", false, _, true) if self.editor.tab.is_tool() => self.leave_tool(false, cx),
            (n, false, false, _) if crate::gallery::medals::of_key(n).is_some() => self.lay_medal(crate::gallery::medals::of_key(n).unwrap_or_default(), cx),
            ("]", false, _, true) => self.resize_brush(crate::editor::disc::BRUSH_STEP, cx),
            ("[", false, _, true) => self.resize_brush(-crate::editor::disc::BRUSH_STEP, cx),
            ("left" | "right" | "up" | "down", false, shift, false) if self.prepare.placing.is_some() => drop(self.window_key(&k.key, shift, k.modifiers.alt, cx)),
            ("left" | "right" | "up" | "down", false, shift, false) => self.select_by(&k.key, shift, cx),
            // On the window step Escape is its Cancel, Stop while the roll measures.
            ("escape", false, _, false) if self.prepare.placing.is_some() => self.roll_cancel(cx),
            ("escape", false, _, false) if self.prepare.asked && self.prepare.unprepared.is_empty() => {
                self.prepare.asked = false;
                cx.notify();
            }
            _ => cx.propagate(),
        }
    }

    pub fn tab_to(&mut self, tab: Tab, cx: &mut Context<Self>) {
        // A tool works on one frame: frames together open none, their crops and specks each their own.
        if tab.is_tool() && self.together() { return }
        if tab.is_tool() && !self.editor.tab.is_tool() {
            self.editor.tool_entry = self.editing.then(|| (self.editor.tab, self.index, self.settings().clone()));
        }
        if crate::editor::balance_ahead::read_on_leaving(self.editor.tab) && tab != self.editor.tab {
            self.balance_ahead(&self.around());
        }
        self.editor.tab = tab;
        self.listing = None;
        self.arm_for_tab();
        if tab == Tab::Crop {
            self.adopt_framing(cx);
        }
        self.offer();
        cx.notify();
    }

    pub fn block_folded(&self, block: &str) -> bool {
        self.editor.panel.folded.contains(block)
    }

    /// A block's title pressed: it folds or opens, kept under the app's own key for every launch.
    pub fn fold(&mut self, block: &'static str, cx: &mut Context<Self>) {
        let folded = !self.editor.panel.folded.remove(block) && self.editor.panel.folded.insert(block);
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

