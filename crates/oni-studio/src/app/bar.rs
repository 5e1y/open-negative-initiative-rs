//! The window's bar: the mode's key and the year's at its left, the history, the mode's tools and the keys that reset
//! and remove centred on the window, the app's own keys and EXPORT at its right.
//! Its empty room stands for the title bar: a press drags the window, a second does what the system's double click does.

use crate::app::chrome::{self, Fold};
use crate::ds::{Told, bar_key, bar_key_inked, cap, rule};
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, App, Context, Div, IntoElement, MouseDownEvent, ParentElement, SharedString, Stateful, Styled, Window, div, prelude::*};
use oni_i18n::tr;
use oni_params::Tab;

/// Keys of one job side by side, flush.
fn group() -> Div {
    div().flex().items_center().flex_none()
}

/// The gap between the bar's groups.
fn gap() -> Div {
    div().w(px(theme::SPACE_LG)).flex_none()
}

/// A key of the bar takes its own press: the bar's room under it never moves the window for it.
fn held(key: Stateful<Div>) -> Stateful<Div> {
    key.occlude()
}

/// The modifier keys as this system names them.
fn keys() -> oni_engine::platform::Keys {
    oni_engine::platform::keys(oni_engine::platform::Platform::THIS)
}

/// A key's help: its words, their "{}" the chord on this system.
fn chord(words: &str, keys: &str) -> String {
    words.replacen("{}", keys, 1)
}

/// A bar key's word, none while the bar is folded to glyphs.
fn word(fold: Fold, word: &str) -> SharedString {
    if fold == Fold::Whole { SharedString::from(word.to_string()) } else { SharedString::default() }
}

/// What a press on the bar's empty room does: its first drags the window, a second within the system's interval does
/// what the person set for a title bar's double click.
#[derive(Debug, PartialEq, Eq)]
pub enum RoomPress {
    Drag,
    TitleBar,
}

impl RoomPress {
    pub fn of(clicks: usize) -> RoomPress {
        if clicks > 0 && clicks % 2 == 0 { RoomPress::TitleBar } else { RoomPress::Drag }
    }
}

/// The bar's room pressed where no key stands, as the title bar it stands for, the bar shown or gone for the export.
pub fn room_pressed(e: &MouseDownEvent, window: &mut Window, _: &mut App) {
    match RoomPress::of(e.click_count) {
        RoomPress::Drag => window.start_window_move(),
        RoomPress::TitleBar => window.titlebar_double_click(),
    }
}

impl Studio {
    /// The bar's room, standing for the title bar: the bar in it, sliding up out of it while the export shows and down
    /// again as it closes; a press on the room left bare drags or zooms the window as the title bar's would.
    pub fn bar_room(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let gone = (self.travel() * theme::BAR_HEIGHT).round();
        let room = div().id("bar-room").h(px(theme::BAR_HEIGHT)).flex_none().overflow_hidden().bg(c(theme::PANEL));
        let room = room.on_mouse_down(gpui::MouseButton::Left, room_pressed);
        room.when(gone < theme::BAR_HEIGHT, |d| d.child(div().relative().w_full().top(px(-gone)).child(self.bar(window, cx))))
    }

    pub fn bar(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let fit = &self.chrome.fit;
        let preparing = self.window_up();
        let year_shown = !self.editing && !preparing && Studio::wrapped_title().is_some();
        let (wide, start) = (f32::from(window.viewport_size().width), chrome::bar_start(window, self.chrome.lights.room));
        let fold = fit.fold(wide, start, year_shown);
        let year = year_shown.then(|| self.year_key(fold, cx)).flatten();
        let (centre, keys) = match (preparing, self.editing) {
            (true, _) => (self.step_keys(fold, cx), fit.steps.at(fold)),
            (false, true) => (self.centre_keys(self.editor_tools(fold, cx), fold, cx), fit.editor.at(fold)),
            (false, false) => (self.centre_keys(self.gallery_tools(fold, cx), fold, cx), fit.gallery.at(fold)),
        };
        // The centre sits on the window's middle while its zone, between the year's key and the app's, leaves it room.
        let zone = start + fit.mode + theme::SPACE_LG + if year.is_some() { fit.year.unwrap_or_default() + theme::SPACE_LG } else { 0.0 };
        let room = wide - zone - 2.0 * theme::SPACE_LG - fit.own.at(fold) - theme::EXPORT_WIDTH - theme::BAR_END;
        let centre = div().flex_1().min_w_0().flex().items_center().pl(px(chrome::centred(wide, zone, room, keys))).child(centre);
        // EXPORT's slot stays while a roll is prepared, so the bar holds still between its modes.
        let export = match preparing {
            true => div().w(px(theme::EXPORT_WIDTH)).flex_none().into_any_element(),
            false => self.export_key(cx),
        };
        div()
            .id("bar")
            .w_full()
            .h(px(theme::BAR_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_LG))
            .pl(px(start))
            .pr(px(theme::BAR_END))
            .bg(c(theme::PANEL))
            .child(self.mode_key(preparing, cx).w(px(fit.mode)))
            .children(year)
            .child(centre)
            .child(self.app_keys(fold, cx))
            .child(export)
    }

    /// The mode's key, as wide as EDIT or BACK so the bar holds still: back to the gallery out of it, the roll left for
    /// where its Prepare was asked while it is prepared, as Escape leaves it, except while it measures.
    fn mode_key(&self, preparing: bool, cx: &Context<Self>) -> Stateful<Div> {
        let key = match (preparing, self.editing) {
            (true, _) => {
                let free = self.live(self.prepare.progress.is_none());
                let key = cap("gallery", Some("arrow-left"), tr("BACK"), theme::KEYCAP, free).told(tr("Gallery (Esc)"));
                key.when(free, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.roll_cancel(cx))))
            }
            (false, true) => cap("gallery", Some("arrow-left"), tr("BACK"), theme::KEYCAP, self.live(true)).told(tr("Gallery (Esc)")).on_click(cx.listener(|this, _e, _w, cx| this.back(cx))),
            (false, false) => {
                let key = cap("edit", Some("pencil"), tr("EDIT"), theme::KEYCAP, self.live(!self.paths.is_empty())).told(tr("Editor (Return)"));
                key.on_click(cx.listener(|this, _e, _w, cx| this.edit(cx)))
            }
        };
        held(key)
    }

    /// The year on film's key through its season, out of reach while the year shows; bare, its glyph alone.
    fn year_key(&self, fold: Fold, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let title = Studio::wrapped_title()?;
        let free = self.live(!self.wrapped.shown);
        let key = cap("wrapped", Some("film"), if fold == Fold::Bare { "" } else { title }, theme::KEYCAP, free).told(title);
        Some(held(key.when(free, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.show_wrapped(cx))))))
    }

    /// Undo's or Redo's help: the step it takes back or again, then its chord.
    fn history_help(&self, undo: bool) -> String {
        let open = self.editing.then(|| self.path().to_string());
        let h = self.store.history();
        let named = if undo { h.next_undo() } else { h.next_redo() }.and_then(|s| crate::editor::history::named(s, open.as_deref()));
        let (title, held) = match (undo, named) {
            (true, Some(l)) => (tr!("Undo {action}", action = l), keys().command),
            (true, None) => (tr("Undo").to_string(), keys().command),
            (false, Some(l)) => (tr!("Redo {action}", action = l), keys().command_shift),
            (false, None) => (tr("Redo").to_string(), keys().command_shift),
        };
        format!("{title} ({held}Z)")
    }

    /// Paste's, Paste All's, Trash's and Export's helps, the photos they reach counted past one.
    fn paste_help(&self) -> String {
        let (n, chord) = (self.reach().len(), format!("{}V", keys().command));
        let words = if n > 1 { tr("Paste settings to {} photos ({})").replacen("{}", &n.to_string(), 1) } else { tr("Paste settings ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    fn paste_all_help(&self) -> String {
        let reach = self.chrome.reach;
        let title = if reach > 1 { tr!("Paste to {count} Photos of the Roll", count = reach) } else { tr("Paste to Roll").to_string() };
        format!("{title} ({}V)", keys().option_command)
    }

    fn trash_help(&self) -> String {
        let (n, chord) = (self.reach().len(), format!("{}{}", keys().command, keys().delete));
        let words = if n > 1 { tr("Move {} Photos to ONI Trash ({})").replacen("{}", &n.to_string(), 1) } else { tr("Move to ONI Trash ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    fn export_help(&self) -> String {
        let (n, chord) = (self.export_reach().len(), format!("{}E", keys().command));
        let words = if n > 1 { tr("Export {} photos ({})").replacen("{}", &n.to_string(), 1) } else { tr("Export ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    /// A bar key within reach: `enabled`, and no sheet over the window, under which every key of the bar stands greyed.
    fn live(&self, enabled: bool) -> bool {
        enabled && !self.covered()
    }

    /// Whether Reset has anything to lay: photos picked, unless the open photo alone already rests.
    pub(crate) fn can_reset(&self) -> bool {
        let n = self.reach().len();
        n > 0 && (n != 1 || !self.editing || *self.settings() != oni_core::parameters::reset_blank(self.settings()))
    }

    /// The history, the mode's tools between two rules, then the keys that reset and remove; folded, the rules give way
    /// to the gaps alone.
    fn centre_keys(&self, tools: Div, fold: Fold, cx: &Context<Self>) -> Div {
        let reset = bar_key("reset", "history", word(fold, tr("Reset")), self.live(self.can_reset()), false).told(chord(tr("Reset the settings ({})"), &format!("{}R", keys().command_shift)));
        let reset = held(reset.on_click(cx.listener(|this, _e, _w, cx| this.reset_targets(cx))));
        let trash = (!self.editing).then(|| {
            let key = bar_key_inked("trash", "trash", word(fold, tr("Trash")), self.live(!self.reach().is_empty()), false, theme::DESTRUCTIVE).told(self.trash_help());
            held(key.on_click(cx.listener(|this, _e, _w, cx| this.move_to_trash(cx))))
        });
        let rule = || (fold == Fold::Whole).then(|| div().flex().child(rule()).child(gap()));
        let centre = div().flex().items_center().flex_none().child(self.history_keys(fold, cx)).child(gap()).children(rule()).child(tools).child(gap()).children(rule());
        centre.child(group().child(reset).children(trash))
    }

    /// Undo and Redo, at the head of the centre in every mode: the history is the app's, never one screen's.
    fn history_keys(&self, fold: Fold, cx: &Context<Self>) -> Div {
        let (can_undo, can_redo) = self.history_reach();
        let undo = bar_key("undo", "undo", word(fold, tr("Undo")), can_undo, false).told(self.history_help(true));
        let redo = bar_key("redo", "redo", word(fold, tr("Redo")), can_redo, false).told(self.history_help(false));
        // Out of reach a key takes no press, as its menu item and chord take none.
        let undo = undo.when(can_undo, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.history_step(true, cx))));
        let redo = redo.when(can_redo, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.history_step(false, cx))));
        group().child(held(undo)).child(held(redo))
    }

    /// The gallery's tool: ADD FOLDER…, the primary on the archive while there is no roll to prepare, nothing to export
    /// and no update; bare, its glyph alone.
    fn gallery_tools(&self, fold: Fold, cx: &Context<Self>) -> Div {
        let archive = self.projects.showing.is_none() && !self.gallery.trash_open;
        let first = archive && !self.roll_waits() && !self.exportable() && self.updates.available.is_none();
        let legend = if fold == Fold::Bare { "" } else { tr("ADD FOLDER…") };
        let add = cap("add-folder", Some("folder-plus"), legend, if first { theme::ACCENT } else { theme::KEYCAP }, self.live(true)).told(tr("Star a folder of scans and open it"));
        group().child(held(add.on_click(cx.listener(|this, _e, window, cx| this.ask_folder(window, cx)))))
    }

    /// The roll's steps while it is prepared, the history at their head past a rule: its film type, done, and its window,
    /// shown; out of reach while it measures or writes, or under a sheet; ← and → walk them as a tab row's.
    fn step_keys(&self, fold: Fold, cx: &Context<Self>) -> Div {
        let free = self.live(!self.prepare.busy());
        // The window is the step on screen, the film type behind it, done.
        const WINDOW: usize = 2;
        let step = |n: usize, words: &str| {
            let tab = crate::ds::tabs::step(SharedString::from(format!("step-{n}")), n, words.to_string(), n == WINDOW, n < WINDOW, free);
            tab.w(px(theme::STEP_TAB)).flex_none()
        };
        let film = step(1, tr("Film Type")).when(free, |t| t.on_click(cx.listener(|this, _e, _w, cx| this.window_back(cx))));
        let hollow = crate::ds::segmented().flex_none().child(held(film)).child(held(step(WINDOW, tr("Window"))));
        let back = std::rc::Rc::new(cx.listener(|this, i: &usize, _w, cx| if *i + 1 < WINDOW { this.window_back(cx) }));
        let tabs = crate::ds::tabs::keyed(hollow, "steps", vec![free; WINDOW], Some(WINDOW - 1), back).flex_none();
        let rule = (fold == Fold::Whole).then(|| div().flex().child(rule()).child(gap()));
        div().flex().items_center().flex_none().child(self.history_keys(fold, cx)).child(gap()).children(rule).child(tabs)
    }

    /// A canvas tool's key: its pane opened, or left as Done leaves it; the ring round the card and its tab under the key
    /// show it held, never its own face.
    fn tool_key(&self, id: &'static str, glyph: &str, tab: Tab, fold: Fold, cx: &Context<Self>) -> Stateful<Div> {
        let single = self.editing && !self.paths.is_empty() && !self.together();
        let key = bar_key(id, glyph, word(fold, tr(tab.name())), self.live(single), false);
        let key = key.told(match (tab, self.editor.tab == tab) {
            (Tab::Crop, _) if !single => tr("Select one photo to crop it").to_string(),
            (_, _) if !single => tr("Select one photo to de-dust it").to_string(),
            (Tab::Crop, true) => tr("Leave Crop").to_string(),
            (Tab::Crop, false) => chord(tr("Crop and Straighten ({})"), &format!("{}K", keys().command)),
            (_, true) => tr("Leave De-dust").to_string(),
            (_, false) => tr("De-dust").to_string(),
        });
        held(key.on_click(cx.listener(move |this, _e, _w, cx| if this.editor.tab == tab { this.leave_tool(false, cx) } else { this.tab_to(tab, cx) })))
    }

    /// Compare, a photo shown alone or frames together: its ring and tab show it on.
    fn compare_key(&self, fold: Fold, cx: &Context<Self>) -> Stateful<Div> {
        let on = self.editor.split.is_some();
        let key = bar_key("compare", "arrow-expand-vertical", word(fold, tr("Compare")), self.live(!self.paths.is_empty()), false);
        held(key.told(if on { tr("Close Comparison") } else { tr("Compare Before/After") }).on_click(cx.listener(|this, _e, _w, cx| this.toggle_compare(cx))))
    }

    /// The editor's tools on the canvas, then what passes a photo's look to others.
    fn editor_tools(&self, fold: Fold, cx: &Context<Self>) -> Div {
        let pastes = self.live(self.store.has_copied_settings());
        let sheet = bar_key("sheet", "orthographic-view", word(fold, tr("Sheet")), self.live(self.paths.len() > 1), false).told(if self.together() {
            tr("Back to One Photo").to_string()
        } else {
            chord(tr("Show the Whole Roll Together ({})"), &format!("{}A", keys().command))
        });
        let canvas = group()
            .child(held(sheet.on_click(cx.listener(|this, _e, _w, cx| this.show_sheet(cx)))))
            .child(self.tool_key("crop", "crop", Tab::Crop, fold, cx))
            .child(self.tool_key("dedust", "bandage", Tab::Dedust, fold, cx))
            .child(self.compare_key(fold, cx));
        // A copy reads one photo's settings: several shown together leave it nothing to read.
        let one = self.reach().len() == 1;
        let copy = bar_key("copy", "copy", word(fold, tr("Copy")), self.live(one), false).told(match one {
            true => chord(tr("Copy Settings ({})"), &format!("{}C", keys().command)),
            false => tr("Select one photo to copy its settings").to_string(),
        });
        let paste = bar_key("paste", "paste", word(fold, tr("Paste")), pastes, false).told(self.paste_help());
        let all = bar_key("paste-all", "film-roll", word(fold, tr("Paste All")), pastes, false).told(self.paste_all_help());
        let looks = group()
            .child(held(copy.on_click(cx.listener(|this, _e, _w, cx| this.copy_settings(cx)))))
            .child(held(paste.on_click(cx.listener(|this, _e, window, cx| this.paste_settings(window, cx)))))
            .child(held(all.on_click(cx.listener(|this, _e, window, cx| this.paste_to_roll(window, cx)))));
        group().child(canvas).child(gap()).child(looks)
    }

    /// Feedback and Settings, the same in every mode.
    fn app_keys(&self, fold: Fold, cx: &Context<Self>) -> Div {
        let feedback = bar_key("feedback", "bug", word(fold, tr("Feedback")), self.live(true), false).told(tr("Report a Bug / Give Feedback"));
        let settings = bar_key("settings", "gear", word(fold, tr("Settings")), self.live(true), false).told(tr("Settings"));
        group()
            .child(held(feedback.on_click(cx.listener(|this, _e, window, cx| this.open_report(window, cx)))))
            .child(held(settings.on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx)))))
    }

    /// EXPORT, the accent unless the gallery's roll waits on its preparation or a canvas tool is open; the update's title
    /// while one waits; its word cut short of its slot's edges. An export's Stop lies in the status line.
    fn export_key(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(update) = self.update_key(cx) {
            return held(update.w(px(theme::EXPORT_WIDTH)).text_ellipsis()).into_any_element();
        }
        let first = !self.editing && self.roll_waits();
        let tool = self.editing && self.editor.tab.is_tool();
        let face = if !first && !tool { theme::ACCENT } else { theme::KEYCAP };
        let free = self.live(self.exportable());
        let key = cap("export", Some("share-ios"), tr("Export"), face, free).w(px(theme::EXPORT_WIDTH)).text_ellipsis().told(self.export_help());
        held(key.when(free, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.export_pressed(false, cx))))).into_any_element()
    }

    /// Something to export: the open photo, the gallery's selection, the sheet's own, or with none picked the photos the
    /// gallery's filter shows (`export_reach`).
    fn exportable(&self) -> bool {
        !self.paths.is_empty() && !self.export_reach().is_empty()
    }

    /// ⌘A from the editor: every photo of the roll shown together, as film; pressed again, the photo last shown alone.
    pub fn show_sheet(&mut self, cx: &mut Context<Self>) {
        match self.together() {
            true => self.one_again(cx),
            false => self.join_selection(self.shown().into_iter().collect(), cx),
        }
    }

    /// Reset: every photo the gestures reach back to its rests and what its automations keep, one step, those the editor
    /// shows as any edit reaches them; a photo whose original is away left out, said.
    pub fn reset_targets(&mut self, cx: &mut Context<Self>) {
        if self.editing && self.scope.is_none() {
            return self.reset_photo(cx);
        }
        if self.moving_said(oni_i18n::tr("Reset Settings")) {
            return cx.notify();
        }
        let targets = self.reach();
        self.store.reset_frames_read(&targets, oni_engine::measuring::kept, oni_engine::measuring::white::kept);
        self.failure_told(oni_i18n::tr("Reset Settings"));
        targets.iter().for_each(|t| self.gallery.drawer.ask_first(t));
        cx.notify();
    }

}

#[cfg(test)]
mod tests {
    use super::RoomPress;

    #[test]
    fn a_second_press_on_the_bar_s_room_is_the_title_bar_s_double_click() {
        assert_eq!(RoomPress::of(1), RoomPress::Drag);
        assert_eq!(RoomPress::of(2), RoomPress::TitleBar);
        assert_eq!(RoomPress::of(3), RoomPress::Drag, "a third press starts a pair of its own");
        // Twin: a second press taken for a drag would never zoom the window.
        assert_ne!(RoomPress::of(2), RoomPress::Drag);
    }
}
