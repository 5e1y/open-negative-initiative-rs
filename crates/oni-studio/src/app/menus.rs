//! The menu bar: each item a gesture the studio already has, its shortcut bound to the same action so
//! the key and the item take one path; a key with no modifier (a medal, the brush) stays the window's own.

use crate::editor::disc::BRUSH_STEP;
use crate::studio::Studio;
use gpui::{App, Context, Div, InteractiveElement, KeyBinding, Window, actions};
use gpui::prelude::FluentBuilder as _;
use oni_core::Command;
use oni_params::Tab;

mod bar;
mod scripted;
pub use bar::{Titles, lay};
pub use scripted::{choose, claimed, click_on, drag, drag_between, drag_on, hover_on, live, lived, press, stroke, strokes};

/// A context no element carries: a key bound under it is printed on its menu item and never fired by the keymap.
const PRINTED: &str = "Printed";

actions!(
    studio,
    [
        Quit, Hide, OpenFolder, Refresh, Reveal, Export, TogglePanel, Mirror, PasteToRoll, Undo, Redo, ResetSettings, ZoomOut, ZoomIn, ZoomToFit, Crop, BiggerBrush, SmallerBrush, NoMedal, Gold,
        Silver, Bronze, Filter, PrepareRoll, ResetRoll, NewRoll, Ungroup, Remove, Restore, ToggleTrash, OpenSettings, CopySettings, PasteSettings, SelectAll, Compare, History, Welcome,
        SavePreset, EditPresets, ImportPresets, PastePresetCode, ShowPresetsFolder, Manual, DiagnosticLog, Year, Stripes, CheckUpdates, ReportProblem, ToggleSound,
        NewProject, RemoveFromProject, DeleteProject, ToggleLibrary, Dedust, Mode, WhatsNewAgain, About, HideOthers, ShowAll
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

/// The menus and their shortcuts, laid once the app runs.
pub fn install(cx: &mut App) {
    lay(cx, &Titles::default());
    cx.on_action(|_: &Quit, cx| crate::app::quitting::asked(cx));
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &About, _cx| about());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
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
        // The keys with no modifier are the window's own (`Studio::key`), which a field typed in keeps.
        KeyBinding::new("0", NoMedal, Some(PRINTED)),
        KeyBinding::new("1", Gold, Some(PRINTED)),
        KeyBinding::new("2", Silver, Some(PRINTED)),
        KeyBinding::new("3", Bronze, Some(PRINTED)),
        KeyBinding::new("]", BiggerBrush, Some(PRINTED)),
        KeyBinding::new("[", SmallerBrush, Some(PRINTED)),
    ]);
}

/// The system's own About panel: the app's name, version and icon as its bundle holds them.
fn about() {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        objc2_app_kit::NSApplication::sharedApplication(mtm).orderFrontStandardAboutPanel(None);
    }
}

impl Studio {
    /// The root's listeners for every menu item the window answers. A sheet covers the window: under it only the sheets'
    /// own keys and the app's answer, so no key or menu item reaches the photos it hides.
    pub fn menu_actions(&self, root: Div, window: &Window, cx: &mut Context<Self>) -> Div {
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
        // A field typed in or a screen over the window holds the keys: the items acting on the photos behind it stand
        // greyed, so neither the menu nor a key with no modifier reaches them.
        let held = !crate::ds::text_field::typing_under(&self.focus, window, cx) && !self.stock_menu_open() && !self.wrapped.shown && self.welcome.is_none();
        let copied = self.store.has_copied_settings();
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
            .when(editing && roll && copied, |d| d.on_action(cx.listener(|this, _: &PasteToRoll, window, cx| this.paste_to_roll(window, cx))))
            .when(held && self.store.can_undo(), |d| d.on_action(cx.listener(|this, _: &Undo, _w, cx| this.history_step(true, cx))))
            .when(held && self.store.can_redo(), |d| d.on_action(cx.listener(|this, _: &Redo, _w, cx| this.history_step(false, cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, _: &ResetSettings, _w, cx| this.reset_targets(cx))))
            .when(zoom_out, |d| d.on_action(cx.listener(|this, _: &ZoomOut, _w, cx| this.zoom_step(-1, cx))))
            .when(zoom_in, |d| d.on_action(cx.listener(|this, _: &ZoomIn, _w, cx| this.zoom_step(1, cx))))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &ZoomToFit, _w, cx| this.zoom_fit(cx))))
            .when(single, |d| d.on_action(cx.listener(|this, _: &Crop, _w, cx| this.tab_to(Tab::Crop, cx))))
            .when(painting && held, |d| d.on_action(cx.listener(|this, _: &BiggerBrush, _w, cx| this.resize_brush(BRUSH_STEP, cx))))
            .when(painting && held, |d| d.on_action(cx.listener(|this, _: &SmallerBrush, _w, cx| this.resize_brush(-BRUSH_STEP, cx))))
            .when(n > 0 && held, |d| {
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
            .when(n > 0 && held, |d| d.on_action(cx.listener(|this, _: &Remove, _w, cx| this.move_to_trash(cx))))
            .when(gallery && self.gallery.trash_open && n > 0 && held, |d| d.on_action(cx.listener(|this, _: &Restore, _w, cx| this.restore(cx))))
            .on_action(cx.listener(|this, _: &ToggleTrash, _w, cx| this.toggle_trash(cx)))
            .when(editing, |d| d.on_action(cx.listener(|this, _: &SavePreset, _w, cx| this.save_preset(cx))))
            .when(!self.shelf.held.is_empty(), |d| d.on_action(cx.listener(|this, _: &EditPresets, _w, cx| this.open_presets_editor(cx))))
            .when(n > 0, |d| d.on_action(cx.listener(|this, a: &ApplyPreset, _w, cx| this.apply_preset(a.at, cx))))
            .on_action(cx.listener(|this, a: &DeletePreset, _w, cx| {
                if let Some(id) = this.shelf.held.get(a.at).map(|p| p.id) {
                    this.ask_delete_preset_of(id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ImportPresets, _w, cx| this.import_presets(cx)))
            .on_action(cx.listener(|this, _: &PastePresetCode, _w, cx| this.paste_preset_code(cx)))
            .on_action(cx.listener(|this, _: &ShowPresetsFolder, _w, _cx| this.show_presets_folder()))
            .when((editing || n == 1) && held, |d| d.on_action(cx.listener(|this, _: &CopySettings, _w, cx| this.copy_settings(cx))))
            .when(n > 0 && held && copied, |d| d.on_action(cx.listener(|this, _: &PasteSettings, window, cx| this.paste_settings(window, cx))))
            .on_action(cx.listener(|this, _: &SelectAll, _w, cx| if this.editing { this.show_sheet(cx) } else { this.select_all(cx) }))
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
            let title = if undo { oni_i18n::tr("Undo") } else { oni_i18n::tr("Redo") };
            self.notice.tell(title, oni_i18n::tr!("“{gesture}” is still under way: try again once it is done.", gesture = running));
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
