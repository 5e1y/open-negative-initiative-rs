//! Copy Settings…: a sheet on the boxes the last copy carried, the look's whole at first; told not to ask again, every
//! copy till quit carries them at once. The copy lies on the system's board too, so another window or launch pastes it.

use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use crate::editor::clipboard;
use crate::ds;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled, div};
use oni_core::preset_parameters as carries;
use oni_engine::preferences::{COPY_CARRIES, Preferences};
use oni_i18n::tr;
use serde_json::Value;
use std::collections::BTreeSet;

/// The copy's state: the sheet's boxes while it shows, whether a copy asks, and the system board as last read.
#[derive(Default)]
pub struct Copying {
    pub rows: Option<BTreeSet<String>>,
    /// The photo the sheet copies, taken as it opens; none for the open one.
    pub from: Option<String>,
    /// The sheet's "Don't ask again this session", which its commit takes.
    pub ticked: bool,
    pub at_once: bool,
    pub count: i64,
}

impl Studio {
    /// The photo a copy reads: the sheet's while it stands, else a tree row's menu's, else the open one, else the one
    /// photo the gallery selects; none while a gesture reaches several, whose settings no one photo holds.
    fn copy_source(&self) -> Option<Option<String>> {
        if self.editor.copying.rows.is_some() {
            return Some(self.editor.copying.from.clone());
        }
        match (self.scope.as_ref().and_then(|s| s.first()), self.editing, self.reach().len()) {
            (_, _, n) if n != 1 => None,
            (Some(row), _, _) => Some(Some(row.clone())),
            (None, true, _) => Some(None),
            (None, false, _) => Some(Some(self.path().to_string())),
        }
    }

    /// The boxes the last copy carried, the look's whole where none is kept.
    pub fn remembered_carries(&self) -> BTreeSet<String> {
        let whole = carries::pasted_rows();
        let prefs = Preferences::load(&self.support);
        let kept = prefs.value(COPY_CARRIES).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
        let remembered: BTreeSet<String> = kept.filter(|r| whole.contains(*r)).map(str::to_string).collect();
        if remembered.is_empty() { whole } else { remembered }
    }

    /// ⌘C: the sheet on the boxes the last copy carried, or the copy at once once told not to ask again.
    pub fn copy_settings(&mut self, cx: &mut Context<Self>) {
        let Some(from) = self.copy_source() else { return };
        let rows = self.remembered_carries();
        if self.editor.copying.at_once {
            return self.copy_now(&rows, cx);
        }
        let copying = &mut self.editor.copying;
        (copying.rows, copying.from, copying.ticked) = (Some(rows), from, false);
        cx.notify();
    }

    /// The copy laid on the store's board and the system's with `rows`, which the next copy opens on.
    pub fn copy_now(&mut self, rows: &BTreeSet<String>, cx: &mut Context<Self>) {
        let Some(from) = self.copy_source() else { return };
        let _ = Preferences::load(&self.support).set(COPY_CARRIES, rows.iter().cloned().collect::<Vec<_>>().into());
        self.store.copy_settings(from.as_deref(), rows);
        match (self.store.failure.take(), self.store.board.settings.clone()) {
            (Some(message), _) => self.notice.tell(oni_i18n::tr("Copy Settings"), message),
            (None, Some(text)) => self.editor.copying.count = clipboard::write(&text),
            (None, None) => {}
        }
        cx.notify();
    }

    /// The system board's settings taken into the store's when another window or launch laid them since ONI last
    /// looked; a board holding none keeps the copy ONI holds.
    pub fn board_in(&mut self) {
        let count = clipboard::count();
        if count == self.editor.copying.count {
            return;
        }
        self.editor.copying.count = count;
        if let Some(text) = clipboard::settings() {
            self.store.board.settings = Some(text);
        }
    }

    fn flip_copied(&mut self, entry: &'static carries::Entry, cx: &mut Context<Self>) {
        if let Some(rows) = self.editor.copying.rows.as_mut() {
            *rows = carries::with_entry(entry, !carries::is_on(entry, rows), rows);
        }
        cx.notify();
    }

    pub(crate) fn close_copy(&mut self, cx: &mut Context<Self>) {
        (self.editor.copying.rows, self.editor.copying.from) = (None, None);
        cx.notify();
    }

    /// The sheet's commit: nothing while no box is ticked; its "Don't ask again" kept till quit.
    fn copy_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(rows) = self.editor.copying.rows.clone().filter(|r| !r.is_empty()) else { return };
        self.editor.copying.at_once = self.editor.copying.ticked;
        self.copy_now(&rows, cx);
        self.close_copy(cx);
    }

    /// The sheet: its title, the boxes a copy offers, "Don't ask again this session", then Cancel and Copy.
    pub fn copy_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let rows = self.editor.copying.rows.as_ref()?;
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(tr("Copy Settings"));
        let boxes = crate::presets::view::carries_columns(rows, true, "copy-carry", Studio::flip_copied, cx);
        let ticked = self.editor.copying.ticked;
        let tick = ds::switch("copy-at-once", tr("Don’t ask again this session"), ticked).text_size(px(theme::LABEL_SIZE));
        let tick = tick.on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.copying.ticked = !this.editor.copying.ticked;
            cx.notify();
        }));
        let cancel = ds::cap("copy-cancel", None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.close_copy(cx)));
        let commit = ds::cap("copy-commit", None, tr("Copy"), theme::ACCENT, !rows.is_empty());
        let commit = commit.when(!rows.is_empty(), |k| k.on_click(cx.listener(|this, _e, _w, cx| this.copy_confirmed(cx))));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).child(cancel).child(commit);
        let help = ds::caption(tr(carries::COPY_CARRIES_HELP)).text_color(c(theme::TEXT_TERTIARY));
        let card = ds::sheet().id("copy-card").on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let card = card.child(head).child(boxes).child(help).child(tick).child(foot);
        let veil = ds::veil("copy-veil", card);
        Some(veil.on_mouse_down(MouseButton::Left, cx.listener(|this, _e, _w, cx| this.close_copy(cx))).into_any_element())
    }
}
