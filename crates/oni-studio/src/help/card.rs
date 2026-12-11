//! A help mark's card: the block's demo, square, over its note, then Learn more, which opens the manual's section on
//! it; the card stands while the hand rests on its mark or on it.

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use gpui::{Context, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render, StatefulInteractiveElement, Styled, StyledImage, div, img};
use oni_i18n::tr;
use std::cell::RefCell;

/// What a mark's card shows: the block's title in English, its note as shown, and the manual page it stands on.
#[derive(Clone)]
pub struct Card {
    pub subject: &'static str,
    pub note: gpui::SharedString,
    pub page: Option<&'static str>,
}

thread_local! {
    static ASKED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The section a scripted run's Learn more asked, which a check reads in place of a browser opened.
pub fn asked() -> Option<String> {
    ASKED.with(|a| a.borrow().clone())
}

fn learn(subject: &str, page: Option<&str>) {
    let url = oni_engine::manual::of_mark(subject, page);
    match std::env::var_os("ONI_STUDIO_STEPS") {
        Some(_) => ASKED.with(|a| *a.borrow_mut() = Some(url)),
        None => oni_engine::system::open_url(&url),
    }
}

impl Render for Card {
    fn render(&mut self, _w: &mut gpui::Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let side = px(theme::HELP_CARD - 2.0 * theme::SPACE_MD);
        let demo = crate::help::demos::clip(self.subject).map(|clip| {
            div().size(side).flex_none().rounded(theme::radius_badge()).overflow_hidden().bg(c(theme::TILE)).child(img(clip).size_full().object_fit(ObjectFit::Cover))
        });
        let (subject, page) = (self.subject, self.page);
        let words = div().text_color(c(theme::TEXT)).child(tr("Learn more"));
        let link = div().id("learn-more").flex().items_center().gap(px(theme::SPACE_XS)).cursor_pointer().child(words);
        let link = link.child(icon("arrow-up-right", theme::LINK_ARROW, theme::TEXT_TERTIARY)).child(probe("learn-more"));
        let link = link.on_click(move |_e, _w, _cx| learn(subject, page));
        let card = div().w(px(theme::HELP_CARD)).p(px(theme::SPACE_MD)).flex().flex_col().gap(px(theme::SPACE_MD)).rounded(theme::radius_card());
        let card = card.bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SEPARATOR)).font_family(theme::FAMILY).text_size(px(theme::BODY_SIZE));
        card.text_color(c(theme::TEXT_SECONDARY)).children(demo).child(div().child(self.note.clone())).child(link).child(probe("help-card"))
    }
}
