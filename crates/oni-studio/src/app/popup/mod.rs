//! A menu, laid where the pointer pressed as a right click or a control click asks it, or dropped under the picker
//! that opens it: its lines and what each does, the line the hand or the arrows light, an opener's submenu beside it.
//! A press anywhere else or Escape closes it.

mod menus;
mod view;

use crate::ds::menu::Line;
use crate::studio::Studio;
use gpui::{App, Context, FocusHandle, Pixels, Point, SharedString, Window, point};
use crate::ds::theme::px;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// What a line does.
#[derive(Clone)]
pub(crate) enum Act {
    Edit,
    Reveal,
    Copy,
    Paste,
    Trash,
    Restore,
    Open(String),
    RevealFolder(String),
    Unlist(String),
    /// The folder made a roll, or a folder again.
    Roll(String, bool),
    Locate(String),
    /// A folder gone forgotten by the library, once asked.
    Forget(String),
    Rename(String),
    NewFolder(String),
    Preset(usize),
    NamePreset(Option<usize>),
    RemovePreset(usize),
    Line(usize, String),
    NewRoll,
    Ungroup,
    NewProject,
    /// Opens a submenu beside it: the projects to add to, each line then `AddToProject`, or those to leave.
    AddTo,
    AddToProject(usize),
    RemoveFromProject(oni_settings::Id),
    Export,
    Reset,
    /// A part's name over its lines, out of reach.
    Heading,
    Filter(crate::gallery::filter::Pick),
    /// The flat-field mask of the open photo, or of the roll Prepare measures.
    Mask(oni_engine::masks::MaskLine),
    /// A line of the library column's menus: its trees' layouts, the projects' rows, the ONI Trash's.
    Library(crate::library::column::Choice),
    /// A line of a preset card's menu, on the preset it was opened on.
    PresetCard(oni_settings::Id, crate::presets::deck::CardAct),
}

/// One line of a menu: what it shows, what it does, the medal it names and the submenu it opens.
pub struct Entry {
    pub(crate) line: Line,
    pub(crate) act: Act,
    pub(crate) medal: usize,
    pub(crate) sub: Vec<Entry>,
}

impl Entry {
    pub(crate) fn new(words: impl Into<SharedString>, act: Act) -> Entry {
        let off = matches!(act, Act::Heading);
        Entry { line: Line { off, ..Line::new(words) }, act, medal: 0, sub: Vec::new() }
    }

    pub(crate) fn glyph(mut self, glyph: &'static str) -> Entry {
        self.line.glyph = Some(glyph);
        self
    }

    /// The chord the menu bar answers for it, as AppKit's menus print it.
    pub(crate) fn chord(mut self, chord: impl Into<SharedString>) -> Entry {
        self.line.chord = Some(chord.into());
        self
    }

    pub(crate) fn note(mut self, note: impl Into<SharedString>) -> Entry {
        self.line.note = Some(note.into());
        self
    }

    pub(crate) fn checked(mut self, on: bool) -> Entry {
        self.line.checked = on;
        self
    }

    /// Shown out of reach where `on` fails.
    pub(crate) fn enabled(mut self, on: bool) -> Entry {
        self.line.off = !on;
        self
    }

    /// A rule above it, parting the menu's sections.
    pub(crate) fn ruled(mut self, rule: bool) -> Entry {
        self.line.rule = rule;
        self
    }

    pub(crate) fn medal(mut self, rank: usize) -> Entry {
        self.medal = rank;
        self
    }

    /// The submenu it opens beside it, at rest, on a press or on →.
    pub(crate) fn opening(mut self, sub: Vec<Entry>) -> Entry {
        self.line.opens = true;
        self.sub = sub;
        self
    }
}

/// Where a menu stands: its corner where the pointer pressed, or under the picker probed by that name, at its width.
#[derive(Clone)]
pub enum Spot {
    At(Point<Pixels>),
    Under(SharedString),
}

pub struct Popup {
    pub(crate) spot: Spot,
    pub(crate) entries: Vec<Entry>,
    /// The line lit by the pointer or the arrows, the opener whose submenu shows, and the submenu's own lit line.
    pub(crate) lit: Option<usize>,
    pub(crate) open: Option<usize>,
    pub(crate) sub_lit: Option<usize>,
    /// The line the pointer rests on, its last point, and the rest a submenu waits on, renewed by each move.
    aim: Option<usize>,
    last: Option<(f32, f32)>,
    rest: u64,
    /// Each opening's own, so its fade plays once.
    pub(crate) serial: u64,
    /// The keys it holds while open.
    pub(crate) focus: FocusHandle,
    /// The photos a tree row's menu acts on in the editor, whose photo it leaves open.
    pub(crate) scope: Option<Vec<String>>,
}

static OPENINGS: AtomicU64 = AtomicU64::new(0);

impl Popup {
    pub(crate) fn new(spot: Spot, entries: Vec<Entry>, cx: &App) -> Popup {
        let serial = OPENINGS.fetch_add(1, Ordering::Relaxed);
        Popup { spot, entries, lit: None, open: None, sub_lit: None, aim: None, last: None, rest: 0, serial, focus: cx.focus_handle(), scope: None }
    }

    pub fn labels(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.line.words.to_string()).collect()
    }

    /// Each line as a check reads it: its words, its glyph, whether a rule stands above it and whether it is in reach.
    pub fn lines_state(&self) -> serde_json::Value {
        let line = |e: &Entry| serde_json::json!({ "words": e.line.words.to_string(), "glyph": e.line.glyph, "rule": e.line.rule, "live": !e.line.off });
        serde_json::Value::Array(self.entries.iter().map(line).collect())
    }

    /// The submenu shown, its opener's lines.
    pub(crate) fn sub(&self) -> Option<&[Entry]> {
        self.open.and_then(|o| self.entries.get(o)).map(|e| e.sub.as_slice()).filter(|s| !s.is_empty())
    }
}

impl Studio {
    /// Whether the menu open dropped from the picker probed `field`, which shows it open.
    pub(crate) fn popup_under(&self, field: &str) -> bool {
        self.popup.as_ref().is_some_and(|p| matches!(&p.spot, Spot::Under(f) if f == field))
    }

    pub fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.take_popup(window, cx).is_some() {
            cx.notify();
        }
    }

    /// The menu taken down, the keys it held handed back to the window's root before any line acts, so a field the
    /// line opens takes them after; a press that put them elsewhere first keeps them there.
    fn take_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Popup> {
        let p = self.popup.take()?;
        if p.focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        Some(p)
    }

    /// The line `n` chosen, the menu closed first; an opener shows its submenu instead.
    pub fn popup_chosen(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.popup.as_ref().and_then(|p| p.entries.get(n)) else { return };
        if entry.line.off {
            return;
        }
        if entry.line.opens {
            return self.popup_open_sub(n, cx);
        }
        let Some(p) = self.take_popup(window, cx) else { return };
        let Some(act) = p.entries.into_iter().nth(n).map(|e| e.act) else { return };
        self.popup_act_on(p.scope, act, window, cx);
    }

    /// The submenu's line `j` chosen, the menu closed first.
    pub fn popup_sub_chosen(&mut self, j: usize, window: &mut Window, cx: &mut Context<Self>) {
        let reachable = self.popup.as_ref().and_then(|p| p.sub()).and_then(|s| s.get(j)).is_some_and(|e| !e.line.off);
        let open = self.popup.as_ref().and_then(|p| p.open);
        let (true, Some(o)) = (reachable, open) else { return };
        let Some(p) = self.take_popup(window, cx) else { return };
        let Some(act) = p.entries.into_iter().nth(o).and_then(|e| e.sub.into_iter().nth(j)).map(|e| e.act) else { return };
        self.popup_act_on(p.scope, act, window, cx);
    }

    /// `act` on a menu's scope, held as the targets while it runs alone: a sheet it opens keeps what it reads itself.
    fn popup_act_on(&mut self, scope: Option<Vec<String>>, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = scope;
        self.popup_act(act, window, cx);
        self.scope = None;
    }

    fn popup_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Edit => self.edit_scope(cx),
            // The Finder shows what the disk holds: a photo whose original is away is left out, as its line counts.
            Act::Reveal => oni_engine::system::reveal_all(&self.targets().iter().filter(|p| !self.gallery.away.contains_key(*p)).map(PathBuf::from).collect::<Vec<_>>()),
            Act::Copy => self.copy_settings(cx),
            Act::Paste => self.paste_settings(window, cx),
            Act::Trash => self.move_to_trash(cx),
            Act::Restore => self.restore(cx),
            Act::Open(folder) => self.open_folder(Path::new(&folder), cx),
            Act::RevealFolder(folder) => self.reveal_folder(folder, cx),
            Act::Unlist(folder) => self.unlist(&folder, cx),
            Act::Roll(folder, make) => self.make_roll(folder, make, cx),
            Act::Locate(folder) => self.ask_locate(folder, window, cx),
            Act::Forget(folder) => self.ask_forget(folder, window, cx),
            Act::Rename(folder) => self.rename_folder(folder, window, cx),
            Act::NewFolder(folder) => self.new_folder(folder, window, cx),
            Act::Preset(i) => self.pick_preset(i, cx),
            Act::NamePreset(rename) => self.name_preset(rename, window, cx),
            Act::RemovePreset(i) => self.remove_export_preset(i, cx),
            Act::Line(i, choice) => self.line_typed(i, &choice, cx),
            Act::NewRoll => self.ask_new_roll(window, cx),
            Act::Ungroup => self.ungroup(self.targets(), cx),
            Act::NewProject => self.new_project_named(false, window, cx),
            Act::AddTo | Act::Heading => {}
            Act::AddToProject(i) => self.add_to_project(i, cx),
            Act::RemoveFromProject(id) => self.remove_from(id, cx),
            // The sheet keeps the photos it opened on: a tree row's is written as its sidecar keeps it, the open one left open.
            Act::Export => self.toggle_export_sheet(cx),
            Act::Reset if self.scope.is_some() => self.reset_scope(),
            Act::Reset => self.reset_targets(cx),
            Act::Filter(pick) => self.filter_pick(pick, cx),
            Act::Mask(line) => self.mask_chosen(line, cx),
            Act::Library(choice) => self.library_chosen(choice, window, cx),
            Act::PresetCard(id, act) => self.card_menu_chosen(id, act, cx),
        }
        cx.notify();
    }

    /// A menu asked by a scripted step: `tile <i>`, `folder <name>`, `card <i>` (a preset's), `pick <n>` and `sub <n>` on the menu open, or
    /// `key <down|up|left|right|enter|escape>` as the keyboard walks it.
    pub fn context_step(&mut self, what: &str, arg: &str, window: &mut Window, cx: &mut Context<Self>) {
        let at = point(px(120.0), px(120.0));
        match what {
            "tile" => arg.parse().into_iter().for_each(|i| self.tile_menu(i, at, cx)),
            "canvas" => self.cell_menu(self.index, at, false, cx),
            "folder" => self.folder_named(arg).into_iter().for_each(|p| self.folder_menu(p, at, cx)),
            "presets" => self.preset_menu(at, cx),
            "card" => arg.parse().ok().and_then(|i: usize| self.shelf.held.get(i)).map(|p| p.id).into_iter().for_each(|id| self.card_menu(id, at, cx)),
            "filter" => self.filter_menu(Spot::Under(if self.editing { "strip-filter" } else { "filter" }.into()), cx),
            "mask" => self.mask_menu(cx),
            "library" => self.library_menu_step(arg, at, cx),
            "line" => crate::export::line::LINE.iter().position(|l| *l == arg).into_iter().for_each(|i| self.line_menu(i, at, cx)),
            "pick" => arg.parse().into_iter().for_each(|n| self.popup_chosen(n, window, cx)),
            "sub" => arg.parse().into_iter().for_each(|j| self.popup_sub_chosen(j, window, cx)),
            "key" => drop(self.popup_key_named(arg, window, cx)),
            "locate" => arg.split_once(' ').into_iter().for_each(|(from, to)| self.check_place(from.into(), to.into(), window, cx)),
            "forget" => self.forget_folder(arg.into(), cx),
            "open" => self.open_asked(arg.into(), window, cx),
            _ => {}
        }
    }
}
