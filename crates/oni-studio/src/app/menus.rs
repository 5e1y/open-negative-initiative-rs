//! The menu bar: each item a gesture the studio already has, its shortcut bound to the same action so
//! the key and the item take one path; a key with no modifier (a medal, the brush) stays the window's own.

use crate::editor::disc::BRUSH_STEP;
use crate::studio::Studio;
use gpui::{App, Context, Div, InteractiveElement, KeyBinding, Menu, MenuItem, actions};
use gpui::prelude::FluentBuilder as _;
use oni_core::Command;
use oni_core::preset_parameters as carries;
use oni_i18n::{tr, trn};
use oni_params::Tab;

mod scripted;
pub use scripted::{choose, click_on, drag, drag_between, drag_on, hover_on, press, stroke};

actions!(
    studio,
    [
        Quit, Hide, OpenFolder, Refresh, Reveal, Export, TogglePanel, Mirror, PasteToRoll, Undo, Redo, ResetSettings, ZoomOut, ZoomIn, ZoomToFit, Crop, BiggerBrush, SmallerBrush, NoMedal, Gold,
        Silver, Bronze, Filter, PrepareRoll, ResetRoll, NewRoll, Ungroup, Remove, Restore, ToggleTrash, OpenSettings, CopySettings, PasteSettings, SelectAll, Compare, History, Welcome,
        SavePreset, EditPresets, ImportPresets, PastePresetCode, ShowPresetsFolder, Manual, DiagnosticLog, Year, Stripes, CheckUpdates, ReportProblem, ToggleSound,
        NewProject, RemoveFromProject, DeleteProject, ToggleLibrary, Dedust, Mode, WhatsNewAgain
    ]
);

/// Photo > Add to Project's line for the project at `at` in the file's order.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = studio, no_json)]
pub struct AddToProject {
    pub at: usize,
}

/// Settings' line laying the preset at `at` in the shelf's order on the targets.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = studio, no_json)]
pub struct ApplyPreset {
    pub at: usize,
}

/// Settings > Delete a Preset's line: Edit Presets opened on it, asking first.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = studio, no_json)]
pub struct DeletePreset {
    pub at: usize,
}

fn item(title: impl ToString, action: impl gpui::Action) -> MenuItem {
    MenuItem::action(title.to_string(), action)
}

fn menu(title: impl ToString, items: Vec<MenuItem>) -> Menu {
    Menu { name: title.to_string().into(), items, disabled: false }
}

/// What the menus' titles name, laid again whenever it moves.
#[derive(Clone, Default, PartialEq)]
pub struct Titles {
    filter: oni_engine::library::Filter,
    editing: bool,
    undo: Option<String>,
    redo: Option<String>,
    mirrored: bool,
    panel_hidden: bool,
    library_hidden: bool,
    dedusting: bool,
    /// The photos a gesture reaches: the open one, or the gallery's selection.
    count: usize,
    trash_open: bool,
    comparing: bool,
    history: bool,
    stripes: bool,
    muted: bool,
    projects: Vec<String>,
    /// Each preset's line, its name and what it carries, then its name alone; the title the list stands under.
    presets: Vec<(String, String)>,
    apply: String,
}

/// The menus and their shortcuts, laid once the app runs.
pub fn install(cx: &mut App) {
    lay(cx, &Titles::default());
    cx.on_action(|_: &Quit, cx| crate::app::quitting::asked(cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-o", OpenFolder, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("cmd-e", Export, None),
        KeyBinding::new("cmd-z", Undo, None),
        KeyBinding::new("cmd-shift-z", Redo, None),
        KeyBinding::new("cmd-shift-r", ResetSettings, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd-0", ZoomToFit, None),
        KeyBinding::new("cmd-k", Crop, None),
        KeyBinding::new("cmd-l", Filter, None),
        KeyBinding::new("cmd-c", CopySettings, None),
        KeyBinding::new("cmd-v", PasteSettings, None),
        KeyBinding::new("cmd-alt-v", PasteToRoll, None),
        KeyBinding::new("cmd-alt-]", TogglePanel, None),
        KeyBinding::new("cmd-alt-[", ToggleLibrary, None),
        KeyBinding::new("cmd-shift-m", Mirror, None),
        KeyBinding::new("cmd-shift-g", NewRoll, None),
        KeyBinding::new("cmd-alt-shift-g", Ungroup, None),
        KeyBinding::new("cmd-backspace", Remove, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-shift-backspace", Restore, None),
        KeyBinding::new("cmd-a", SelectAll, None),
        // The keys the settings were copied and pasted with before ⌘C and ⌘V still are.
        KeyBinding::new("cmd-shift-c", CopySettings, None),
        KeyBinding::new("cmd-shift-v", PasteSettings, None),
        KeyBinding::new("cmd-?", Manual, None),
        KeyBinding::new("cmd-shift-y", Stripes, None),
    ]);
}

/// The menus laid again, each title naming what its item does now.
pub fn lay(cx: &App, t: &Titles) {
    let filtered = if t.filter.cuts() { tr!("Filter: {medal}", medal = crate::gallery::filter::face(&t.filter)) } else { tr("Filter: All Photos").to_string() };
    let undo = t.undo.as_ref().map_or(tr("Undo").to_string(), |l| tr!("Undo {action}", action = l));
    let redo = t.redo.as_ref().map_or(tr("Redo").to_string(), |l| tr!("Redo {action}", action = l));
    let (smaller, larger) = if t.editing { (tr("Zoom Out"), tr("Zoom In")) } else { (tr("Smaller Thumbnails"), tr("Larger Thumbnails")) };
    let panel = if t.panel_hidden { tr("Show the Panel") } else { tr("Hide the Panel") };
    let library = if t.library_hidden { tr("Show the Library") } else { tr("Hide the Library") };
    let correcting = if t.dedusting { tr("Done Correcting") } else { tr("Remove Dust & Scratches") };
    let mirror = if t.mirrored { tr("Unmirror") } else { tr("Mirror Horizontally") };
    let n = t.count;
    let roll = if n > 1 { tr!("Move {count} Photos into a New Roll…", count = n) } else { tr("Move into a New Roll…").to_string() };
    let paste = if n > 1 { tr!("Paste Settings to {count} Photos", count = n) } else { tr("Paste Settings").to_string() };
    let ungroup = if n > 1 { tr!("Ungroup {count} Photos", count = n) } else { tr("Ungroup").to_string() };
    let project = if n > 1 { tr!("New Project from {count} Photos", count = n) } else { tr("New Project from This Photo").to_string() };
    let export = if n > 1 { trn("Export Photo…", "Export {n} Photos…", n as u64) } else { tr("Export…").to_string() };
    let mode = if t.editing { tr("Gallery") } else { tr("Editor") };
    let remove = if n > 1 { tr!("Move {count} Photos to ONI Trash", count = n) } else { tr("Move to ONI Trash").to_string() };
    let restore = if n > 1 && t.trash_open { tr!("Restore {count} Photos", count = n) } else { tr("Restore").to_string() };
    let history = if t.history { tr("Hide the History") } else { tr("Show the History") };
    let compare = if t.comparing { tr("Close Comparison") } else { tr("Compare Before/After") };
    let stripes = if t.stripes { tr("Hide What This Screen Cannot Show") } else { tr("Show What This Screen Cannot Show") };
    let trash = if t.trash_open { tr("Close the ONI Trash") } else { tr("Open the ONI Trash") };
    let sound = if t.muted { tr("Unmute Key Clicks") } else { tr("Mute Key Clicks") };
    let sep = MenuItem::separator;
    cx.set_menus([
        Menu { name: oni_i18n::marked("ONI").into(), items: vec![item(tr("Settings…"), OpenSettings), sep(), item(tr("Hide ONI"), Hide), sep(), item(tr("Quit ONI"), Quit)], disabled: false },
        menu(tr("File"), vec![
            item(tr("Open Folder…"), OpenFolder),
            item(project, NewProject),
            sep(),
            item(mode, Mode),
            item(export, Export),
            sep(),
            item(tr("Refresh"), Refresh),
            item(tr("Show the Selected Photo"), Reveal),
            sep(),
            item(remove, Remove),
            item(restore, Restore),
            sep(),
            MenuItem::submenu(menu(tr("Add to Project"), t.projects.iter().enumerate().map(|(at, name)| item(name, AddToProject { at })).collect())),
            item(tr("Remove from Project"), RemoveFromProject),
            item(tr("Delete Project"), DeleteProject),
        ]),
        menu(tr("Edit"), vec![item(undo, Undo), item(redo, Redo), sep(), item(tr("Select All"), SelectAll), sep(), item(tr("Reset Settings"), ResetSettings)]),
        menu(tr("View"), vec![
            item(smaller, ZoomOut),
            item(larger, ZoomIn),
            item(tr("Zoom to Fit"), ZoomToFit),
            sep(),
            item(compare, Compare),
            item(history, History),
            item(library, ToggleLibrary),
            item(panel, TogglePanel),
            item(trash, ToggleTrash),
            item(tr("Crop and Straighten"), Crop),
            item(correcting, Dedust),
            item(tr("Bigger Brush"), BiggerBrush),
            item(tr("Smaller Brush"), SmallerBrush),
            item(mirror, Mirror),
            sep(),
            item(sound, ToggleSound),
            item(stripes, Stripes),
        ]),
        menu(tr("Labels"), vec![item(tr("None"), NoMedal), item(tr("Gold"), Gold), item(tr("Silver"), Silver), item(tr("Bronze"), Bronze), sep(), MenuItem::action(filtered, Filter)]),
        menu(tr("Rolls"), vec![item(roll, NewRoll), item(ungroup, Ungroup), sep(), item(tr("Prepare the Roll…"), PrepareRoll), item(tr("Reset the Roll…"), ResetRoll)]),
        menu(tr("Settings"), [item(tr("Copy Settings…"), CopySettings), item(paste, PasteSettings), item(tr("Paste to Roll"), PasteToRoll), sep()].into_iter()
            .chain([
                item(tr("Save as Preset…"), SavePreset),
                item(tr("Edit Presets…"), EditPresets),
                item(tr("Import Presets…"), ImportPresets),
                item(tr("Paste Preset Code"), PastePresetCode),
                item(tr("Show Presets Folder"), ShowPresetsFolder),
                sep(),
            ])
            .chain(presets(t))
            .collect()),
        menu(tr("Help"), vec![
            item(tr("Check for Updates…"), CheckUpdates),
            sep(),
            item(tr("ONI Manual"), Manual),
            item(tr("Show Diagnostic Log"), DiagnosticLog),
            item(tr("What's New in ONI {}").replace("{}", oni_engine::welcome::release(oni_engine::welcome::EDITION)), Welcome),
            item(tr("Show What's New Again"), WhatsNewAgain),
            item(tr("Report a Bug / Give Feedback…"), ReportProblem),
            item(tr("Show My Year on Film"), Year),
        ]),
    ]);
}

/// Settings' presets: the title they stand under, a line each laying it, then Delete a Preset's own list; none, a line
/// saying so.
fn presets(t: &Titles) -> Vec<MenuItem> {
    if t.presets.is_empty() {
        return vec![item(tr("No Presets"), gpui::NoAction).disabled(true)];
    }
    let lines = t.presets.iter().enumerate().map(|(at, (line, _))| item(line, ApplyPreset { at }));
    let doomed = t.presets.iter().enumerate().map(|(at, (_, name))| item(name, DeletePreset { at })).collect();
    let deleting = [MenuItem::separator(), MenuItem::submenu(menu(tr("Delete a Preset"), doomed))];
    std::iter::once(item(&t.apply, gpui::NoAction).disabled(true)).chain(lines).chain(deleting).collect()
}

impl Studio {
    /// The root's listeners for every menu item the window answers. A sheet covers the window: under it only the sheets'
    /// own keys and the app's answer, so no key or menu item reaches the photos it hides.
    pub fn menu_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        // Zoom Out and Zoom In stand greyed where the editor's zoom has no rung left that way.
        let (_, zoom_out, zoom_in) = if self.editing { self.zoom_reach(cx) } else { (false, true, true) };
        // A question over the window answers its own keys alone: every item stands dark under it.
        if self.ask.is_some() {
            return root;
        }
        let root = root
            .on_action(cx.listener(|this, _: &Export, _w, cx| this.export_act(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _w, cx| this.toggle_settings(cx)))
            .on_action(cx.listener(|_this, _: &Manual, window, cx| crate::help::manual::open(oni_engine::manual::home(), window, cx)))
            .on_action(cx.listener(|this, _: &DiagnosticLog, _w, cx| this.show_log(cx)))
            .on_action(cx.listener(|this, _: &CheckUpdates, window, cx| this.check_for_updates(true, window, cx)))
            .on_action(cx.listener(|this, _: &ReportProblem, window, cx| this.open_report(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSound, _w, cx| this.toggle_sound(cx)));
        if self.sheet_up() {
            return root;
        }
        // An item stands greyed where its gesture cannot act: on nothing picked, beside no photo, or off a roll.
        let n = if self.editing { 1 } else { self.selected.len() };
        let (editing, gallery, roll) = (self.editing, !self.editing, self.on_a_roll());
        let single = editing && !self.together();
        let painting = editing && self.editor.tab == Tab::Dedust;
        let medal = |key: &'static str| move |this: &mut Studio, cx: &mut Context<Studio>| this.lay_medal(crate::gallery::medals::of_key(key).unwrap_or_default(), cx);
        let (none, gold, silver, bronze) = (medal("0"), medal("1"), medal("2"), medal("3"));
        root.on_action(cx.listener(|this, _: &OpenFolder, window, cx| this.ask_folder(window, cx)))
            .on_action(cx.listener(|this, _: &Refresh, _w, cx| this.refresh(cx)))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &Reveal, _w, _cx| this.reveal_selected())))
            .when(editing || !self.paths.is_empty(), |d| d.on_action(cx.listener(|this, _: &Mode, _w, cx| if this.editing { this.back(cx) } else { this.edit(cx) })))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &Compare, _w, cx| this.toggle_compare(cx))))
            .on_action(cx.listener(|this, _: &History, _w, cx| this.toggle_history(cx)))
            .on_action(cx.listener(|this, _: &Welcome, _w, cx| this.open_welcome(true, cx)))
            .on_action(cx.listener(|this, _: &WhatsNewAgain, _w, cx| this.whats_new_again(cx)))
            .when(n > 0 && !self.gallery.trash_open, |d| d.on_action(cx.listener(|this, _: &NewProject, window, cx| this.new_project_named(false, window, cx))))
            .on_action(cx.listener(|this, a: &AddToProject, _w, cx| this.add_to_project(a.at, cx)))
            .on_action(cx.listener(|this, _: &RemoveFromProject, _w, cx| this.remove_from_project(cx)))
            .on_action(cx.listener(|this, _: &DeleteProject, _w, cx| this.ask_delete_project(cx)))
            .on_action(cx.listener(|this, _: &Stripes, _w, cx| this.toggle_stripes(cx)))
            .when(!self.wrapped.shown, |d| d.on_action(cx.listener(|this, _: &Year, _w, cx| this.show_wrapped(cx))))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &TogglePanel, _w, cx| this.toggle_panel(cx))))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &ToggleLibrary, _w, cx| {
                this.editor.library_hidden = !this.editor.library_hidden;
                cx.notify();
            })))
            .when(single || painting, |d| d.on_action(cx.listener(|this, _: &Dedust, _w, cx| match this.editor.tab == Tab::Dedust {
                true => this.leave_tool(false, cx),
                false => this.tab_to(Tab::Dedust, cx),
            })))
            .when(single, |d| d.on_action(cx.listener(|this, _: &Mirror, _w, cx| this.mirror(cx))))
            .when(editing && roll, |d| d.on_action(cx.listener(|this, _: &PasteToRoll, window, cx| this.paste_to_roll(window, cx))))
            .on_action(cx.listener(|this, _: &Undo, _w, cx| this.history_step(true, cx)))
            .on_action(cx.listener(|this, _: &Redo, _w, cx| this.history_step(false, cx)))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &ResetSettings, _w, cx| this.reset_targets(cx))))
            .when(zoom_out, |d| d.on_action(cx.listener(|this, _: &ZoomOut, _w, cx| this.zoom_step(-1, cx))))
            .when(zoom_in, |d| d.on_action(cx.listener(|this, _: &ZoomIn, _w, cx| this.zoom_step(1, cx))))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &ZoomToFit, _w, cx| this.zoom_fit(cx))))
            .when(single, |d| d.on_action(cx.listener(|this, _: &Crop, _w, cx| this.tab_to(Tab::Crop, cx))))
            .when(painting, |d| d.on_action(cx.listener(|this, _: &BiggerBrush, _w, cx| this.resize_brush(BRUSH_STEP, cx))))
            .when(painting, |d| d.on_action(cx.listener(|this, _: &SmallerBrush, _w, cx| this.resize_brush(-BRUSH_STEP, cx))))
            .when(n > 0, |d| {
                d.on_action(cx.listener(move |this, _: &NoMedal, _w, cx| none(this, cx)))
                    .on_action(cx.listener(move |this, _: &Gold, _w, cx| gold(this, cx)))
                    .on_action(cx.listener(move |this, _: &Silver, _w, cx| silver(this, cx)))
                    .on_action(cx.listener(move |this, _: &Bronze, _w, cx| bronze(this, cx)))
            })
            .when(gallery, |d| d.on_action(cx.listener(|this, _: &Filter, _w, cx| this.cycle_filter(cx))))
            .when(roll, |d| d.on_action(cx.listener(|this, _: &PrepareRoll, _w, cx| this.ask_prepare(cx))))
            .when(gallery && roll, |d| d.on_action(cx.listener(|this, _: &ResetRoll, window, cx| this.ask_reset_roll(window, cx))))
            .when(gallery && roll && n > 0, |d| d.on_action(cx.listener(|this, _: &NewRoll, window, cx| this.ask_new_roll(window, cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &Ungroup, _w, cx| this.ungroup(cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &Remove, _w, cx| this.move_to_trash(cx))))
            .when(gallery && self.gallery.trash_open && n > 0, |d| d.on_action(cx.listener(|this, _: &Restore, _w, cx| this.restore(cx))))
            .on_action(cx.listener(|this, _: &ToggleTrash, _w, cx| this.toggle_trash(cx)))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &SavePreset, _w, cx| this.save_preset(cx))))
            .when(!self.shelf.held.is_empty(), |d| d.on_action(cx.listener(|this, _: &EditPresets, _w, cx| this.open_presets_editor(cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, a: &ApplyPreset, _w, cx| this.apply_preset(a.at, cx))))
            .on_action(cx.listener(|this, a: &DeletePreset, _w, cx| this.ask_deleting_preset(a.at, cx)))
            .on_action(cx.listener(|this, _: &ImportPresets, _w, cx| this.import_presets(cx)))
            .on_action(cx.listener(|this, _: &PastePresetCode, _w, cx| this.paste_preset_code(cx)))
            .on_action(cx.listener(|this, _: &ShowPresetsFolder, _w, _cx| this.show_presets_folder()))
            .when(editing || n == 1, |d| d.on_action(cx.listener(|this, _: &CopySettings, _w, cx| this.copy_settings(cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &PasteSettings, window, cx| this.paste_settings(window, cx))))
            .on_action(cx.listener(|this, _: &SelectAll, _w, cx| if this.editing { this.show_sheet(cx) } else { this.select_all(cx) }))
    }

    /// Delete a Preset's line: Edit Presets opened on that preset, its question asked before anything goes.
    fn ask_deleting_preset(&mut self, at: usize, cx: &mut Context<Self>) {
        self.open_presets_editor(cx);
        if let Some(e) = self.shelf.editor.as_mut().filter(|_| at < self.shelf.held.len()) {
            (e.selected, e.asking) = (Some(at), true);
        }
        cx.notify();
    }

    /// The titles as the studio stands, laid on the menus when they moved; read at each frame.
    pub fn lay_menus(&mut self, cx: &mut Context<Self>) {
        let open = self.editing.then(|| self.path().to_string());
        let h = self.store.history();
        let name = |step| crate::editor::history::named(step, open.as_deref());
        let (undo, redo) = (h.next_undo().and_then(name), h.next_redo().and_then(name));
        let mirrored = self.editing && self.settings().geometry.mirrored;
        let count = if self.editing { 1 } else { self.selected.len() };
        let only = if self.editing { Some(self.path()) } else { self.selected.first().map(|&i| self.paths[i].as_str()) };
        let apply = match (count, only) {
            (0, _) => tr("Apply").to_string(),
            (1, Some(only)) => tr!("Apply to “{name}”", name = std::path::Path::new(only).file_stem().map_or(only.into(), |s| s.to_string_lossy())),
            _ => tr!("Apply to {count} Photos", count = count),
        };
        let presets = self.shelf.held.iter().map(|p| (format!("{} · {}", p.name, carries::label(&p.parameters)), p.name.clone())).collect();
        let (panel_hidden, trash_open) = (self.editor.panel.hidden, self.gallery.trash_open);
        let comparing = self.editor.split.is_some();
        let t = Titles { filter: self.gallery.filter.clone(), editing: self.editing, undo, redo, mirrored, panel_hidden, count, trash_open, comparing, history: self.editor.history.shown,
            stripes: crate::editor::stripes::on(), muted: crate::app::clicks::muted(), projects: self.project_names(), library_hidden: self.editor.library_hidden, presets, apply,
            dedusting: self.editing && self.editor.tab == Tab::Dedust };
        if self.menus_laid.as_ref() != Some(&t) {
            lay(cx, &t);
            self.menus_laid = Some(t);
        }
    }

    fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        self.editor.panel.hidden = !self.editor.panel.hidden;
        cx.notify();
    }

    /// Mirror Horizontally and Unmirror, the crop's own key: frames together take none, as they open no crop.
    fn mirror(&mut self, cx: &mut Context<Self>) {
        if self.editing && !self.together() {
            self.choose_crop(crate::editor::tools::crop::choices::Choice::Mirror, cx);
        }
    }

    /// ⌘Z and ⇧⌘Z: the open photo's step in the editor, the gallery's in the gallery.
    pub(crate) fn history_step(&mut self, undo: bool, cx: &mut Context<Self>) {
        if let Some(running) = self.disk_busy.clone() {
            self.notice.set(Some(oni_i18n::tr!("“{gesture}” is still under way: try again once it is done.", gesture = running)));
            return cx.notify();
        }
        match self.editing {
            true => {
                self.command(if undo { Command::Undo } else { Command::Redo }, cx);
                self.regrouped_back(undo, cx);
                self.walk_handed(cx);
            }
            false => self.gallery_step(undo, cx),
        }
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        self.select_bands(cx);
    }

    /// Prepare the Roll…: the gallery's column on the film step, for the roll the selection or the open photo brings.
    pub fn ask_prepare(&mut self, cx: &mut Context<Self>) {
        self.back(cx);
        self.prepare.asked = true;
        self.read_others(cx);
        cx.notify();
    }
}
