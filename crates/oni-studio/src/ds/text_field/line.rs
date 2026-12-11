//! A one-row field's line: its text shaped, the selection and caret drawn over it.

use super::Field;
use crate::ds::theme::{self, c, px};
use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, LayoutId, PaintQuad, Pixels,
    ShapedLine, Style, TruncateFrom, Window, fill, point, relative, size,
};

/// The field's line: its text shaped, the selection behind it and the caret while it has the focus; out of focus, a
/// text wider than the field ends on an ellipsis.
pub struct Line {
    pub field: Entity<Field>,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = (ShapedLine, ShapedLine, Option<PaintQuad>, Bounds<Pixels>);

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
        let (shown, runs) = field.shown(&style);
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(shown.clone().into(), font_size, &runs, None);
        // The whole line stays the one a press places the caret on, the field then showing it whole.
        let painted = if line.width <= b.size.width || field.focus.is_focused(window) {
            line.clone()
        } else {
            let mut wrapper = window.text_system().line_wrapper(style.font(), font_size);
            let (cut, cut_runs) = wrapper.truncate_line(shown.into(), b.size.width, "…", &runs, TruncateFrom::End);
            window.text_system().shape_line(cut, font_size, &cut_runs, None)
        };
        // A bare field sits inside another face, its text centred there as the date's boxes and a value's figure are.
        let lead = if field.look == crate::ds::text_field::lines::Look::Bare { ((b.size.width - painted.width) / 2.0).max(px(0.0)) } else { px(0.0) };
        let b = Bounds { origin: point(b.left() + lead, b.top()), size: size(b.size.width - lead, b.size.height) };
        let x = |i: usize| b.left() + if field.text.is_empty() { px(0.0) } else { line.x_for_index(i) };
        let mark = if field.selected.is_empty() {
            fill(Bounds::new(point(x(field.caret()), b.top()), size(px(2.0), b.size.height)), c(theme::ACCENT))
        } else {
            fill(Bounds::from_corners(point(x(field.selected.start), b.top()), point(x(field.selected.end), b.bottom())), c(theme::SELECTION))
        };
        (painted, line, Some(mark), b)
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, _: Bounds<Pixels>, _: &mut (), state: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let (painted, line, mark, b) = state;
        let b = *b;
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(b, self.field.clone()), cx);
        if let Some(m) = mark.take().filter(|_| focus.is_focused(window)) {
            window.paint_quad(m);
        }
        let _ = painted.paint(b.origin, window.line_height(), gpui::TextAlign::Left, None, window, cx);
        let line = line.clone();
        self.field.update(cx, |f, _| {
            f.line = Some(line);
            f.bounds = Some(b);
        });
    }
}
