//! The field as laid: its keys, its presses and its rows.

use super::*;
use gpui::{ClipboardItem, CursorStyle, MouseButton, MouseMoveEvent, MouseUpEvent, Render, div};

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
                    crate::ds::keycap::focus::give_back(window, cx);
                }
                _ => this.replace(this.selected.clone(), "\n", cx),
            }))
            .on_action(cx.listener(|this, _: &Revert, window, cx| {
                this.text = this.held.clone();
                this.move_to(this.text.len(), cx);
                crate::ds::keycap::focus::give_back(window, cx);
                cx.emit(Reverted);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Field::down))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _w, _cx| this.entering = false))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                // A press dragged across the text selects what it passes, but the press that entered the field.
                if e.pressed_button == Some(MouseButton::Left) && !this.entering && this.focus.is_focused(window) && let Some(at) = this.index_for(e.position) {
                    this.select_to(at, cx);
                }
            }))
            .w_full()
            .map(|d| lines::dressed(d, self.look, focused, self.rows))
            .when(!self.read_only, |d| d.child(crate::ds::keycap::focus::field_stop(self.focus.clone(), lines::ring_radius(self.look))))
            .children(self.lead.as_ref().and_then(|lead| lead(&self.text, cx)))
            .gap(px(crate::ds::theme::SPACE_XS))
            .map(|d| match self.rows {
                1 => d.child(line::Line { field: cx.entity() }),
                _ => d.child(lines::Lines { field: cx.entity() }),
            })
    }
}
