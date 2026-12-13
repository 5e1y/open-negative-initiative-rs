//! The keys: a keycap raised in its socket, which the hand sinks a quarter under the pointer and the whole way pressed;
//! flat keys and mini keys under the hand's veil; each with its click.

pub mod focus;
mod hand;
pub mod light;

pub use hand::{Touch, hold, sense, struck, touch};

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use gpui::{
    BoxShadow, Div, FontWeight, Hsla, InteractiveElement, ParentElement, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, div, point,
    prelude::FluentBuilder,
};

/// How a flat key reads: on a flat key's face, on the accent's face where it goes on, or bare, its ink lifted under the
/// pointer; a key lit while what it says holds is `flat`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Keycap,
    Accent,
    Bare,
}

/// A key's height: regular, or on a brand screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    Regular,
    Large,
}

/// The regular key on the keycap, `id` naming it for a script's click.
pub fn key(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
    key_as(id, label, Tone::Keycap, Height::Regular)
}

/// A flat key: the hand's veil over its face, a step firmer pressed; a bare key shows the veil alone and never clicks.
pub fn key_as(id: impl Into<SharedString>, label: impl Into<SharedString>, tone: Tone, height: Height) -> Stateful<Div> {
    key_when(id, label, tone, height, true)
}

/// `key_as` that may be out of reach: faded, no veil, no pointer and no sound, so the hand sees it cannot press it.
pub fn key_when(id: impl Into<SharedString>, label: impl Into<SharedString>, tone: Tone, height: Height, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let (height, pad, words) = match height {
        Height::Regular => (theme::KEY, theme::SPACE_MD, theme::LABEL_SIZE),
        Height::Large => (theme::KEY_LARGE, theme::SPACE_MD, theme::LABEL_SIZE),
    };
    let (face, ink) = match tone {
        Tone::Keycap => (Some(theme::FACE), theme::TEXT),
        Tone::Accent => (Some(theme::ACCENT), on(theme::ACCENT)),
        Tone::Bare => (None, theme::TEXT_SECONDARY),
    };
    let (bare, touch) = (tone == Tone::Bare, touch(&id, enabled));
    let veil = if bare { touch.over.then_some(theme::HAND) } else { touch.veil() }.filter(|_| enabled);
    let key = div().id(id.clone()).relative().h(px(height)).px(px(pad)).flex().items_center().justify_center().rounded(theme::radius_badge());
    let key = key.when_some(face, |d, face| d.bg(c(face))).font_family(theme::FAMILY).text_size(px(words)).font_weight(FontWeight::SEMIBOLD);
    let key = key.text_color(c(ink)).when(bare && enabled, |d| d.hover(|s| s.text_color(c(theme::TEXT))));
    let key = key.children(veil.map(|v| div().absolute().inset_0().rounded(theme::radius_badge()).bg(c(v))));
    let label: SharedString = label.into();
    let key = key.role(Role::Button).aria_label(label.clone()).child(label).child(probe(id.to_string()));
    match enabled {
        true => focus::tabbed(key.cursor_pointer().child(sense(id.clone(), !bare)), &id, theme::radius_badge(), false, !bare),
        false => key.opacity(theme::DISABLED),
    }
}

/// A keycap, a commit or a mode's key: raised on `face` (the keycap's, the accent's or the awaited step's), its legend
/// in capitals under its glyph where it has one; out of reach it takes the keycap's face and fades its legend. On the
/// accent in a sheet it is the sheet's commit, holding the keyboard while nothing else does.
pub fn cap(id: impl Into<SharedString>, glyph: Option<&str>, legend: &str, face: theme::Colour, enabled: bool) -> Stateful<Div> {
    laid(id.into(), glyph, legend, face, enabled, glyph.is_some())
}

/// `cap`, its glyph over its legend at the bar's height where `stacked`, else before it at a cap's own.
fn laid(id: SharedString, glyph: Option<&str>, legend: &str, face: theme::Colour, enabled: bool, stacked: bool) -> Stateful<Div> {
    let albedo = if enabled { face } else { theme::KEYCAP };
    let ink = on(albedo);
    let (height, pad) = if stacked { (theme::BAR_KEY, theme::BAR_CAP_PAD) } else { (theme::CAP_HEIGHT, theme::CAP_PAD) };
    let touch = touch(&id, enabled);
    let press = Press::of(touch.depth);
    let (top, foot) = (theme::KEY_RING + theme::KEY_WALL + press.travel, theme::KEY_RING + theme::KEY_FOOT - press.travel);
    let key = div().id(id.clone()).relative().h(px(height)).min_w(px(height)).px(px(pad)).flex().flex_col().items_center().justify_center();
    let key = key.pt(px(top)).pb(px(foot)).rounded(px(theme::KEY_RADIUS)).bg(c(theme::SOCKET)).text_color(c(ink));
    // A bare glyph lays no words row, so it stands centred on its cap.
    let words = (!legend.is_empty()).then(|| div().text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::BOLD).whitespace_nowrap().child(legend.to_uppercase()));
    let face = div().flex().items_center().when(!enabled, |d| d.opacity(theme::DISABLED));
    let face = if stacked { face.flex_col().gap(px(theme::SPACE_XXS)) } else { face.gap(px(theme::SPACE_XS)) };
    let face = face.children(glyph.map(|g| icon(g, theme::ICON, ink))).children(words);
    let relief = sunk(albedo, height, theme::KEY_RADIUS, (theme::KEY_WALL, theme::KEY_FOOT), press, touch.cap_veil());
    let key = key.role(Role::Button).when(!legend.is_empty(), |d| d.aria_label(legend.to_string())).child(relief).child(face).child(probe(id.to_string()));
    match enabled {
        true => focus::tabbed(key.cursor_pointer().child(sense(id.clone(), true)), &id, px(theme::KEY_RADIUS), albedo == theme::ACCENT, true),
        false => key,
    }
}

/// The words on a key's `face`: white on a hue in both appearances, dark on the awaited orange, the ink on a grey.
fn on(face: theme::Colour) -> theme::Colour {
    match face {
        f if f == theme::AWAITED => theme::ON_AWAITED,
        f if f == theme::ACCENT || f == theme::DESTRUCTIVE => theme::WHITE,
        _ => theme::SELECTED,
    }
}

/// A wide action's keycap across its column, on the keycap's face or the accent's.
pub fn button(id: impl Into<SharedString>, legend: &str, face: theme::Colour, enabled: bool) -> Stateful<Div> {
    cap(id, None, legend, face, enabled).w_full()
}

/// `button` with its glyph before its legend.
pub fn button_glyph(id: impl Into<SharedString>, glyph: &str, legend: &str, face: theme::Colour, enabled: bool) -> Stateful<Div> {
    laid(id.into(), Some(glyph), legend, face, enabled, false).w_full()
}

/// Wide actions side by side, sharing their column's width.
pub fn button_group(keys: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div().flex().w_full().gap(px(theme::SPACE_SM)).children(keys.into_iter().map(|k| k.flex_1()))
}

/// Keycaps side by side in one socket, a joint of their two rings between each: their own sockets give way to it.
pub fn plate(caps: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    let caps = caps.into_iter().map(|k| k.bg(gpui::transparent_black()));
    div().flex().rounded(px(theme::KEY_RADIUS)).bg(c(theme::SOCKET)).children(caps)
}

/// A small keycap pressed as a key, a slider's `−` and `+`, `id` naming it.
pub fn small_key(id: impl Into<SharedString>, w: f32, h: f32, radius: f32) -> Stateful<Div> {
    let id = id.into();
    let key = small(w, h, radius, touch(&id, true)).id(id.clone()).cursor_pointer().role(Role::Button);
    key.child(probe(id.to_string())).child(sense(id, true)).child(crate::ds::tip::rises())
}

fn small(w: f32, h: f32, radius: f32, touch: Touch) -> Div {
    let press = Press::of(touch.depth);
    let (top, foot) = (theme::KEY_RING + theme::SMALL_WALL + press.travel, theme::KEY_RING + theme::SMALL_FOOT - press.travel);
    let key = div().relative().w(px(w)).h(px(h)).flex_none().pt(px(top)).pb(px(foot)).rounded(px(radius)).bg(c(theme::SOCKET));
    key.flex().items_center().justify_center().child(sunk(theme::KEYCAP, h, radius, (theme::SMALL_WALL, theme::SMALL_FOOT), press, touch.cap_veil()))
}

/// A mini key, a row's, a block head's or the canvas's: its glyph or its word on a flat key's face, under the hand's veil.
pub fn mini(id: impl Into<SharedString>, glyph: Option<&str>, word: Option<SharedString>, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let touch = touch(&id, enabled);
    let key = div().id(id.clone()).relative().h(px(theme::MINI_KEY)).min_w(px(theme::MINI_KEY)).flex().items_center().justify_center().flex_none();
    let key = key.when(word.is_some(), |d| d.px(px(theme::SPACE_SM))).rounded(theme::radius_track()).bg(c(theme::FACE)).text_color(c(theme::SELECTED));
    let key = key.text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap();
    let face = div().flex().items_center().when(!enabled, |d| d.opacity(theme::DISABLED));
    let face = face.children(glyph.map(|g| icon(g, 12.0, theme::SELECTED)));
    let face = face.children(word.clone());
    let veil = touch.veil().map(|v| div().absolute().inset_0().rounded(theme::radius_track()).bg(c(v)));
    let key = key.role(Role::Button).when_some(word.clone(), |d, w| d.aria_label(w)).children(veil).child(face).child(probe(id.to_string()));
    match enabled {
        true => focus::tabbed(key.cursor_pointer().child(sense(id.clone(), true)), &id, theme::radius_track(), false, true),
        false => key,
    }
}

/// What the hand lays of a keycap at `depth`, in whole points: its travel down, and how far its socket's ring widens on
/// every side alike, the cap's laid size kept.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Press {
    travel: f32,
    inset: f32,
    depth: f32,
}

impl Press {
    fn of(depth: f32) -> Press {
        let (hover, rest) = (theme::KEY_HOVER_DEPTH, 1.0 - theme::KEY_HOVER_DEPTH);
        let inset = match depth <= hover {
            true => theme::KEY_HOVER_INSET * depth / hover,
            false => theme::KEY_HOVER_INSET + (theme::KEY_PRESS_INSET - theme::KEY_HOVER_INSET) * (depth - hover) / rest,
        };
        Press { travel: (theme::KEY_TRAVEL * depth).round(), inset: inset.round(), depth }
    }
}

/// The shadow a keycap casts on the light ground, which its press flattens; none on the dark one.
fn cast(depth: f32) -> Vec<BoxShadow> {
    let ((opacity, drop, blur), rest) = (theme::KEY_SHADOW, 1.0 - depth);
    let colour = Hsla { a: theme::pick((0.0, opacity)) * rest, ..c(theme::BLACK) };
    let shadow = BoxShadow { color: colour, offset: point(px(0.0), px((drop * rest).round())), blur_radius: px(blur), spread_radius: px(0.0), inset: false };
    if colour.a > 0.0 { vec![shadow] } else { Vec::new() }
}

/// A keycap's walls and dished face on `albedo` inside its socket's ring, `wall` and `foot` its lit top and its foot, as
/// `press` lays them, the hand's `veil` over its face; each casts its shadow, so the face shades the foot below it.
fn sunk(albedo: theme::Colour, height: f32, corner: f32, (wall, foot): (f32, f32), press: Press, veil: Option<theme::Colour>) -> Div {
    let (radius, albedo) = (corner - theme::KEY_RING, theme::hex(albedo.now()));
    let ring = theme::KEY_RING + press.inset;
    let (top, bottom, side) = (ring + press.travel, ring - press.travel, ring);
    let walls = div().absolute().top(px(top)).bottom(px(bottom)).left(px(side)).right(px(side)).rounded(px(radius));
    let walls = light::walls(walls, albedo, height - top - bottom, (wall, foot), radius, false).shadow(cast(press.depth));
    // Concentric with the key's corners, whose radius less the face's inset aside it takes.
    let face = |d: Div| d.absolute().top(px(top + wall)).bottom(px(bottom + foot)).left(px(side + wall)).right(px(side + wall)).rounded(px(radius - wall));
    let dish = face(div()).bg(light::face(albedo, height - top - bottom - wall - foot)).shadow(cast(press.depth));
    div().absolute().inset_0().child(walls).child(dish).children(veil.map(|v| face(div()).bg(c(v))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_widens_the_ring_alike_on_every_side_in_whole_points() {
        assert_eq!(Press::of(0.0), Press::default());
        // Under the pointer: the ring a point wider, nothing sunk.
        assert_eq!(Press::of(theme::KEY_HOVER_DEPTH), Press { travel: 0.0, inset: 1.0, depth: theme::KEY_HOVER_DEPTH });
        assert_eq!(Press::of(1.0), Press { travel: 1.0, inset: 2.0, depth: 1.0 });
        for d in 0..=40 {
            let p = Press::of(d as f32 / 40.0);
            assert!(p.travel.fract() == 0.0 && p.inset.fract() == 0.0, "{d}/40 lays {p:?}");
            assert!(p.travel <= theme::KEY_RING + p.inset, "the cap never sinks through its socket's ring: {p:?}");
        }
        // Twin: a share of the size, as a scale lays it, sinks a wide cap's sides further than its top.
        let scaled = |side: f32| (side * 0.025).round();
        assert_ne!(scaled(120.0), scaled(40.0));
    }
    /// The face a flat key lays in the light appearance.
    fn faced(tone: Tone) -> Option<gpui::Fill> {
        theme::on_white(|| key_as("keycap-test-face", "Words", tone, Height::Regular)).style().background.clone()
    }

    #[test]
    fn a_flat_key_lays_the_flat_face_a_step_under_the_light_panel() {
        let face = |token: theme::Colour| -> Option<gpui::Fill> { Some(theme::on_white(|| c(token)).into()) };
        assert_eq!(faced(Tone::Keycap), face(theme::FACE), "Slint's flat face, #ececec, a step under the panel's #f5f5f5");
        assert_eq!(faced(Tone::Bare), None, "a bare key lays no face");
        // Twin: the raised keycap's white, which the flat keys laid before, is another face.
        assert_ne!(faced(Tone::Keycap), face(theme::KEYCAP));
    }

    #[test]
    fn a_key_casts_its_shadow_on_the_light_ground_alone_and_a_press_flattens_it() {
        let strength = |depth: f32| cast(depth).first().map_or(0.0, |s| s.color.a);
        assert!((theme::on_white(|| strength(0.0)) - theme::KEY_SHADOW.0).abs() < 1e-6);
        assert!((theme::on_white(|| strength(0.5)) - theme::KEY_SHADOW.0 / 2.0).abs() < 1e-6, "half pressed, half as strong");
        assert!(theme::on_white(|| cast(1.0)).is_empty(), "the whole way pressed, it lies flat");
        // Twin: on the dark ground, where a shadow vanishes, a key casts none.
        assert!(theme::on_black(|| cast(0.0)).is_empty());
    }
}
