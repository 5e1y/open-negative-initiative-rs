//! The studio's design system: a few parts on `theme`'s tokens, from which every screen is built. A key, a row of
//! segments, a switch, a setting and its words; anything else is laid from them.

pub mod theme;
pub mod icons;
pub mod rail;
pub mod plot;
pub mod text_field;
pub mod geom;
pub mod frame;
pub mod canisters;

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::c;
use gpui::{
    AppContext, BoxShadow, Div, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder,
};
use crate::ds::theme::px;

/// How a key reads: on the keycap, its ink the accent while it is on, lit white where it commits, the accent's face
/// where it goes on, or bare, its ink lifted under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Keycap,
    On,
    Lit,
    Accent,
    Bare,
}

/// A latch's lamp: dark on its glass, lit while what it latches holds.
pub fn lamp(lit: bool) -> Div {
    let ink = if lit { theme::LCD_INK } else { theme::TEXT_SECONDARY };
    div().flex_none().size(px(theme::LAMP)).rounded_full().bg(c(if lit { theme::LCD_INK } else { theme::CANVAS })).border_1().border_color(c(ink))
}

/// A figure the app reports of itself, on the glass every reported figure reads on.
pub fn readout(text: impl Into<SharedString>) -> Div {
    let glass = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XXS)).rounded(theme::radius_badge()).bg(c(theme::CANVAS));
    glass.font_family(theme::FAMILY).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::LCD_INK)).child(text.into())
}

/// A key's height: within a line of words, regular, or on a brand screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    Small,
    Regular,
    Large,
}

/// The regular key on the keycap, `id` naming it for a script's click.
pub fn key(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
    key_as(id, label, Tone::Keycap, Height::Regular)
}

pub fn key_as(id: impl Into<SharedString>, label: impl Into<SharedString>, tone: Tone, height: Height) -> Stateful<Div> {
    let id = id.into();
    let (height, pad, words) = match height {
        Height::Small => (theme::KEY_SMALL, theme::SPACE_SM, theme::CAPTION_SIZE),
        Height::Regular => (theme::KEY, theme::SPACE_MD, theme::LABEL_SIZE),
        Height::Large => (theme::KEY_LARGE, theme::SPACE_MD, theme::LABEL_SIZE),
    };
    let (face, ink) = match tone {
        Tone::Keycap => (Some(theme::KEYCAP), theme::TEXT),
        Tone::On => (Some(theme::KEYCAP), theme::ACCENT),
        Tone::Lit => (Some(theme::SELECTED), theme::CANVAS),
        Tone::Accent => (Some(theme::ACCENT), theme::SELECTED),
        Tone::Bare => (None, theme::TEXT_SECONDARY),
    };
    let key = div().id(id.clone()).relative().h(px(height)).px(px(pad)).flex().items_center().justify_center().rounded(theme::radius_badge());
    let key = key.when_some(face, |d, face| d.bg(c(face))).font_family(theme::FAMILY).text_size(px(words)).font_weight(FontWeight::SEMIBOLD);
    let key = key.text_color(c(ink)).when(tone == Tone::Bare, |d| d.hover(|s| s.text_color(c(theme::TEXT))));
    let key = key.when(tone != Tone::Bare, |d| {
        d.on_mouse_down(MouseButton::Left, |_e, _w, _cx| crate::app::clicks::press()).on_mouse_up(MouseButton::Left, |_e, _w, _cx| crate::app::clicks::release())
    });
    key.cursor_pointer().child(label.into()).child(probe(id.to_string()))
}

/// Tabs, every choice among a few, each a `segment`: a hollow on the canvas's grey sunk in the panel as a slider's
/// track, its edge dark, a shade under its top and the well's lower lip lit.
pub fn segmented() -> Div {
    let shaded = mixed(theme::CANVAS, 0.0, gpui::rgba(theme::TRACK_SHADE).a);
    let ground = linear_gradient(180., linear_color_stop(shaded, 0.), linear_color_stop(c(theme::CANVAS), 1.));
    let lip = BoxShadow { color: c(theme::WELL_LIP.0), offset: point(px(0.0), px(1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: false };
    let well = div().flex().h(px(theme::TABS_HEIGHT)).gap(px(1.0)).p(px(theme::SPACE_XS - 1.0)).rounded_full().bg(ground);
    well.border_1().border_color(c(theme::TRACK_EDGE)).shadow(vec![lip])
}

/// One tab: the one taken raised on its pill, the others' words faded until the hand comes; its words 4 pt from its
/// pill's ends at least, a row's room shared out among its tabs.
pub fn segment(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let id = id.into();
    let item = div().id(id.clone()).relative().flex_grow(1.0).h_full().px(px(theme::SPACE_XS)).flex().items_center().justify_center();
    let item = item.rounded_full().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).cursor_pointer().whitespace_nowrap();
    let item = match on {
        true => raised(item, theme::PILL),
        false => item.opacity(theme::IDLE).hover(|s| s.opacity(1.0)),
    };
    item.child(label.into()).child(probe(id.to_string()))
}

/// A surface standing out on `fill`: a sheen at its top, a shade at its foot, a lit edge around it.
pub fn raised(surface: Stateful<Div>, fill: u32) -> Stateful<Div> {
    let (sheen, shade) = (mixed(fill, 1.0, theme::RAISE_SHEEN), mixed(fill, 0.0, theme::RAISE_SHADE));
    surface.bg(linear_gradient(180.0, linear_color_stop(sheen, 0.0), linear_color_stop(shade, 1.0))).border_1().border_color(c(theme::RAISE_EDGE))
}

/// `fill` moved `share` of the way toward white (1) or black (0), its alpha kept.
fn mixed(fill: u32, toward: f32, share: f32) -> Hsla {
    let a = gpui::rgba(fill);
    let m = |v: f32| v + (toward - v) * share;
    gpui::Rgba { r: m(a.r), g: m(a.g), b: m(a.b), a: a.a }.into()
}

/// A key of the window's bar: its glyph over its word on no face, the hand's veil under the pointer, lit while on.
pub fn bar_key(id: impl Into<SharedString>, glyph: &str, word: impl Into<SharedString>, enabled: bool, on: bool) -> Stateful<Div> {
    bar_key_inked(id, glyph, word, enabled, on, theme::SELECTED)
}

/// A bar key whose glyph and word take `ink` under the hand, a light red for one that removes.
pub fn bar_key_inked(id: impl Into<SharedString>, glyph: &str, word: impl Into<SharedString>, enabled: bool, on: bool, ink: u32) -> Stateful<Div> {
    let id = id.into();
    let key = div().id(id.clone()).relative().h(px(theme::BAR_KEY)).min_w(px(theme::BAR_KEY)).px(px(6.0)).flex().flex_col().items_center().justify_center();
    let face = div().flex().flex_col().items_center().gap(px(theme::SPACE_XXS)).when(!enabled, |d| d.opacity(theme::DISABLED));
    let glyph = icon(glyph, theme::ICON, theme::SELECTED).when(enabled, |g| g.group_hover(id.clone(), move |s| s.text_color(c(ink))));
    let word: SharedString = word.into();
    let words = (!word.is_empty()).then(|| div().text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).child(word));
    let face = face.child(glyph).children(words);
    let key = key.group(id.clone()).rounded(theme::radius_badge()).text_color(c(theme::SELECTED)).when(on, |d| d.bg(c(theme::ON_FACE)));
    let key = key.when(enabled && !on, |d| d.cursor_pointer().hover(move |s| s.bg(c(theme::HAND)).text_color(c(ink))).active(|s| s.bg(c(theme::PRESSED))));
    key.child(face).child(probe(id.to_string()))
}

/// A keycap, a commit or a mode's key: raised on `face` (the keycap's, the accent's or the awaited step's), its legend
/// in capitals under its glyph where it has one; out of reach it takes the keycap's face and fades its legend.
pub fn cap(id: impl Into<SharedString>, glyph: Option<&str>, legend: &str, face: u32, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let albedo = if enabled { face } else { theme::KEYCAP };
    let ink = if albedo == theme::AWAITED { theme::ON_AWAITED } else { theme::SELECTED };
    let height = if glyph.is_some() { theme::BAR_KEY } else { theme::TABS_HEIGHT };
    let pad = if glyph.is_some() { theme::BAR_CAP_PAD } else { theme::CAP_PAD };
    let key = div().id(id.clone()).relative().h(px(height)).min_w(px(height)).px(px(pad)).flex().flex_col().items_center().justify_center();
    let (top, foot) = (theme::KEY_RING + theme::KEY_WALL, theme::KEY_RING + theme::KEY_FOOT);
    let key = key.pt(px(top)).pb(px(foot)).rounded(px(theme::KEY_RADIUS)).bg(c(theme::SOCKET)).text_color(c(ink));
    let words = div().text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(legend.to_uppercase());
    let face = div().flex().flex_col().items_center().gap(px(theme::SPACE_XXS)).when(!enabled, |d| d.opacity(theme::DISABLED));
    let face = face.children(glyph.map(|g| icon(g, theme::ICON, ink))).child(words);
    let key = key.when(enabled, |d| d.cursor_pointer().active(|s| s.opacity(0.85)));
    key.child(relief(albedo, height, theme::KEY_RADIUS, theme::KEY_WALL, theme::KEY_FOOT)).child(face).child(probe(id.to_string()))
}

/// Keycaps side by side in one socket, a joint of their two rings between each: their own sockets give way to it.
pub fn plate(caps: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    let caps = caps.into_iter().map(|k| k.bg(gpui::transparent_black()));
    div().flex().rounded(px(theme::KEY_RADIUS)).bg(c(theme::SOCKET)).children(caps)
}

/// A small keycap `w` by `h`, its corners `radius`, on the keycap's face: a slider's knob, its `−` and `+`.
pub fn small_cap(w: f32, h: f32, radius: f32) -> Div {
    let (top, foot) = (theme::KEY_RING + theme::SMALL_WALL, theme::KEY_RING + theme::SMALL_FOOT);
    let key = div().relative().w(px(w)).h(px(h)).flex_none().pt(px(top)).pb(px(foot)).rounded(px(radius)).bg(c(theme::SOCKET));
    key.flex().items_center().justify_center().child(relief(theme::KEYCAP, h, radius, theme::SMALL_WALL, theme::SMALL_FOOT))
}

/// A keycap's walls and dished face on `albedo`, filling its key inside the socket's ring, `wall` and `foot` its lit top
/// and its foot.
fn relief(albedo: u32, height: f32, corner: f32, wall: f32, foot: f32) -> Div {
    let lit = |k: f32| -> Hsla {
        let a = gpui::rgba(albedo);
        gpui::Rgba { r: (a.r * k).min(1.0), g: (a.g * k).min(1.0), b: (a.b * k).min(1.0), a: a.a }.into()
    };
    let (ring, radius) = (px(theme::KEY_RING), corner - theme::KEY_RING);
    // The top wall's light fades into the others on the walls' own surface: a band of its own, under twice its
    // radius tall, would have its corners cut by gpui to half its height and bite into the socket's ring.
    let reach = (wall + radius) / (height - 2.0 * theme::KEY_RING);
    let light = linear_gradient(180.0, linear_color_stop(lit(theme::KEY_TOP_WALL), 0.0), linear_color_stop(lit(theme::KEY_WALLS), reach));
    let walls = div().absolute().inset(ring).rounded(px(radius)).bg(light);
    let dish = linear_gradient(180.0, linear_color_stop(lit(theme::KEY_FACE.0), 0.0), linear_color_stop(lit(theme::KEY_FACE.1), 1.0));
    let inset = theme::KEY_RING + wall;
    let face = div().absolute().top(px(inset)).left(px(inset)).right(px(inset)).bottom(px(theme::KEY_RING + foot));
    // Concentric with the key's corners, whose radius less the face's inset aside it takes.
    let face = face.rounded(px(corner - inset));
    div().absolute().inset_0().child(walls).child(face.bg(dish))
}

/// The bar's rule between its groups.
pub fn rule() -> Div {
    div().w(px(1.0)).h(px(32.0)).flex_none().bg(c(theme::SEPARATOR))
}

/// A mini key, a row's, a block head's or the canvas's: its glyph or its word on the keycap's face.
pub fn mini(id: impl Into<SharedString>, glyph: Option<&str>, word: Option<SharedString>, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let key = div().id(id.clone()).relative().h(px(theme::MINI_KEY)).min_w(px(theme::MINI_KEY)).flex().items_center().justify_center().flex_none();
    let key = key.when(word.is_some(), |d| d.px(px(theme::SPACE_SM))).rounded(theme::radius_track()).bg(c(theme::KEYCAP)).text_color(c(theme::SELECTED));
    let key = key.text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap();
    let face = div().flex().items_center().when(!enabled, |d| d.opacity(theme::DISABLED));
    let face = face.children(glyph.map(|g| icon(g, 12.0, theme::SELECTED)));
    let face = face.children(word);
    key.when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(c(theme::ON_FACE)))).child(face).child(probe(id.to_string()))
}

/// A flat button, a few words on a quiet face the width of its row, lit while what it says holds.
pub fn flat(id: impl Into<SharedString>, glyph: Option<&str>, word: impl Into<SharedString>, on: bool, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let key = div().id(id.clone()).relative().h(px(32.0)).px(px(theme::SPACE_SM)).flex().items_center().justify_center().gap(px(theme::SPACE_XS));
    let key = key.rounded(theme::radius_badge()).children(glyph.map(|g| icon(g, theme::ICON, theme::TEXT)));
    let key = key.bg(c(if on { theme::ON_FACE } else { theme::FLAT })).text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT));
    let key = key.when(!enabled, |d| d.opacity(theme::DISABLED)).when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(c(theme::HAND))));
    key.whitespace_nowrap().child(word.into()).child(probe(id.to_string()))
}

/// A fold's chevron, turned down while what it governs stands open.
pub fn fold_mark(open: bool) -> gpui::Svg {
    icon(if open { "chevron-down" } else { "chevron-right" }, 10.0, theme::TEXT)
}

/// A block's head: its fold's chevron and its title, the help mark and what it holds at its right laid by its owner.
pub fn section_head(id: impl Into<SharedString>, title: impl Into<SharedString>, open: Option<bool>) -> Stateful<Div> {
    let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(title.into());
    let head = div().id(id.into()).flex().items_center().gap(px(theme::SPACE_SM)).min_h(px(theme::MINI_KEY));
    head.when(open.is_some(), |d| d.cursor_pointer()).children(open.map(fold_mark)).child(title)
}

/// The "?" beside a title: its card shown while the hand rests on it or on the card.
pub fn help_mark(id: impl Into<SharedString>, card: crate::help::card::Card) -> Div {
    let (id, reach) = (id.into(), (theme::HELP_MARK - theme::MINI_KEY) / 2.0);
    let key = div().id(id.clone()).absolute().left(px(reach)).top(px(reach)).size(px(theme::MINI_KEY)).flex().items_center().justify_center();
    let key = key.child(icon("question", theme::HELP_MARK, theme::TEXT_SECONDARY)).child(probe(id.to_string()));
    let key = key.hoverable_tooltip(move |_w, cx| cx.new(|_| card.clone()).into());
    div().relative().flex_none().size(px(theme::HELP_MARK)).child(key)
}

/// Words shown while the hand rests on an element: a help mark's note, a key's name and chord.
pub trait Told {
    fn told(self, words: impl Into<SharedString>) -> Self;
}

impl<E: StatefulInteractiveElement> Told for E {
    fn told(self, words: impl Into<SharedString>) -> Self {
        let words = words.into();
        self.tooltip(move |_w, cx| cx.new(|_| Tip(words.clone())).into())
    }
}

/// The words a `Told` element shows.
struct Tip(SharedString);

thread_local! {
    /// The words of the tip drawn last, which a scripted run reads back.
    static TOLD: std::cell::RefCell<Option<SharedString>> = const { std::cell::RefCell::new(None) };
}

/// The words of the tip drawn last.
pub fn told_last() -> Option<SharedString> {
    TOLD.with(|t| t.borrow().clone())
}

impl Render for Tip {
    fn render(&mut self, _w: &mut gpui::Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        TOLD.with(|t| t.replace(Some(self.0.clone())));
        let card = div().max_w(px(280.0)).p(px(theme::SPACE_SM)).rounded(theme::radius_badge()).bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SEPARATOR));
        card.font_family(theme::FAMILY).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT)).child(self.0.clone())
    }
}

/// A switch, its label after it: a slider's knob in a short slot.
pub fn switch(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let id = id.into();
    let (height, thick, lamp) = (theme::SLIDER_HEIGHT, theme::TRACK_HEIGHT, theme::LAMP);
    let slot = div().absolute().left_0().right_0().top(px((height - thick) / 2.0)).h(px(thick)).rounded_full().bg(c(theme::CANVAS));
    let lit = on.then(|| div().absolute().left_0().top(px((height - thick) / 2.0)).h(px(thick)).w(px(theme::KNOB_WIDTH / 2.0 + theme::SWITCH_TRAVEL)));
    let lit = lit.map(|d| d.rounded_full().bg(c(theme::LCD_INK)));
    let left = theme::KNOB_WIDTH + (theme::SWITCH_TRAVEL - lamp) / 2.0;
    let lamp = self::lamp(false).absolute().left(px(left)).top(px((height - lamp) / 2.0));
    let knob = crate::ds::rail::knob().absolute().top_0().left(px(if on { theme::SWITCH_TRAVEL } else { 0.0 }));
    let switch = div().relative().flex_none().w(px(theme::KNOB_WIDTH + theme::SWITCH_TRAVEL)).h(px(height));
    let switch = switch.child(slot).children(lit).child(lamp).child(knob);
    let row = div().id(id.clone()).relative().flex().items_center().gap(px(theme::SPACE_SM)).cursor_pointer();
    row.child(switch).child(label.into()).child(probe(id.to_string()))
}

/// A setting: its title, its control and what the choice does.
pub fn field(title: impl Into<SharedString>, control: impl IntoElement, said: impl Into<SharedString>) -> Div {
    let said: SharedString = said.into();
    let said = (!said.is_empty()).then(|| caption(said));
    let title = div().font_weight(FontWeight::SEMIBOLD).child(title.into());
    div().flex().flex_col().gap(px(theme::SPACE_XS)).child(title).child(control).children(said)
}

/// A block's heading within a column.
pub fn heading(words: impl Into<SharedString>) -> Div {
    div().pt(px(theme::SPACE_SM)).text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(words.into())
}

/// A mode's or a column's title, in the display face.
pub fn title(words: impl Into<SharedString>) -> Div {
    let face = div().font_family(crate::wrapped::view::DISPLAY).font_weight(FontWeight::BLACK);
    face.text_size(px(theme::HEADING_SIZE)).line_height(px(theme::HEADING_LINE)).text_color(c(theme::TEXT)).child(words.into())
}

/// Words under a control, in the secondary ink.
pub fn caption(words: impl Into<SharedString>) -> Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(words.into())
}

/// A block's explanation, at a label's size on a reading leading, in the warning's ink when it warns.
pub fn note(words: impl Into<SharedString>, warning: bool) -> Div {
    let ink = if warning { theme::WARNING } else { theme::TEXT_SECONDARY };
    div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::NOTE_LINE)).text_color(c(ink)).child(words.into())
}

/// A job's progress on a track: the share done, or the bare track while no count is known.
pub fn progress(fraction: f32) -> Div {
    let track = div().w_full().h(px(3.0)).rounded_full().bg(c(theme::TRACK));
    track.when(fraction >= 0.0, |t| t.child(div().h_full().w(gpui::relative(fraction.min(1.0))).rounded_full().bg(c(theme::SELECTED))))
}

/// The veil over the window while a sheet stands on it, the card resting at `SHEET_REST` of the free height.
pub fn veil(id: &'static str, card: impl IntoElement) -> Stateful<Div> {
    let room = |share: f32| {
        let mut room = div().flex_basis(px(0.0));
        room.style().flex_grow = Some(share);
        room
    };
    let veil = div().id(id).absolute().inset_0().occlude().flex().flex_col().items_center().px(px(theme::SPACE_MD)).py(px(theme::SPACE_LG));
    veil.bg(c(theme::VEIL)).child(room(theme::SHEET_REST)).child(card).child(room(1.0 - theme::SHEET_REST))
}

/// A sheet's card over the veil: the panel's grey, its parts in a column.
pub fn sheet() -> Div {
    let card = div().w(px(theme::SHEET_WIDTH)).max_h_full().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD));
    card.rounded(theme::radius_card()).bg(c(theme::PANEL)).border_1().border_color(c(theme::SEPARATOR))
}

/// A pill that drops a choice: its words and its chevron on the canvas's grey.
pub fn pill(id: impl Into<SharedString>, words: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let pill = div().id(id.clone()).h(px(theme::MINI_KEY)).px(px(theme::SPACE_SM)).flex().items_center().gap(px(theme::SPACE_SM)).rounded(theme::radius_badge());
    let pill = pill.bg(c(theme::CANVAS)).hover(|s| s.bg(c(theme::HAND))).cursor_pointer().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT));
    pill.child(div().flex_1().whitespace_nowrap().child(words.into())).child(icon("chevron-down", 12.0, theme::TEXT_SECONDARY)).child(probe(id.to_string()))
}

/// A section of a pane: its title with its help mark, no fold, a rule under it.
pub fn section(title: &'static str) -> Div {
    let words = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(oni_i18n::tr(title));
    let help = crate::help::notes::mark(format!("help-{title}"), title, None);
    let head = div().flex().items_center().gap(px(theme::SPACE_SM)).h(px(theme::TITLE_LINE)).child(words.line_height(px(theme::TITLE_LINE))).children(help);
    div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head)
}

/// Facts in a framed list, each its words left and its value right, a rule between them.
pub fn facts(rows: impl IntoIterator<Item = (SharedString, SharedString)>) -> Div {
    let line = |(i, (words, value)): (usize, (SharedString, SharedString))| {
        let line = div().flex().justify_between().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).when(i > 0, |d| d.border_t_1().border_color(c(theme::SEPARATOR)));
        line.child(div().text_color(c(theme::TEXT_TERTIARY)).child(words)).child(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(value))
    };
    let frame = div().flex().flex_col().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).rounded(theme::radius_badge());
    let frame = frame.border_1().border_color(c(theme::SEPARATOR));
    frame.children(rows.into_iter().enumerate().map(line))
}
