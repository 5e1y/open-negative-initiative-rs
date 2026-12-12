//! A field of several lines: its text wrapped at the field's width, Return breaking a line, the caret kept in sight
//! once the text grows past the rows shown.

use crate::ds::text_field::Field;
use crate::ds::theme::{self, c};
use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId, LayoutId,
    PaintQuad, Pixels, Point, SharedString, Size, Style, TextAlign, TextRun, TextStyle, UnderlineStyle, WrappedLine,
    Window, fill, point, relative, size,
};
use crate::ds::theme::px;

/// One line between two breaks, wrapped: where it starts in the text and how far down it lies.
pub struct Row {
    pub start: usize,
    pub top: Pixels,
    pub line: WrappedLine,
}

/// Where `at` lies from the text's top left, in `rows` laid `lh` a line.
pub fn spot(rows: &[Row], at: usize, lh: Pixels) -> Point<Pixels> {
    let Some(r) = rows.iter().rev().find(|r| r.start <= at) else { return Point::default() };
    let p = r.line.position_for_index(at - r.start, lh).unwrap_or_default();
    point(p.x, r.top + p.y)
}

/// The text's index nearest `p`, from the text's top left.
pub fn index_at(rows: &[Row], p: Point<Pixels>, lh: Pixels) -> usize {
    let Some(r) = rows.iter().rev().find(|r| r.top <= p.y).or(rows.first()) else { return 0 };
    let height = f32::from(r.line.size(lh).height);
    let local = point(p.x, gpui::px(f32::from(p.y - r.top).clamp(0.0, (height - 1.0).max(0.0))));
    r.start + r.line.closest_index_for_position(local, lh).unwrap_or_else(|i| i)
}

impl Field {
    /// The text's index nearest a point of the window.
    pub(crate) fn index_for(&self, at: Point<Pixels>) -> Option<usize> {
        let b = self.bounds?;
        // An empty field lays its placeholder, whose indices are not the text's.
        if self.text.is_empty() {
            return Some(0);
        }
        match self.rows {
            1 => Some(self.line.as_ref()?.closest_index_for_x(at.x - b.left())),
            _ => Some(index_at(&self.wrapped, point(at.x - b.left(), at.y - b.top() + self.scroll), self.line_height)),
        }
    }

    /// What the field shows, its placeholder while empty, and its runs, the input method's marked text underlined.
    pub(crate) fn shown(&self, style: &TextStyle) -> (String, Vec<TextRun>) {
        let (shown, ink) = if self.text.is_empty() { (self.placeholder.to_string(), c(theme::TEXT_SECONDARY)) } else { (self.text.clone(), style.color) };
        let run = TextRun { len: shown.len(), font: style.font(), color: ink, background_color: None, underline: None, strikethrough: None };
        let runs = match self.marked.clone().filter(|_| !self.text.is_empty()) {
            Some(m) => {
                let underline = Some(UnderlineStyle { color: Some(ink), thickness: px(1.0), wavy: false });
                let parts = [run.len.min(m.start), m.end - m.start, shown.len() - m.end];
                let mut runs = vec![TextRun { len: parts[0], ..run.clone() }, TextRun { len: parts[1], underline, ..run.clone() }, TextRun { len: parts[2], ..run }];
                runs.retain(|r| r.len > 0);
                runs
            }
            None => vec![run],
        };
        (shown, runs)
    }

    /// Where the text's index `at` lies in the window, at the top of its row.
    pub(crate) fn point_for(&self, at: usize) -> Option<Point<Pixels>> {
        let b = self.bounds?;
        match self.rows {
            1 => Some(point(b.left() + self.line.as_ref()?.x_for_index(at), b.top())),
            _ => Some(b.origin + spot(&self.wrapped, at, self.line_height) - point(px(0.0), self.scroll)),
        }
    }
}

/// The field's lines: its text wrapped, the selection behind it and the caret while it has the focus.
pub struct Lines {
    pub field: Entity<Field>,
}

pub struct Laid {
    rows: Vec<Row>,
    marks: Vec<PaintQuad>,
    scroll: Pixels,
}

impl Element for Lines {
    type RequestLayoutState = ();
    type PrepaintState = Laid;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let field = self.field.read(cx);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        if !field.read_only {
            style.size.height = (window.line_height() * field.rows as f32).into();
            return (window.request_layout(style, [], cx), ());
        }
        // A read text is as tall as its rows wrapped at the width it is given.
        let (text_style, lh) = (window.text_style(), window.line_height());
        let (shown, runs) = field.shown(&text_style);
        let (shown, size_of) = (SharedString::from(shown), text_style.font_size.to_pixels(window.rem_size()));
        let measured = move |known: Size<Option<Pixels>>, given: Size<AvailableSpace>, window: &mut Window, _: &mut App| {
            let width = known.width.or(match given.width { AvailableSpace::Definite(w) => Some(w), _ => None });
            let lines = window.text_system().shape_text(shown.clone(), size_of, &runs, width, None).unwrap_or_default();
            size(width.unwrap_or_default(), lines.iter().fold(px(0.0), |tall, l| tall + l.size(lh).height))
        };
        (window.request_measured_layout(style, measured), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Laid {
        let field = self.field.read(cx);
        let (style, lh) = (window.text_style(), window.line_height());
        let (shown, runs) = field.shown(&style);
        let size_of = style.font_size.to_pixels(window.rem_size());
        let lines = window.text_system().shape_text(shown.into(), size_of, &runs, Some(b.size.width), None).unwrap_or_default();
        let (mut rows, mut start, mut top) = (Vec::new(), 0, px(0.0));
        for line in lines {
            let (len, height) = (line.len(), line.size(lh).height);
            rows.push(Row { start, top, line });
            (start, top) = (start + len + 1, top + height);
        }
        let at = |i: usize| if field.text.is_empty() { Point::default() } else { spot(&rows, i, lh) };
        let caret = at(field.caret());
        let mut scroll = field.scroll;
        if caret.y < scroll {
            scroll = caret.y;
        } else if caret.y + lh > scroll + b.size.height {
            scroll = caret.y + lh - b.size.height;
        }
        let o = point(b.left(), b.top() - scroll);
        let marks = if field.selected.is_empty() {
            // A read text shows no caret, only what is selected.
            (!field.read_only).then(|| fill(Bounds::new(o + caret, size(px(2.0), lh)), c(theme::ACCENT))).into_iter().collect()
        } else {
            let (s, e, ink) = (at(field.selected.start), at(field.selected.end), c(theme::SELECTION));
            let band = |from: Point<Pixels>, to: Point<Pixels>| fill(Bounds::from_corners(o + from, o + to), ink);
            match s.y == e.y {
                true => vec![band(s, point(e.x, e.y + lh))],
                false => vec![band(s, point(b.size.width, s.y + lh)), band(point(px(0.0), s.y + lh), point(b.size.width, e.y)), band(point(px(0.0), e.y), point(e.x, e.y + lh))],
            }
        };
        Laid { rows, marks, scroll }
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, b: Bounds<Pixels>, _: &mut (), laid: &mut Laid, window: &mut Window, cx: &mut App) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(b, self.field.clone()), cx);
        let lh = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
            if focus.is_focused(window) {
                laid.marks.drain(..).for_each(|m| window.paint_quad(m));
            }
            for r in &laid.rows {
                let _ = r.line.paint(point(b.left(), b.top() - laid.scroll + r.top), lh, TextAlign::Left, Some(b), window, cx);
            }
        });
        let (rows, scroll) = (std::mem::take(&mut laid.rows), laid.scroll);
        self.field.update(cx, |f, _| {
            (f.wrapped, f.scroll, f.line_height, f.bounds) = (rows, scroll, lh, Some(b));
        });
    }
}

/// How a field sits: boxed on a key's face, a title typed over, a column's well, or bare inside another face.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Box,
    Title,
    Well,
    /// A well whose owner lays a menu's chevron at its right end, its text kept clear of it.
    Menu,
    Bare,
    /// A text read in place, unframed, in the face and size of what holds it.
    Read,
}

/// What a field lays before its words, asked of them at each frame: The Lens DB's disc on a name it gives.
pub type Lead = std::rc::Rc<dyn Fn(&str, &App) -> Option<gpui::AnyElement>>;

/// The corner the keyboard's ring rounds a field of `look` at; none for a field read, or laid inside another's face.
pub fn ring_radius(look: Look) -> Option<Pixels> {
    match look {
        Look::Box | Look::Title => Some(theme::radius_badge()),
        Look::Well | Look::Menu => Some(theme::radius_card()),
        Look::Bare | Look::Read => None,
    }
}

/// The field's frame for its look, its edge lit by the focus inside the keyboard's ring.
pub fn dressed(d: gpui::Div, look: Look, focused: bool, rows: usize) -> gpui::Div {
    use gpui::{FontWeight, Styled, prelude::FluentBuilder, px, transparent_black};
    let edge = if focused { c(theme::FIELD_RIM) } else { transparent_black() };
    let framed = |d: gpui::Div| {
        let d = if rows > 1 { d.py(px(theme::SPACE_XS)) } else { d.h(px(26.0)) };
        d.flex().items_center().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).border_1()
    };
    let d = if look == Look::Read { d } else { framed(d) };
    match look {
        Look::Read => d,
        Look::Box => d.px(px(theme::SPACE_SM)).rounded(theme::radius_badge()).bg(c(theme::KEYCAP)).border_color(c(if focused { theme::FIELD_RIM } else { theme::SEPARATOR })),
        Look::Well | Look::Menu => {
            let d = d.h(px(theme::WELL)).px(px(theme::SPACE_MD)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).border_color(edge);
            d.when(look == Look::Menu, |d| d.pr(px(theme::SPACE_MD + theme::CHEVRON + theme::SPACE_XS)))
        }
        Look::Title => {
            let d = d.h(px(28.0)).px(px(theme::SPACE_XS)).rounded(theme::radius_badge()).border_color(edge).font_family(crate::wrapped::view::DISPLAY);
            d.font_weight(FontWeight::BLACK).text_size(px(theme::HEADING_SIZE))
        }
        Look::Bare => d.h(px(28.0)).border_color(transparent_black()),
    }
}
