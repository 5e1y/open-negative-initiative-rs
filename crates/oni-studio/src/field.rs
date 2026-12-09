//! A text field as the app's: a line typed, the input method's marked text included, its caret and selection drawn;
//! Return or the focus leaving commits it, Escape gives back what it held. GPUI offers none, so the studio draws its own.

use crate::theme::{self, c};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, PaintQuad, Pixels, Render, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill, point, prelude::*, px, relative, size,
};
use std::ops::Range;

actions!(field, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Copy, Cut, Commit, Revert]);

/// The field's keys, held while one has the focus, over the studio's own.
pub fn bind(cx: &mut App) {
    let on = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, on),
        KeyBinding::new("delete", Delete, on),
        KeyBinding::new("left", Left, on),
        KeyBinding::new("right", Right, on),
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

/// The text a field committed, which differs from what it held.
pub struct Committed(pub String);

pub struct Field {
    focus: FocusHandle,
    text: String,
    /// What the field holds as committed: Escape gives it back, a commit equal to it says nothing.
    held: String,
    placeholder: SharedString,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
}

impl EventEmitter<Committed> for Field {}

/// The text as a hand changes it, before any commit: a search follows it as it rests.
pub struct Edited(pub String);

impl EventEmitter<Edited> for Field {}

impl Field {
    pub fn new(text: &str, placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Field {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |this, _w, cx| this.commit(cx)).detach();
        let at = text.len();
        Field { focus, text: text.into(), held: text.into(), placeholder, selected: at..at, reversed: false, marked: None, line: None, bounds: None }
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

    pub fn focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// The whole text replaced and committed, as a script types it.
    pub fn typed(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = text.into();
        cx.emit(Edited(self.text.clone()));
        self.commit(cx);
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        self.marked = None;
        if self.text != self.held {
            self.held = self.text.clone();
            cx.emit(Committed(self.text.clone()));
        }
        cx.notify();
    }

    fn caret(&self) -> usize {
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
        self.text.replace_range(range.clone(), new);
        self.move_to(range.start + new.len(), cx);
        cx.emit(Edited(self.text.clone()));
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
        let at = match (&self.line, self.bounds) {
            (Some(line), Some(b)) => line.closest_index_for_x(e.position.x - b.left()),
            _ => self.text.len(),
        };
        if e.modifiers.shift { self.select_to(at, cx) } else { self.move_to(at, cx) }
    }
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
        self.text.replace_range(range.clone(), new);
        self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        let start = self.utf16_at(range.start);
        self.selected = match picked {
            Some(p) => self.bytes_of(&(start + p.start..start + p.end)),
            None => range.start + new.len()..range.start + new.len(),
        };
        cx.notify();
    }

    fn bounds_for_range(&mut self, r: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let range = self.bytes_of(&r);
        Some(Bounds::from_corners(point(bounds.left() + line.x_for_index(range.start), bounds.top()), point(bounds.left() + line.x_for_index(range.end), bounds.bottom())))
    }

    fn character_index_for_point(&mut self, at: gpui::Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let local = self.bounds?.localize(&at)?;
        Some(self.utf16_at(self.line.as_ref()?.closest_index_for_x(local.x)))
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let edge = if focused { theme::ACCENT } else { theme::SEPARATOR };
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
            .on_action(cx.listener(|this, _: &Left, _w, cx| this.move_to(if this.selected.is_empty() { this.before(this.caret()) } else { this.selected.start }, cx)))
            .on_action(cx.listener(|this, _: &Right, _w, cx| this.move_to(if this.selected.is_empty() { this.after(this.caret()) } else { this.selected.end }, cx)))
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
                // One line: a paste's line breaks become spaces.
                let pasted = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default().replace(['\n', '\r'], " ");
                this.replace(this.selected.clone(), &pasted, cx);
            }))
            .on_action(cx.listener(|this, _: &Commit, window, cx| {
                this.commit(cx);
                window.blur(cx);
            }))
            .on_action(cx.listener(|this, _: &Revert, window, cx| {
                this.text = this.held.clone();
                this.move_to(this.text.len(), cx);
                window.blur(cx);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Field::down))
            .w_full()
            .h(px(26.0))
            .px(px(theme::SPACE_SM))
            .flex()
            .items_center()
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .border_1()
            .border_color(c(edge))
            .text_size(px(theme::LABEL_SIZE))
            .text_color(c(theme::TEXT))
            .child(Line { field: cx.entity() })
    }
}

/// The field's line: its text shaped, the selection behind it and the caret while it has the focus.
struct Line {
    field: Entity<Field>,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = (ShapedLine, Option<PaintQuad>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let field = self.field.read(cx);
        let style = window.text_style();
        let (shown, ink) = if field.text.is_empty() { (field.placeholder.to_string(), c(theme::TEXT_TERTIARY)) } else { (field.text.clone(), style.color) };
        let run = TextRun { len: shown.len(), font: style.font(), color: ink, background_color: None, underline: None, strikethrough: None };
        let runs = match field.marked.clone().filter(|_| !field.text.is_empty()) {
            Some(m) => {
                let underline = Some(UnderlineStyle { color: Some(ink), thickness: px(1.0), wavy: false });
                let parts = [run.len.min(m.start), m.end - m.start, shown.len() - m.end];
                let mut runs = vec![TextRun { len: parts[0], ..run.clone() }, TextRun { len: parts[1], underline, ..run.clone() }, TextRun { len: parts[2], ..run }];
                runs.retain(|r| r.len > 0);
                runs
            }
            None => vec![run],
        };
        let line = window.text_system().shape_line(shown.into(), style.font_size.to_pixels(window.rem_size()), &runs, None);
        let x = |i: usize| b.left() + if field.text.is_empty() { px(0.0) } else { line.x_for_index(i) };
        let mark = if field.selected.is_empty() {
            fill(Bounds::new(point(x(field.caret()), b.top()), size(px(1.5), b.size.height)), c(theme::ACCENT))
        } else {
            fill(Bounds::from_corners(point(x(field.selected.start), b.top()), point(x(field.selected.end), b.bottom())), c(theme::SELECTION))
        };
        (line, Some(mark))
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, b: Bounds<Pixels>, _: &mut (), (line, mark): &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(b, self.field.clone()), cx);
        if let Some(m) = mark.take().filter(|_| focus.is_focused(window)) {
            window.paint_quad(m);
        }
        let _ = line.paint(b.origin, window.line_height(), gpui::TextAlign::Left, None, window, cx);
        let line = line.clone();
        self.field.update(cx, |f, _| {
            f.line = Some(line);
            f.bounds = Some(b);
        });
    }
}
