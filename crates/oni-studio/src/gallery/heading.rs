//! A band's heading over its photos: its roll's folder before its name, either cut short told whole under the hand, and
//! a double click typing over the name, which renames the roll's folder on the disk as the library's Rename… does.

use crate::ds::text_field::lines::Look;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told};
use crate::gallery::grid::Laid;
use crate::studio::Studio;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, TextRun, Window, div, prelude::*};
use oni_i18n::tr;

/// A heading's words whole, its folder before its name.
pub fn whole(title: &str, trail: &str) -> String {
    if trail.is_empty() { title.to_string() } else { format!("{trail} / {title}") }
}

/// Whether words `wide` points wide are cut in `room` points.
pub fn cut(wide: f32, room: f32) -> bool {
    wide > room + 0.5
}

/// Words' width in the titles' face.
fn width_of(words: &str, window: &Window) -> f32 {
    let font = gpui::Font { weight: FontWeight::BLACK, ..gpui::font(crate::wrapped::view::DISPLAY) };
    let run = TextRun { len: words.len(), font, color: c(theme::TEXT), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().layout_line(words, px(theme::HEADING_SIZE), &[run], None).width)
}

impl Studio {
    /// Band `b`'s heading at its place on the scroll `top`, or `pinned` at the top edge on the canvas's ground.
    pub(crate) fn band_heading(&self, laid: &Laid, b: usize, top: f32, pinned: bool, window: &Window, cx: &Context<Self>) -> AnyElement {
        let (band, m) = (&laid.layout.bands[b], laid.layout.metrics);
        let (title, trail) = laid.headings[b].clone();
        let at = laid.layout.pinned(top).filter(|_| pinned).map_or(band.top, |(_, y)| y);
        let id = SharedString::from(format!("band-{b}{}", if pinned { "-pinned" } else { "" }));
        let row = div().id(id.clone()).absolute().left_0().right_0().top(px((at - top).round())).h(px(m.header)).px(px(m.margin));
        let row = row.flex().items_end().overflow_hidden().whitespace_nowrap().when(pinned, |d| d.bg(c(theme::CANVAS)));
        let folder = self.band_folder(laid, b);
        if let Some(field) = self.band_field(folder.as_deref()) {
            return row.child(div().flex_1().child(field)).into_any_element();
        }
        let room = laid.layout.width - 2.0 * m.margin;
        let words = whole(&title, &trail);
        let above = (!trail.is_empty()).then(|| ds::title(format!("{trail} / ")).text_color(c(theme::TEXT_SECONDARY)).min_w_0().text_ellipsis());
        let row = row.children(above).child(ds::title(title).min_w_0().text_ellipsis()).child(crate::ds::geom::probe(id.to_string()));
        let row = match folder {
            Some(folder) => row.on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.click_count() == 2 {
                    this.rename_band(folder.clone(), window, cx);
                }
            })),
            None => row,
        };
        if cut(width_of(&words, window), room) { row.told(words).into_any_element() } else { row.into_any_element() }
    }

    /// The folder band `b` shows, which its heading renames.
    fn band_folder(&self, laid: &Laid, b: usize) -> Option<String> {
        self.heading_renames(*laid.order.get(laid.layout.bands.get(b)?.start)?)
    }

    /// The folder a heading over photo `first` renames, the roll's or the one shown; none in a project or the ONI Trash,
    /// whose photos lie anywhere.
    pub fn heading_renames(&self, first: usize) -> Option<String> {
        if self.projects.showing.is_some() || self.gallery.trash_open {
            return None;
        }
        self.paths.get(first).map(|p| oni_library::paths::parent(p))
    }

    /// The field typed in over the heading of `folder`'s band while it is renamed there.
    fn band_field(&self, folder: Option<&str>) -> Option<gpui::Entity<crate::ds::text_field::Field>> {
        let (open, field) = self.gallery.sides.nav.as_ref()?.renaming.as_ref()?;
        (Some(open.as_str()) == folder && Some(field.entity_id()) == self.gallery.band_field).then(|| field.clone())
    }

    /// The band's name open to type over its heading: Return or a press elsewhere renames its folder, Escape leaves it.
    pub fn rename_band(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_folder(folder, window, cx);
        let Some((_, field)) = self.gallery.sides.nav.as_ref().and_then(|n| n.renaming.clone()) else { return };
        field.update(cx, |f, _| (f.look, f.placeholder) = (Look::Title, tr("Roll name").into()));
        self.gallery.band_field = Some(field.entity_id());
    }

    /// Whether the library's row of `path` gives its field to the band renamed over the gallery.
    pub fn band_renames(&self, field: &gpui::Entity<crate::ds::text_field::Field>) -> bool {
        self.gallery.band_field == Some(field.entity_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_reads_its_folder_before_its_name_and_is_told_whole_only_when_cut() {
        assert_eq!(whole("Roll 2", "2024"), "2024 / Roll 2");
        assert_eq!(whole("Roll 2", ""), "Roll 2");
        assert!(cut(301.0, 300.0));
        // Twins: words that fit, or reach the edge, are not told again.
        assert!(!cut(300.0, 300.0));
        assert!(!cut(120.0, 300.0));
    }
}
