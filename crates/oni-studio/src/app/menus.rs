//! The menu bar: each item a gesture the studio already has, its shortcut bound to the same action so
//! the key and the item take one path; a key with no modifier (a medal, the brush) stays the window's own.

use crate::editor::disc::BRUSH_STEP;
use crate::studio::Studio;
use gpui::{App, AsyncApp, Context, Div, InteractiveElement, KeyBinding, Keystroke, Menu, MenuItem, WeakEntity, actions};
use oni_core::Command;
use oni_i18n::tr;
use oni_params::Tab;

actions!(
    studio,
    [
        Quit, Hide, OpenFolder, Refresh, Reveal, Export, TogglePanel, Mirror, PasteToRoll, Undo, Redo, ResetSettings, ZoomOut, ZoomIn, ZoomToFit, Crop, BiggerBrush, SmallerBrush, NoMedal, Gold,
        Silver, Bronze, Filter, PrepareRoll, ResetRoll, NewRoll, Ungroup, Remove, Restore, ToggleTrash, OpenSettings, CopySettings, PasteSettings, SelectAll, Compare, History, Welcome,
        SavePreset, EditPresets, ImportPresets, PastePresetCode, ShowPresetsFolder, Manual, DiagnosticLog, Year, Stripes, CheckUpdates, ReportProblem, ToggleSound,
        NewProject, RemoveFromProject, DeleteProject, ToggleLibrary, Dedust
    ]
);

/// Photo > Add to Project's line for the project at `at` in the file's order.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = studio, no_json)]
pub struct AddToProject {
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
    pasting: usize,
    trash_open: bool,
    comparing: bool,
    history: bool,
    stripes: bool,
    muted: bool,
    projects: Vec<String>,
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
    let roll = if t.pasting > 1 { tr!("Move {count} Photos into a New Roll…", count = t.pasting) } else { tr("Move into a New Roll…").to_string() };
    let paste = if t.pasting > 1 { tr!("Paste Settings to {count} Photos", count = t.pasting) } else { tr("Paste Settings").to_string() };
    let n = t.pasting;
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
            item(tr("Export…"), Export),
            sep(),
            item(tr("Refresh"), Refresh),
            item(tr("Show the Selected Photo"), Reveal),
            sep(),
            item(remove, Remove),
            item(restore, Restore),
            sep(),
            item(tr("New Project"), NewProject),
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
            item(stripes, Stripes),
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
        ]),
        menu(tr("Labels"), vec![item(tr("None"), NoMedal), item(tr("Gold"), Gold), item(tr("Silver"), Silver), item(tr("Bronze"), Bronze), sep(), MenuItem::action(filtered, Filter)]),
        menu(tr("Rolls"), vec![item(tr("Prepare the Roll…"), PrepareRoll), item(tr("Reset the Roll…"), ResetRoll), item(roll, NewRoll), item(tr("Ungroup"), Ungroup)]),
        menu(tr("Settings"), vec![item(tr("Copy Settings…"), CopySettings), item(paste, PasteSettings), item(tr("Paste to Roll"), PasteToRoll),
            sep(),
            item(tr("Save as Preset…"), SavePreset),
            item(tr("Edit Presets…"), EditPresets),
            item(tr("Import Presets…"), ImportPresets),
            item(tr("Paste Preset Code"), PastePresetCode),
            item(tr("Show Presets Folder"), ShowPresetsFolder),
        ]),
        menu(tr("Help"), vec![
            item(tr("Check for Updates…"), CheckUpdates),
            sep(),
            item(tr("ONI Manual"), Manual),
            item(tr("Show Diagnostic Log"), DiagnosticLog),
            sep(),
            item(tr("Show What's New Again"), Welcome),
            item(tr("Report a Bug / Give Feedback…"), ReportProblem),
            item(tr("Show My Year on Film"), Year),
        ]),
    ]);
}

impl Studio {
    /// The root's listeners for every menu item the window answers. A sheet covers the window: under it only the sheets'
    /// own keys and the app's answer, so no key or menu item reaches the photos it hides.
    pub fn menu_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let root = root
            .on_action(cx.listener(|this, _: &Export, _w, cx| this.toggle_export_sheet(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _w, cx| this.toggle_settings(cx)))
            .on_action(cx.listener(|_this, _: &Manual, _w, _cx| oni_engine::system::open_url(&oni_engine::manual::home())))
            .on_action(cx.listener(|this, _: &DiagnosticLog, _w, cx| this.show_log(cx)))
            .on_action(cx.listener(|this, _: &CheckUpdates, window, cx| this.check_for_updates(true, window, cx)))
            .on_action(cx.listener(|this, _: &ReportProblem, window, cx| this.open_report(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSound, _w, cx| this.toggle_sound(cx)));
        if self.sheet_up() {
            return root;
        }
        let medal = |key: &'static str| move |this: &mut Studio, cx: &mut Context<Studio>| this.lay_medal(crate::gallery::medals::of_key(key).unwrap_or_default(), cx);
        let (none, gold, silver, bronze) = (medal("0"), medal("1"), medal("2"), medal("3"));
        root.on_action(cx.listener(|this, _: &OpenFolder, window, cx| this.ask_folder(window, cx)))
            .on_action(cx.listener(|this, _: &Refresh, _w, cx| this.refresh(cx)))
            .on_action(cx.listener(|this, _: &Reveal, _w, _cx| this.reveal_selected()))
            .on_action(cx.listener(|this, _: &Compare, _w, cx| this.toggle_compare(cx)))
            .on_action(cx.listener(|this, _: &History, _w, cx| this.toggle_history(cx)))
            .on_action(cx.listener(|this, _: &Welcome, _w, cx| this.whats_new_again(cx)))
            .on_action(cx.listener(|this, _: &NewProject, window, cx| this.new_project_named(false, window, cx)))
            .on_action(cx.listener(|this, a: &AddToProject, window, cx| this.add_to_project(a.at, window, cx)))
            .on_action(cx.listener(|this, _: &RemoveFromProject, _w, cx| this.remove_from_project(cx)))
            .on_action(cx.listener(|this, _: &DeleteProject, window, cx| this.ask_delete_project(window, cx)))
            .on_action(cx.listener(|this, _: &Stripes, _w, cx| this.toggle_stripes(cx)))
            .on_action(cx.listener(|this, _: &Year, _w, cx| if !this.wrapped.shown { this.show_wrapped(cx) }))
            .on_action(cx.listener(|this, _: &TogglePanel, _w, cx| this.toggle_panel(cx)))
            .on_action(cx.listener(|this, _: &ToggleLibrary, _w, cx| {
                this.editor.library_hidden = !this.editor.library_hidden;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Dedust, _w, cx| match this.editor.tab == Tab::Dedust {
                true => this.leave_tool(false, cx),
                false if this.editing => this.tab_to(Tab::Dedust, cx),
                false => {}
            }))
            .on_action(cx.listener(|this, _: &Mirror, _w, cx| this.mirror(cx)))
            .on_action(cx.listener(|this, _: &PasteToRoll, window, cx| if this.on_a_roll() { this.paste_to_roll(window, cx) }))
            .on_action(cx.listener(|this, _: &Undo, _w, cx| this.history_step(true, cx)))
            .on_action(cx.listener(|this, _: &Redo, _w, cx| this.history_step(false, cx)))
            .on_action(cx.listener(|this, _: &ResetSettings, _w, cx| this.reset_targets(cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _w, cx| this.zoom_step(-1, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _w, cx| this.zoom_step(1, cx)))
            .on_action(cx.listener(|this, _: &ZoomToFit, _w, cx| this.zoom_fit(cx)))
            .on_action(cx.listener(|this, _: &Crop, _w, cx| if this.editing { this.tab_to(Tab::Crop, cx) }))
            .on_action(cx.listener(|this, _: &BiggerBrush, _w, cx| if this.editing { this.resize_brush(BRUSH_STEP, cx) }))
            .on_action(cx.listener(|this, _: &SmallerBrush, _w, cx| if this.editing { this.resize_brush(-BRUSH_STEP, cx) }))
            .on_action(cx.listener(move |this, _: &NoMedal, _w, cx| none(this, cx)))
            .on_action(cx.listener(move |this, _: &Gold, _w, cx| gold(this, cx)))
            .on_action(cx.listener(move |this, _: &Silver, _w, cx| silver(this, cx)))
            .on_action(cx.listener(move |this, _: &Bronze, _w, cx| bronze(this, cx)))
            .on_action(cx.listener(|this, _: &Filter, _w, cx| if !this.editing { this.cycle_filter(cx) }))
            .on_action(cx.listener(|this, _: &PrepareRoll, _w, cx| if this.on_a_roll() { this.ask_prepare(cx) }))
            .on_action(cx.listener(|this, _: &ResetRoll, window, cx| if this.on_a_roll() { this.ask_reset_roll(window, cx) }))
            .on_action(cx.listener(|this, _: &NewRoll, window, cx| if this.on_a_roll() { this.ask_new_roll(window, cx) }))
            .on_action(cx.listener(|this, _: &Ungroup, _w, cx| this.ungroup(cx)))
            .on_action(cx.listener(|this, _: &Remove, _w, cx| this.move_to_trash(cx)))
            .on_action(cx.listener(|this, _: &Restore, _w, cx| this.restore(cx)))
            .on_action(cx.listener(|this, _: &ToggleTrash, _w, cx| this.toggle_trash(cx)))
            .on_action(cx.listener(|this, _: &SavePreset, _w, cx| this.save_preset(cx)))
            .on_action(cx.listener(|this, _: &EditPresets, _w, cx| this.open_presets_editor(cx)))
            .on_action(cx.listener(|this, _: &ImportPresets, _w, cx| this.import_presets(cx)))
            .on_action(cx.listener(|this, _: &PastePresetCode, _w, cx| this.paste_preset_code(cx)))
            .on_action(cx.listener(|this, _: &ShowPresetsFolder, _w, _cx| this.show_presets_folder()))
            .on_action(cx.listener(|this, _: &CopySettings, _w, cx| this.copy_settings(cx)))
            .on_action(cx.listener(|this, _: &PasteSettings, window, cx| this.paste_settings(window, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _w, cx| if this.editing { this.show_sheet(cx) } else { this.select_all(cx) }))
    }

    /// The titles as the studio stands, laid on the menus when they moved; read at each frame.
    pub fn lay_menus(&mut self, cx: &mut Context<Self>) {
        let open = self.editing.then(|| self.path().to_string());
        let h = self.store.history();
        let name = |step| crate::editor::history::named(step, open.as_deref());
        let (undo, redo) = (h.next_undo().and_then(name), h.next_redo().and_then(name));
        let mirrored = self.editing && self.settings().geometry.mirrored;
        let pasting = self.targets().len();
        let (panel_hidden, trash_open) = (self.editor.panel_hidden, self.gallery.trash_open);
        let comparing = self.editor.split.is_some();
        let t = Titles { filter: self.gallery.filter.clone(), editing: self.editing, undo, redo, mirrored, panel_hidden, pasting, trash_open, comparing, history: self.editor.history_shown,
            stripes: crate::editor::stripes::on(), muted: crate::app::clicks::muted(), projects: self.project_names(), library_hidden: self.editor.library_hidden,
            dedusting: self.editing && self.editor.tab == Tab::Dedust };
        if self.menus_laid.as_ref() != Some(&t) {
            lay(cx, &t);
            self.menus_laid = Some(t);
        }
    }

    fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        self.editor.panel_hidden = !self.editor.panel_hidden;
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
            self.notice = Some(oni_i18n::tr!("“{gesture}” is still under way: try again once it is done.", gesture = running));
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
        self.selected = self.shown().into_iter().collect();
        cx.notify();
    }

    /// Prepare the Roll…: the gallery's column on the film step, for the roll the selection or the open photo brings.
    pub fn ask_prepare(&mut self, cx: &mut Context<Self>) {
        self.back(cx);
        self.prepare.asked = true;
        cx.notify();
    }
}

/// A step's shortcut, pressed as a hand would: on the studio's focus, through the bindings and then the window's keys.
pub fn press(keys: &str, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    if let Ok(focus) = studio.update(cx, |s, _| s.focus.clone()) {
        stroke(keys, Some(focus), cx);
    }
}

/// `keys` pressed where `focus` lies, else where the focus already is.
pub fn stroke(keys: &str, focus: Option<gpui::FocusHandle>, cx: &mut AsyncApp) {
    // GPUI's parser holds its source for good; a run's few strokes live as long as the run.
    let keys: &'static str = Box::leak(keys.to_string().into_boxed_str());
    let stroke = Keystroke::parse(keys).ok();
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            if let Some(focus) = focus {
                window.focus(&focus, cx);
            }
            if let Some(stroke) = stroke {
                window.dispatch_keystroke(stroke, cx);
            }
        });
    });
}

/// A press dragged across the canvas as the system sends it, from and to fractions of the canvas: each event is
/// dispatched where the pointer is, so what lies over the canvas takes it first.
pub fn drag(from: (f32, f32), to: (f32, f32), cx: &mut AsyncApp) {
    drag_on("canvas", from, to, cx);
}

/// The press dragged across the element probed as `name`, in fractions of it: a click where `from` is `to`.
pub fn drag_on(name: &str, from: (f32, f32), to: (f32, f32), cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let at = |(x, y): (f32, f32)| gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    pressed_across(at(from), at(to), cx);
}

/// The pointer moved onto the element probed as `name`, at fractions of its size, and left there.
pub fn hover_on(name: &str, (x, y): (f32, f32), cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let position = gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y);
    let moved = gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent { position, pressed_button: None, modifiers: gpui::Modifiers::default() });
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            window.dispatch_event(moved, cx);
        });
    });
}

/// The press dragged from the middle of the element probed as `from` to the middle of `to`.
pub fn drag_between(from: &str, to: &str, cx: &mut AsyncApp) {
    if let (Some(a), Some(b)) = (crate::ds::geom::get(from), crate::ds::geom::get(to)) {
        pressed_across(a.center(), b.center(), cx);
    }
}

/// A press at `from`, moved through the middle to `to` and released there, each event where the pointer is.
fn pressed_across(from: gpui::Point<gpui::Pixels>, to: gpui::Point<gpui::Pixels>, cx: &mut AsyncApp) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
    let (button, modifiers) = (MouseButton::Left, Modifiers::default());
    let moved = |position, pressed| PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: pressed, modifiers });
    let middle = gpui::point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    let events = [
        moved(from, None),
        PlatformInput::MouseDown(MouseDownEvent { button, position: from, modifiers, click_count: 1, first_mouse: false }),
        moved(middle, Some(button)),
        moved(to, Some(button)),
        PlatformInput::MouseUp(MouseUpEvent { button, position: to, modifiers, click_count: 1 }),
    ];
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            for e in events {
                window.dispatch_event(e, cx);
            }
        });
    });
}

/// The menu item whose action is `name` (`ReportProblem`) chosen, as a click on it would.
pub fn choose(name: &str, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    let Ok(focus) = studio.update(cx, |s, _| s.focus.clone()) else { return };
    cx.update(|cx| {
        let Ok(action) = cx.build_action(&format!("studio::{name}"), None) else { return };
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            window.focus(&focus, cx);
            window.dispatch_action(action, cx);
        });
    });
}
