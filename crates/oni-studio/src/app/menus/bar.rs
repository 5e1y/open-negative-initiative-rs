//! The menu bar's menus: each title naming what its item does as the studio stands, laid again when one moves.

use super::*;
use crate::studio::Studio;
use gpui::{App, Context, Menu, MenuItem, SystemMenuType};
use oni_core::preset_parameters as carries;
use oni_i18n::{tr, trn};
use oni_params::Tab;
use serde_json::{Value, json};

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
    /// The gallery's targets standing in a roll's group, which Ungroup takes out.
    members: usize,
    trash_open: bool,
    comparing: bool,
    history: bool,
    stripes: bool,
    muted: bool,
    projects: Vec<String>,
    /// Each preset's line, its name and what it carries, then its name alone; the title the list stands under.
    presets: Vec<(String, String)>,
    apply: String,
    /// The photos of the open photo's roll a Paste to Roll reaches beside it.
    reach: usize,
    /// Whether the main window is in front, or none of the app's.
    front: bool,
}

/// The menus laid again, each title naming what its item does now.
pub fn lay(cx: &App, t: &Titles) {
    cx.set_menus(menus(t));
}

/// The menus as `t` names them: the app's alone while another of its windows, the log's or the manual's, stands in
/// front, as 2.0.5's bar did, every other item acting on the main window.
fn menus(t: &Titles) -> Vec<Menu> {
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
    let ungroup = if t.members > 1 { tr!("Ungroup {count} Photos", count = t.members) } else { tr("Ungroup").to_string() };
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
    let to_roll = if t.reach > 0 { tr!("Paste to {count} Photos of the Roll", count = t.reach + 1) } else { tr("Paste to Roll").to_string() };
    let sep = MenuItem::separator;
    let app = Menu { name: oni_i18n::marked("ONI").into(), items: vec![
        item(tr("About ONI"), About),
        sep(),
        item(tr("Settings…"), OpenSettings),
        sep(),
        MenuItem::os_submenu(tr("Services").to_string(), SystemMenuType::Services),
        sep(),
        item(tr("Hide ONI"), Hide),
        item(tr("Hide Others"), HideOthers),
        item(tr("Show All"), ShowAll),
        sep(),
        item(tr("Quit ONI"), Quit),
    ], disabled: false };
    if !t.front {
        return vec![app];
    }
    vec![
        app,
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
        menu(tr("Settings"), [item(tr("Copy Settings…"), CopySettings), item(paste, PasteSettings), item(to_roll, PasteToRoll), sep()].into_iter()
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
    ]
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


/// Whether the main window stands in front: none of the app's in front counts, as a panel or another app is.
fn front(cx: &App) -> bool {
    cx.active_window().is_none_or(|w| w.downcast::<Studio>().is_some())
}

impl Studio {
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
        let members = self.roll_members().len();
        let t = Titles { filter: self.gallery.filter.clone(), editing: self.editing, undo, redo, mirrored, panel_hidden, count, members, trash_open, comparing, history: self.editor.history.shown,
            stripes: crate::editor::stripes::on(), muted: crate::app::clicks::muted(), projects: self.project_names(), library_hidden: self.editor.library_hidden, presets, apply,
            dedusting: self.editing && self.editor.tab == Tab::Dedust, reach: self.chrome.reach, front: front(cx) };
        if self.menus_laid.as_ref() != Some(&t) {
            lay(cx, &t);
            self.menus_laid = Some(t);
        }
    }


    /// The menus laid, each item's title and the key it shows, as a check reads them.
    pub fn menus_state(&self, cx: &App) -> Value {
        let Some(t) = &self.menus_laid else { return Value::Null };
        let (keymap, os) = (cx.key_bindings(), cx.platform_info().os);
        let keymap = keymap.borrow();
        let shown = |a: &dyn gpui::Action| {
            let first = keymap.bindings_for_action(a).find(|b| b.predicate().is_none()).or_else(|| keymap.bindings_for_action(a).next());
            first.map(|b| b.keystrokes().iter().map(|k| k.unparse(os)).collect::<Vec<_>>().join(" "))
        };
        let items = |items: &[MenuItem]| -> Vec<Value> {
            items.iter().filter_map(|i| match i {
                MenuItem::Action { name, action, .. } => Some(json!({ "name": name.to_string(), "key": shown(action.as_ref()) })),
                MenuItem::Submenu(m) => Some(json!({ "name": m.name.to_string(), "key": null })),
                MenuItem::SystemMenu(m) => Some(json!({ "name": m.name.to_string(), "key": null })),
                _ => None,
            }).collect()
        };
        json!(menus(t).iter().map(|m| json!({ "name": m.name.to_string(), "items": items(&m.items) })).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests;
