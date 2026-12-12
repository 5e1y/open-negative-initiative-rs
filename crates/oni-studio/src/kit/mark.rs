//! The Lens DB's mark as its contract credits it: the aperture, its disc in the ink cut by the ground's blades, beside
//! its name in capitals; the disc alone beside a name it gives; and the offer's pair under ONI's logo.

use crate::ds::{self, geom};
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{Context, Div, FontWeight, ImageSource, InteractiveElement, ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, div, img, svg};
use oni_i18n::tr;
use std::cell::RefCell;
use std::sync::Arc;

/// The mark, its aperture `size` high and its name `word` large, `lead`'s words before it where it credits the
/// catalogue; a press opens The Lens DB's site, `id` naming it for a script's click.
pub fn mark(id: &str, (size, word): (f32, f32), lead: Option<&str>, cx: &Context<Studio>) -> Stateful<Div> {
    let aperture = img(ImageSource::Image(aperture(theme::TEXT))).size(px(size)).flex_none();
    let name = div().text_size(px(word)).font_weight(FontWeight::BOLD).text_color(c(theme::TEXT)).whitespace_nowrap().child(tr("THE LENS DB"));
    let (credited, lead) = (lead.is_some(), lead.map(|words| ds::caption(words.to_string()).whitespace_nowrap()));
    let mark = div().id(SharedString::from(id.to_string())).relative().flex().items_center().gap(px((size / 3.0).round())).cursor_pointer();
    let mark = mark.children(lead).child(aperture).child(name).child(geom::probe(id.to_string()));
    let mark = mark.role(Role::Button).aria_label(spoken_mark(credited));
    mark.on_click(cx.listener(|s, _e, _w, _cx| s.kit_page(|service| service.page(&service.site))))
}

/// What a reader says of the mark: the catalogue's credit where it credits it, else The Lens DB's name.
fn spoken_mark(credited: bool) -> &'static str {
    if credited { tr("Catalogue provided by The Lens DB") } else { tr("The Lens DB") }
}

/// ONI × The Lens DB: ONI's logo, a large light × under it, then The Lens DB's mark as tall as the logo's letters.
pub fn pair(cx: &Context<Studio>) -> Div {
    let (w, h) = theme::SPLASH_LOGO;
    let logo = svg().path("icons/oni-logo.svg").w(px((theme::TLDB_PAIR_LOGO * w / h).round())).h(px(theme::TLDB_PAIR_LOGO)).text_color(c(theme::TEXT));
    let logo = div().id("oni-logo").role(Role::Image).aria_label(tr("ONI")).child(logo);
    let times = div().text_size(px(theme::TLDB_TIMES)).font_weight(FontWeight::EXTRA_LIGHT).text_color(c(theme::TEXT_TERTIARY)).child("×");
    let mark = mark("tldb-pair", (theme::TLDB_PAIR, theme::TLDB_PAIR_WORD), None, cx);
    div().flex().flex_col().items_center().gap(px(theme::SPACE_XS)).child(logo).child(times).child(mark)
}

/// The aperture in the theme's inks as the appearance lays them, the disc in `ink` and the blades in the panel's,
/// drawn once for each ink and appearance.
fn aperture(ink: theme::Colour) -> Arc<gpui::Image> {
    let code = |token: theme::Colour| {
        let v = gpui::Rgba::from(c(token));
        let byte = |x: f32| (x * 255.0).round() as u8;
        (format!("#{:02x}{:02x}{:02x}", byte(v.r), byte(v.g), byte(v.b)), v.a)
    };
    let ((ink, alpha), (ground, _)) = (code(ink), code(theme::PANEL));
    let key = format!("{ink}{alpha}{ground}");
    thread_local! {
        static MARKS: RefCell<Vec<(String, Arc<gpui::Image>)>> = const { RefCell::new(Vec::new()) };
    }
    MARKS.with_borrow_mut(|marks| match marks.iter().find(|(laid, _)| *laid == key) {
        Some((_, image)) => image.clone(),
        None => {
            let svg = include_str!("../../resources/tldb-mark.svg").replace("{ink-opacity}", &format!("{alpha:.3}"));
            let svg = svg.replace("{ink}", &ink).replace("{ground}", &ground);
            let image = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, svg.into_bytes()));
            marks.push((key, image.clone()));
            image
        }
    })
}

/// The disc beside a name The Lens DB gives: the aperture in the secondary ink.
pub fn tldb_disc() -> Arc<gpui::Image> {
    aperture(theme::TEXT_SECONDARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader hears the credit where the mark credits the catalogue; twin: the mark alone says the name alone.
    #[test]
    fn a_credited_mark_says_whose_catalogue_it_is() {
        assert_eq!(spoken_mark(true), "Catalogue provided by The Lens DB");
        assert_eq!(spoken_mark(false), "The Lens DB");
    }
}
