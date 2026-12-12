//! A text field: a line typed, the input method's marked text included, its caret and selection drawn;
//! Return or the focus leaving commits it, Escape gives back what it held. GPUI offers none, so the studio draws its own.
//! A field of several rows (`Field::lines`) wraps its text and takes Return as a line break.

pub mod lines;
pub mod undo;
pub mod events;
mod line;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, FocusHandle, Focusable, KeyBinding, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Render, ShapedLine, SharedString, UTF16Selection, Window, actions, div, point, prelude::*,
};
use crate::ds::theme::px;
use std::ops::Range;

actions!(field, [Backspace, Delete, DeleteToStart, Left, Right, Up, Down, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Copy, Cut, Commit, Revert]);
actions!(field, [UndoText, RedoText]);

/// The field's keys, held while one has the focus, over the studio's own.
pub fn bind(cx: &mut App) {
    let on = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, on),
        KeyBinding::new("delete", Delete, on),
        KeyBinding::new("cmd-backspace", DeleteToStart, on),
        KeyBinding::new("cmd-z", UndoText, on),
        KeyBinding::new("cmd-shift-z", RedoText, on),
        KeyBinding::new("left", Left, on),
        KeyBinding::new("right", Right, on),
        KeyBinding::new("up", Up, on),
        KeyBinding::new("down", Down, on),
        KeyBinding::new("shift-left", SelectLeft, on),
        KeyBinding::new("shift-right", SelectRight, on),
        KeyBinding::new("cmd-a", SelectAll, on),
        KeyBinding::new("home", Home, on),
        KeyBinding::new("end", End, on),
        KeyBinding::new("cmd-left", Home, on),
        KeyBinding::new("cmd-right", End, on),
        KeyBinding::new("cmd-v", Paste, on),
        KeyBinding::new("cmd-c", Copy, on),
        KeyBinding::new("cmd-x", Cut, on),
        KeyBinding::new("enter", Commit, on),
        KeyBinding::new("escape", Revert, on),
    ]);
}

pub use crate::ds::text_field::events::{Committed, Edited, Reverted};

/// Whether a field has the keys, which the studio's own shortcuts then leave alone.
pub fn typing(window: &Window) -> bool {
    window.context_stack().iter().any(|c| c.contains("Field"))
}

/// `typing` read while a frame is laid out, a field under `root` alone: a window not yet drawn holds no node to look
/// the focus up in, and reading one there panics.
pub fn typing_under(root: &FocusHandle, window: &Window, cx: &App) -> bool {
    !root.is_focused(window) && root.contains_focused(window, cx) && typing(window)
}

pub struct Field {
    pub(crate) focus: FocusHandle,
    pub(crate) text: String,
    /// What the field holds as committed: Escape gives it back, a commit equal to it says nothing.
    held: String,
    pub(crate) placeholder: SharedString,
    pub(crate) selected: Range<usize>,
    reversed: bool,
    pub(crate) marked: Option<Range<usize>>,
    steps: crate::ds::text_field::undo::Steps,
    pub(crate) line: Option<ShapedLine>,
    pub(crate) bounds: Option<Bounds<Pixels>>,
    /// The rows shown, one for a line; past one the text wraps, laid in `wrapped` and scrolled by `scroll`.
    pub(crate) rows: usize,
    pub(crate) wrapped: Vec<lines::Row>,
    pub(crate) scroll: Pixels,
    pub(crate) line_height: Pixels,
    pub(crate) look: lines::Look,
    /// The mark its words call for before them, the text starting a gap after it.
    pub lead: Option<lines::Lead>,
    /// The characters the text holds at most: what a hand types or pastes past it is cut.
    limit: Option<usize>,
    /// A text read, selected and copied, never edited: laid whole, its holder scrolling it.
    pub(crate) read_only: bool,
}

impl Field {
    pub fn new(text: &str, placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Field {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |this, _w, cx| this.commit(cx)).detach();
        let at = text.len();
        let (wrapped, scroll, line_height) = (Vec::new(), px(0.0), px(0.0));
        let (selected, reversed, marked, line, bounds) = (at..at, false, None, None, None);
        let steps = Default::default();
        let (limit, read_only) = (None, false);
        let look = lines::Look::Box;
        let (held, rows, lead) = (text.into(), 1, None);
        Field { focus, text: text.into(), held, placeholder, selected, reversed, marked, steps, line, bounds, rows, wrapped, scroll, line_height, look, lead, limit, read_only }
    }

    /// A field of `rows` rows, its text wrapped.
    pub fn lines(text: &str, placeholder: SharedString, rows: usize, window: &mut Window, cx: &mut Context<Self>) -> Field {
        Field { rows: rows.max(2), ..Field::new(text, placeholder, window, cx) }
    }

    /// A text to read, select and copy, never edited, laid whole in the type of what holds it.
    pub fn to_read(text: &str, placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Field {
        Field { read_only: true, look: lines::Look::Read, ..Field::lines(text, placeholder, 2, window, cx) }
    }

    /// The field holding `chars` characters at most.
    pub fn limited(self, chars: usize) -> Field {
        Field { limit: Some(chars), ..self }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// What the field holds laid anew, unless a hand is typing in it.
    pub fn hold(&mut self, text: &str, window: &Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window) || self.held == text {
            return;
        }
        (self.text, self.held) = (text.into(), text.into());
        self.selected = text.len()..text.len();
        cx.notify();
    }

    /// The whole text replaced and committed, as a script types it.
    pub fn typed(&mut self, text: &str, cx: &mut Context<Self>) {
        self.replace(0..self.text.len(), text, cx);
        self.commit(cx);
    }

    /// A read text laid anew as it grows, focused or not, its selection kept on the same characters once `shed`
    /// bytes have left its front; none past the old text's length.
    pub fn follow(&mut self, text: String, shed: usize, cx: &mut Context<Self>) {
        let at = |i: usize| floor(&text, i.saturating_sub(shed));
        let (start, end) = (at(self.selected.start), at(self.selected.end));
        (self.selected, self.held) = (start..end, text.clone());
        self.text = text;
        cx.notify();
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.take_typed() {
            cx.emit(Committed(text));
        }
        cx.notify();
    }

    /// The text typed since the last commit, now held as committed: what a quit writes before the field could.
    pub fn take_typed(&mut self) -> Option<String> {
        self.marked = None;
        (self.text != self.held).then(|| {
            self.held = self.text.clone();
            self.text.clone()
        })
    }

    pub(crate) fn caret(&self) -> usize {
        if self.reversed { self.selected.start } else { self.selected.end }
    }

    fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selected = at..at;
        self.reversed = false;
        cx.notify();
    }

    fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.reversed { self.selected.start = at } else { self.selected.end = at }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        cx.notify();
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |ch| at + ch.len_utf8())
    }

    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let new = fitted(&self.text, &range, new, self.limit);
        self.steps.record(&self.text, &self.selected, &range, new);
        self.text.replace_range(range.clone(), new);
        self.move_to(range.start + new.len(), cx);
        cx.emit(Edited(self.text.clone()));
    }

    /// The text as it was before the last step (`back`) or after the step undone (`!back`).
    fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some((text, selected)) = self.steps.take(back, self.text.clone(), self.selected.clone()) else { return };
        (self.text, self.selected, self.reversed) = (text, selected, false);
        cx.emit(Edited(self.text.clone()));
        cx.notify();
    }

    fn byte_at(&self, at: usize) -> usize {
        let mut count = 0;
        for (i, ch) in self.text.char_indices() {
            if count >= at {
                return i;
            }
            count += ch.len_utf16();
        }
        self.text.len()
    }

    fn utf16_at(&self, at: usize) -> usize {
        self.text[..at].chars().map(char::len_utf16).sum()
    }

    fn bytes_of(&self, r: &Range<usize>) -> Range<usize> {
        self.byte_at(r.start)..self.byte_at(r.end)
    }

    fn utf16_of(&self, r: &Range<usize>) -> Range<usize> {
        self.utf16_at(r.start)..self.utf16_at(r.end)
    }

    fn down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let at = self.index_for(e.position).unwrap_or(self.text.len());
        if e.modifiers.shift { self.select_to(at, cx) } else { self.move_to(at, cx) }
    }

    /// The caret moved a row up or down, keeping its place across; a line field's goes to its start or end.
    fn row(&mut self, by: f32, cx: &mut Context<Self>) {
        let edge = if by < 0.0 { 0 } else { self.text.len() };
        let lh = self.line_height;
        let to = self.point_for(self.caret()).filter(|_| self.rows > 1).and_then(|p| self.index_for(point(p.x, p.y + lh * (by + 0.5))));
        self.move_to(to.unwrap_or(edge), cx);
    }
}

/// `new` cut to the characters `limit` leaves once `range` of `text` is gone.
fn fitted<'a>(text: &str, range: &Range<usize>, new: &'a str, limit: Option<usize>) -> &'a str {
    let Some(limit) = limit else { return new };
    let room = limit.saturating_sub(text.chars().count() - text[range.clone()].chars().count());
    new.char_indices().nth(room).map_or(new, |(i, _)| &new[..i])
}

/// The character boundary at or before `at` in `text`.
fn floor(text: &str, at: usize) -> usize {
    (0..=at.min(text.len())).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0)
}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.bytes_of(&r);
        actual.replace(self.utf16_of(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.utf16_of(&self.selected), reversed: self.reversed })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.utf16_of(r))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        let range = r.map(|r| self.bytes_of(&r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        self.marked = None;
        self.replace(range, new, cx);
    }

    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, picked: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let range = r.map(|r| self.bytes_of(&r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        if self.read_only {
            return;
        }
        let new = fitted(&self.text, &range, new, self.limit);
        self.text.replace_range(range.clone(), new);
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        let start = self.utf16_at(range.start);
        self.selected = match picked {
            Some(p) => self.bytes_of(&(start + p.start..start + p.end)),
            None => range.start + new.len()..range.start + new.len(),
        };
        cx.notify();
    }

    fn bounds_for_range(&mut self, r: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let range = self.bytes_of(&r);
        let (start, end) = (self.point_for(range.start)?, self.point_for(range.end)?);
        let tall = if self.rows > 1 { self.line_height } else { self.bounds?.size.height };
        Some(Bounds::from_corners(start, point(end.x.max(start.x), end.y + tall)))
    }

    fn character_index_for_point(&mut self, at: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        self.bounds?.localize(&at)?;
        Some(self.utf16_at(self.index_for(at)?))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        div()
            .key_context("Field")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|this, _: &Backspace, _w, cx| {
                let at = this.caret();
                let range = if this.selected.is_empty() { this.before(at)..at } else { this.selected.clone() };
                this.replace(range, "", cx);
            }))
            .on_action(cx.listener(|this, _: &Delete, _w, cx| {
                let at = this.caret();
                let range = if this.selected.is_empty() { at..this.after(at) } else { this.selected.clone() };
                this.replace(range, "", cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteToStart, _w, cx| {
                let at = this.caret();
                let start = this.text[..at].rfind('\n').map_or(0, |i| i + 1);
                this.replace(if this.selected.is_empty() { start..at } else { this.selected.clone() }, "", cx);
            }))
            .on_action(cx.listener(|this, _: &UndoText, _w, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &RedoText, _w, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Left, _w, cx| this.move_to(if this.selected.is_empty() { this.before(this.caret()) } else { this.selected.start }, cx)))
            .on_action(cx.listener(|this, _: &Right, _w, cx| this.move_to(if this.selected.is_empty() { this.after(this.caret()) } else { this.selected.end }, cx)))
            .on_action(cx.listener(|this, _: &Up, _w, cx| this.row(-1.0, cx)))
            .on_action(cx.listener(|this, _: &Down, _w, cx| this.row(1.0, cx)))
            .on_action(cx.listener(|this, _: &SelectLeft, _w, cx| this.select_to(this.before(this.caret()), cx)))
            .on_action(cx.listener(|this, _: &SelectRight, _w, cx| this.select_to(this.after(this.caret()), cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _w, cx| {
                this.move_to(0, cx);
                this.select_to(this.text.len(), cx);
            }))
            .on_action(cx.listener(|this, _: &Home, _w, cx| this.move_to(0, cx)))
            .on_action(cx.listener(|this, _: &End, _w, cx| this.move_to(this.text.len(), cx)))
            .on_action(cx.listener(|this, _: &Copy, _w, cx| cx.write_to_clipboard(ClipboardItem::new_string(this.text[this.selected.clone()].to_string()))))
            .on_action(cx.listener(|this, _: &Cut, _w, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(this.text[this.selected.clone()].to_string()));
                this.replace(this.selected.clone(), "", cx);
            }))
            .on_action(cx.listener(|this, _: &Paste, _w, cx| {
                // A line field turns a paste's line breaks into spaces; a field of rows keeps them.
                let pasted = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default().replace("\r\n", "\n").replace('\r', "\n");
                let pasted = if this.rows > 1 { pasted } else { pasted.replace('\n', " ") };
                this.replace(this.selected.clone(), &pasted, cx);
            }))
            .on_action(cx.listener(|this, _: &Commit, window, cx| match this.rows {
                1 => {
                    this.commit(cx);
                    window.blur(cx);
                }
                _ => this.replace(this.selected.clone(), "\n", cx),
            }))
            .on_action(cx.listener(|this, _: &Revert, window, cx| {
                this.text = this.held.clone();
                this.move_to(this.text.len(), cx);
                window.blur(cx);
                cx.emit(Reverted);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Field::down))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                // A press dragged across the text selects what it passes.
                if e.pressed_button == Some(MouseButton::Left) && this.focus.is_focused(window) && let Some(at) = this.index_for(e.position) {
                    this.select_to(at, cx);
                }
            }))
            .w_full()
            .map(|d| lines::dressed(d, self.look, focused, self.rows))
            .children(self.lead.as_ref().and_then(|lead| lead(&self.text, cx)))
            .gap(px(crate::ds::theme::SPACE_XS))
            .map(|d| match self.rows {
                1 => d.child(line::Line { field: cx.entity() }),
                _ => d.child(lines::Lines { field: cx.entity() }),
            })
    }
}

#[cfg(test)]
mod tests;
