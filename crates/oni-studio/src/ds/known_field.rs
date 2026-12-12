//! A combobox: a field typed as any, whose list of what ONI knows drops under it once it is clicked into or from the
//! chevron at its end: the Kit's pieces as their cards, the names known, then a line that opens a search.

use crate::ds::Told;
use crate::ds::geom;
use crate::ds::icons::icon;
use crate::ds::marks::tag;
use crate::ds::menu::{self, Line};
use crate::ds::text_field::Field;
use crate::ds::theme::{self, c, px};
use gpui::{
    AnyElement, App, Entity, Focusable, Image, ImageSource, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div, img, point, prelude::FluentBuilder,
};
use std::rc::Rc;
use std::sync::Arc;

/// The disc beside a name The Lens DB gives, as tall as the name's capitals.
const DISC: f32 = 12.0;

/// A piece as the list shows it: its name, a badge such as its default's, what tells it from its kin, and the photos
/// naming it once counted.
pub struct Card {
    pub name: SharedString,
    pub badge: Option<SharedString>,
    pub detail: SharedString,
    pub photos: Option<SharedString>,
}

/// What the list offers: the cards, the names, the line it shows while it knows neither and the words under that line,
/// and the words of its last line, which opens a search.
#[derive(Default)]
pub struct Offer {
    pub cards: Vec<Card>,
    pub names: Vec<SharedString>,
    pub none: Option<(SharedString, SharedString)>,
    pub search: Option<SharedString>,
}

type Hand = Rc<dyn Fn(&(), &mut Window, &mut App)>;
type Picked = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The field in its well with a chevron at its end, its list dropped under it while `open` names the opening shown;
/// `id` names the well and, after it, each card, name and the search's line for a script's click.
#[derive(IntoElement)]
pub struct KnownField {
    id: SharedString,
    field: Entity<Field>,
    offer: Offer,
    open: Option<u64>,
    disc: Option<Arc<Image>>,
    help: SharedString,
    dropped: Option<Hand>,
    closed: Option<Hand>,
    picked: Option<Picked>,
    searched: Option<Hand>,
}

pub fn known_field(id: impl Into<SharedString>, field: Entity<Field>, offer: Offer) -> KnownField {
    let id = id.into();
    KnownField { id, field, offer, open: None, disc: None, help: SharedString::default(), dropped: None, closed: None, picked: None, searched: None }
}

impl KnownField {
    /// The list dropped, `serial` naming its opening so its fade plays once; none closed.
    pub fn open(mut self, serial: Option<u64>) -> Self {
        self.open = serial;
        self
    }

    /// The Lens DB's disc, before each card and the search's line.
    pub fn disc(mut self, disc: Arc<Image>) -> Self {
        self.disc = Some(disc);
        self
    }

    /// The chevron's tip.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = help.into();
        self
    }

    /// What a press on the face or its chevron asks: the keys given to the field, its list dropped.
    pub fn on_drop(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.dropped = Some(Rc::new(f));
        self
    }

    /// What a press beside the face and its list asks.
    pub fn on_close(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.closed = Some(Rc::new(f));
        self
    }

    /// What a card or a name pressed asks, its name handed.
    pub fn on_pick(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.picked = Some(Rc::new(f));
        self
    }

    pub fn on_search(mut self, f: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.searched = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for KnownField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let KnownField { id, field, offer, open, disc, help, dropped, closed, picked, searched } = self;
        let text: SharedString = field.read(cx).text().to_string().into();
        // The list lies under the field only while it has the keys, however they left it.
        let open = open.filter(|_| field.focus_handle(cx).is_focused(window));
        let chevron = div().absolute().right(px(theme::SPACE_MD)).top_0().bottom_0().flex().items_center().cursor_pointer();
        let chevron = chevron.child(icon("chevron-down", theme::CHEVRON, theme::TEXT_SECONDARY)).told(help);
        // A press on the field or its chevron keeps the keys from the window's ground, which would take them back.
        let face = div().id(id.clone()).relative().w_full().child(field).child(chevron).child(geom::anchor(id.to_string()));
        let face = face.when_some(dropped, |d, dropped| {
            d.on_mouse_down(MouseButton::Left, move |_e, window, cx| {
                window.prevent_default();
                dropped(&(), window, cx);
            })
        });
        let list = open.zip(geom::get(&id)).map(|(serial, under)| {
            let hands = Hands { picked, searched, closed };
            list(&id, offer, &text, disc, hands, under, serial)
        });
        face.children(list)
    }
}

/// What the list's lines ask.
struct Hands {
    picked: Option<Picked>,
    searched: Option<Hand>,
    closed: Option<Hand>,
}

/// The Lens DB's disc before a name it gives, which a reader names as the name's source.
pub fn disc_of(image: &Arc<Image>) -> gpui::Stateful<gpui::Div> {
    let disc = img(ImageSource::Image(image.clone())).size(px(DISC)).flex_none();
    div().id("tldb-disc").flex_none().role(gpui::Role::Image).aria_label(oni_i18n::tr("From The Lens DB")).child(disc)
}

/// The list under the face `under`, as wide, kept inside the window over everything, closed by a press beside both.
fn list(id: &str, offer: Offer, text: &str, disc: Option<Arc<Image>>, hands: Hands, under: gpui::Bounds<gpui::Pixels>, serial: u64) -> AnyElement {
    let Offer { cards, names, none, search } = offer;
    let pick = |row: gpui::Stateful<gpui::Div>, name: SharedString| match hands.picked.clone() {
        Some(picked) => kept(row).cursor_pointer().on_click(move |_e, window, cx| picked(&name, window, cx)),
        None => row,
    };
    let (some_cards, some_names) = (!cards.is_empty(), !names.is_empty());
    let mut lines: Vec<AnyElement> = cards.into_iter().enumerate().map(|(i, card)| pick(card_row(id, i, &card, text, disc.as_ref()), card.name).into_any_element()).collect();
    if some_cards && some_names {
        lines.push(menu::divider().into_any_element());
    }
    let entries: Vec<Line> = names.iter().map(|name| Line { checked: name.as_ref() == text, ..Line::new(name.clone()) }).collect();
    let lead = menu::lead(&entries.iter().map(|l| (l, false)).collect::<Vec<_>>());
    for (i, line) in entries.into_iter().enumerate() {
        let entry = menu::entry(format!("{id}-name-{i}"), &line, lead, menu::mark(&line), false).hover(|s| s.bg(c(theme::MENU_LIT)));
        lines.push(pick(entry, line.words).into_any_element());
    }
    if let Some((words, note)) = none.filter(|_| !some_cards && !some_names) {
        let line = Line { note: Some(note), off: true, ..Line::new(words) };
        lines.push(menu::entry(format!("{id}-none"), &line, 0.0, None, false).into_any_element());
    }
    if let Some(words) = search {
        lines.push(menu::divider().into_any_element());
        let row = div().id(SharedString::from(format!("{id}-search"))).relative().flex().items_center().gap(px(theme::SPACE_XS));
        let row = row.py(px(theme::SPACE_XS)).px(px(theme::SPACE_SM)).rounded(theme::radius_card()).hover(|s| s.bg(c(theme::HAND)));
        let row = row.children(disc.as_ref().map(disc_of)).child(div().flex_1().min_w_0().child(words)).child(geom::probe(format!("{id}-search")));
        let row = match hands.searched.clone() {
            Some(searched) => kept(row).cursor_pointer().on_click(move |_e, window, cx| searched(&(), window, cx)),
            None => row,
        };
        lines.push(row.into_any_element());
    }
    let lines = crate::ds::scroller::scrolled_on(format!("{id}-lines"), div().flex().flex_col().gap(px(theme::SPACE_XXS)).children(lines)).min_h_0();
    let panel = menu::surface(format!("{id}-list")).w(px(f32::from(under.size.width).round())).max_h(px(theme::MENU_TALLEST)).child(lines);
    let panel = panel.when_some(hands.closed, |d, closed| {
        d.on_mouse_down_out(move |e, window, cx| {
            if !under.contains(&e.position) {
                closed(&(), window, cx);
            }
        })
    });
    let at = point(under.left(), under.bottom() + px(theme::SPACE_XXS));
    deferred(anchored().position(at).snap_to_window().child(menu::fading(panel, serial))).with_priority(1).into_any_element()
}

/// A line pressed leaves the keys to the field, which would commit its words as it let them go.
fn kept(row: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    row.on_mouse_down(MouseButton::Left, |_e, window, _cx| window.prevent_default())
}

/// A card of the list: the disc and the piece's name with its badge over its detail, the photos naming it at its end;
/// lit where it is the field's words, veiled under the hand.
fn card_row(id: &str, i: usize, card: &Card, text: &str, disc: Option<&Arc<Image>>) -> gpui::Stateful<gpui::Div> {
    let elided = |words: SharedString| div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(words);
    let caption = |d: gpui::Div| d.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY));
    let name = div().flex().items_center().gap(px(theme::SPACE_XS)).children(disc.map(disc_of)).child(elided(card.name.clone()));
    let name = name.children(card.badge.clone().map(tag));
    let words = div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XXS)).child(name).child(caption(elided(card.detail.clone())));
    let photos = card.photos.clone().map(|n| caption(div().flex_none().whitespace_nowrap()).child(n));
    let row_id = format!("{id}-card-{i}");
    let row = div().id(SharedString::from(row_id.clone())).relative().flex().items_center().gap(px(theme::SPACE_SM));
    let row = row.py(px(theme::SPACE_XS)).px(px(theme::SPACE_SM)).rounded(theme::radius_card());
    let row = if card.name.as_ref() == text { row.bg(c(theme::TRACK)) } else { row.hover(|s| s.bg(c(theme::HAND))) };
    row.child(words).children(photos).child(geom::probe(row_id))
}
