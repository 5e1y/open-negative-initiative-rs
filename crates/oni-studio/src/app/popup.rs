//! A menu laid where the pointer pressed, as a right click or a control click asks it: a tile's actions on the
//! selection, a library folder's on its row. A press anywhere else or Escape closes it.

use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, MouseDownEvent, Pixels, Point, SharedString, Window, anchored, deferred, div, point, prelude::*};
use crate::ds::theme::px;
use oni_engine::platform::{self, Platform};
use oni_i18n::tr;
use std::path::{Path, PathBuf};

/// The tallest a menu stands, a longer list scrolling inside it.
const POPUP_HEIGHT: f32 = 420.0;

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
    /// Opens the projects to add to, each line then `AddToProject`.
    AddTo,
    AddToProject(usize),
    RemoveFromProject,
    Export,
    Reset,
    /// A part's name over its lines, which does nothing.
    Heading,
    Filter(crate::gallery::filter::Pick),
}

pub struct Popup {
    pub(crate) at: Point<Pixels>,
    pub(crate) lines: Vec<(SharedString, Act)>,
    /// The lines a rule stands over, parting the menu's sections.
    pub(crate) rules: Vec<usize>,
    /// The lines wearing a check, what the menu holds now.
    pub(crate) ticked: Vec<usize>,
}

impl Popup {
    pub fn labels(&self) -> Vec<String> {
        self.lines.iter().map(|(l, _)| l.to_string()).collect()
    }
}

impl Studio {
    /// A tile's menu, on the selection: a tile outside it is selected alone first, as the Finder does. Its sections:
    /// the look, the roll and projects, the files, Reset, the ONI Trash last; in the ONI Trash, Restore and the Finder.
    pub fn tile_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.cell_menu(i, at, true, cx);
    }

    /// A right click on the canvas: the open photo's menu, on the photos selected with it, Edit left out.
    pub fn canvas_menu(&mut self, e: &MouseDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.cell_menu(self.index, e.position, false, cx);
    }

    /// A photo's menu on the selection holding it, or on it alone; Edit offered from the gallery.
    fn cell_menu(&mut self, i: usize, at: Point<Pixels>, edit: bool, cx: &mut Context<Self>) {
        if !self.selected.contains(&i) {
            self.selected = [i].into();
            self.index = i;
        }
        let n = self.selected.len();
        let counted = |one: &'static str, many: String| SharedString::from(if n > 1 { many } else { tr(one).to_string() });
        let reveal = if n > 1 { platform::reveal_photos(Platform::THIS, n) } else { platform::reveal(Platform::THIS).to_string() };
        if self.gallery.trash_open {
            let restore = counted("Restore", oni_i18n::tr!("Restore {count} Photos", count = n));
            self.popup = Some(Popup { at, lines: vec![(restore, Act::Restore), (reveal.into(), Act::Reveal)], rules: vec![1], ticked: Vec::new() });
            return cx.notify();
        }
        let (mut lines, mut rules): (Vec<(SharedString, Act)>, Vec<usize>) = (Vec::new(), Vec::new());
        if edit {
            lines.push((tr("Edit").into(), Act::Edit));
            rules.push(1);
        }
        if n == 1 {
            lines.push((tr("Copy Settings…").into(), Act::Copy));
        }
        lines.push((counted("Paste Settings", oni_i18n::tr!("Paste Settings to {count} Photos", count = n)), Act::Paste));
        rules.push(lines.len());
        if self.on_a_roll() {
            lines.push((counted("Move into a New Roll…", oni_i18n::tr!("Move into a New Roll… ({count} photos)", count = n)), Act::NewRoll));
        }
        lines.push((counted("Ungroup", oni_i18n::tr!("Ungroup ({count} photos)", count = n)), Act::Ungroup));
        lines.push((counted("New Project from This Photo", oni_i18n::tr!("New Project from {count} Photos", count = n)), Act::NewProject));
        if !self.projects.file.projects.is_empty() {
            lines.push((tr("Add to Project").into(), Act::AddTo));
        }
        if self.projects.open.is_some() {
            lines.push((tr("Remove from Project").into(), Act::RemoveFromProject));
        }
        rules.push(lines.len());
        lines.push((counted("Export…", oni_i18n::tr!("Export… ({count} photos)", count = n)), Act::Export));
        lines.push((reveal.into(), Act::Reveal));
        rules.push(lines.len());
        lines.push((counted("Reset Settings", oni_i18n::tr!("Reset Settings ({count} photos)", count = n)), Act::Reset));
        rules.push(lines.len());
        lines.push((counted("Move to ONI Trash", oni_i18n::tr!("Move {count} Photos to ONI Trash", count = n)), Act::Trash));
        self.popup = Some(Popup { at, lines, rules, ticked: Vec::new() });
        cx.notify();
    }

    /// Add to Project's projects, laid where its line was chosen.
    fn projects_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let lines = self.project_names().into_iter().enumerate().map(|(i, name)| (name.into(), Act::AddToProject(i))).collect();
        self.popup = Some(Popup { at, lines, rules: Vec::new(), ticked: Vec::new() });
        cx.notify();
    }

    /// The selection's photos out of their roll's group, one step.
    pub fn ungroup(&mut self, cx: &mut Context<Self>) {
        let targets = self.targets();
        if self.store.apply_film(&targets, None, tr("Ungroup")) > 0 {
            self.pasted(cx);
        }
    }

    /// A library folder's menu: open it, show it in the Finder, and take one the library lists off it.
    pub fn folder_menu(&mut self, path: String, at: Point<Pixels>, cx: &mut Context<Self>) {
        let reveal = platform::reveal(Platform::THIS);
        let presence = self.folder_presence(&path);
        let gone = presence == oni_library::presence::Presence::Missing;
        let mut lines = vec![(tr("Open").into(), Act::Open(path.clone()))];
        if gone {
            lines.push((tr("Locate…").into(), Act::Locate(path.clone())));
        }
        if presence.is_present() {
            lines.push((tr("Rename…").into(), Act::Rename(path.clone())));
            let roll = oni_library::folders::roll(&path).is_some();
            lines.push((tr(if roll { "Back to a Folder" } else { "Make a Roll" }).into(), Act::Roll(path.clone(), !roll)));
            lines.push((tr("New Folder Inside").into(), Act::NewFolder(path.clone())));
            lines.push((reveal.into(), Act::RevealFolder(path.clone())));
        } else {
            // Out of reach, the folder above it stands in for it in the Finder.
            lines.push((tr("Show the Parent Folder").into(), Act::RevealFolder(oni_library::paths::parent(&path))));
        }
        if gone {
            lines.push((tr("Remove from Library…").into(), Act::Forget(path)));
        } else if self.listed(&path) {
            lines.push((tr("Remove from Library").into(), Act::Unlist(path)));
        }
        self.popup = Some(Popup { at, lines, rules: Vec::new(), ticked: Vec::new() });
        cx.notify();
    }

    /// The export's presets under their picker, the built-in ones then those saved.
    pub fn preset_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let built = oni_export::presets::Preset::ALL.iter().map(|p| tr(p.raw_value()).to_string());
        let presets = built.chain(self.kept_presets().into_iter().map(|k| k.name)).enumerate().map(|(i, name)| (name.into(), Act::Preset(i)));
        let actions = self.preset_actions().into_iter().map(|(line, at, remove)| (line.into(), if remove { Act::RemovePreset(at.unwrap_or(0)) } else { Act::NamePreset(at) }));
        let lines = presets.chain(actions).collect();
        self.popup = Some(Popup { at, lines, rules: Vec::new(), ticked: Vec::new() });
        cx.notify();
    }

    /// A line field's list under its chevron, its choice written as if typed.
    pub fn line_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let lines = self.line_choices(i).into_iter().map(|choice| (choice.clone().into(), Act::Line(i, choice))).collect();
        self.popup = Some(Popup { at, lines, rules: Vec::new(), ticked: Vec::new() });
        cx.notify();
    }

    pub fn close_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup.take().is_some() {
            cx.notify();
        }
    }

    /// The line `n` chosen, the menu closed first.
    pub fn popup_chosen(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(popup) = self.popup.take() else { return };
        let at = popup.at;
        let Some((_, act)) = popup.lines.into_iter().nth(n) else { return };
        match act {
            Act::Edit => self.edit(cx),
            Act::Reveal => oni_engine::system::reveal_all(&self.targets().iter().map(PathBuf::from).collect::<Vec<_>>()),
            Act::Copy => self.copy_settings(cx),
            Act::Paste => self.paste_settings(window, cx),
            Act::Trash => self.move_to_trash(cx),
            Act::Restore => self.restore(cx),
            Act::Open(folder) => self.open_folder(Path::new(&folder), cx),
            Act::RevealFolder(folder) => oni_engine::system::reveal(Path::new(&folder)),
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
            Act::Ungroup => self.ungroup(cx),
            Act::NewProject => self.new_project_named(false, window, cx),
            Act::AddTo => self.projects_menu(at, cx),
            Act::AddToProject(i) => self.add_to_project(i, window, cx),
            Act::RemoveFromProject => self.remove_from_project(cx),
            Act::Export => self.toggle_export_sheet(cx),
            Act::Reset => self.reset_targets(cx),
            Act::Heading => {}
            Act::Filter(pick) => self.filter_pick(pick, cx),
        }
        cx.notify();
    }

    /// A menu asked by a scripted step: `tile <i>`, `folder <name>`, or `pick <n>` on the menu open.
    pub fn context_step(&mut self, what: &str, arg: &str, window: &mut Window, cx: &mut Context<Self>) {
        let at = point(px(120.0), px(120.0));
        match what {
            "tile" => arg.parse().into_iter().for_each(|i| self.tile_menu(i, at, cx)),
            "canvas" => self.cell_menu(self.index, at, false, cx),
            "folder" => self.folder_named(arg).into_iter().for_each(|p| self.folder_menu(p, at, cx)),
            "presets" => self.preset_menu(at, cx),
            "filter" => self.filter_menu(at, cx),
            "line" => crate::export::line::LINE.iter().position(|l| *l == arg).into_iter().for_each(|i| self.line_menu(i, at, cx)),
            "pick" => arg.parse().into_iter().for_each(|n| self.popup_chosen(n, window, cx)),
            "locate" => arg.split_once(' ').into_iter().for_each(|(from, to)| self.check_place(from.into(), to.into(), window, cx)),
            "forget" => self.forget_folder(arg.into(), cx),
            "open" => self.open_asked(arg.into(), window, cx),
            _ => {}
        }
    }

    /// The menu over everything, where it was asked, kept inside the window.
    pub fn popup_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.popup.as_ref()?;
        let marks = !p.ticked.is_empty();
        let lines = p.lines.iter().enumerate().flat_map(move |(n, (label, act))| {
            let rule = p.rules.contains(&n).then(|| div().my(px(theme::SPACE_XS)).h(px(1.0)).bg(c(theme::SEPARATOR)).into_any_element());
            if matches!(act, Act::Heading) {
                let head = div().h(px(20.0)).px(px(theme::SPACE_SM)).flex().items_end().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY));
                return rule.into_iter().chain([head.child(label.clone()).into_any_element()]);
            }
            let tick = marks.then(|| div().w(px(16.0)).flex_none().children(p.ticked.contains(&n).then(|| crate::ds::icons::icon("check", 12.0, theme::TEXT))));
            let line = div()
                .id(("popup-line", n))
                .h(px(24.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .rounded(theme::radius_badge())
                .cursor_pointer()
                .hover(|s| s.bg(c(theme::KEYCAP)))
                .children(tick)
                .child(label.clone())
                .on_click(cx.listener(move |this, _e, window, cx| this.popup_chosen(n, window, cx)));
            rule.into_iter().chain([line.into_any_element()])
        });
        let list = div().id("popup").min_w(px(200.0)).max_h(px(POPUP_HEIGHT)).overflow_y_scroll().p(px(theme::SPACE_XS)).flex().flex_col().bg(c(theme::PANEL)).rounded(theme::radius_badge());
        let list = list.border_1().border_color(c(theme::SEPARATOR)).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).children(lines);
        let list = list.on_mouse_down_out(cx.listener(|this, _e, _w, cx| this.close_popup(cx)));
        Some(deferred(anchored().position(p.at).snap_to_window().child(list)).with_priority(1).into_any_element())
    }
}
