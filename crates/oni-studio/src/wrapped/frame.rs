//! The year on film's frame: one scene, 9 by 16 as a phone's story takes it and as it is saved, in the light of its
//! own photo, the film's perforations down both sides, ONI's mark and the tags at the foot of a story's safe area.
//! Every size is in the frame's units, 360 across.

use crate::ds::theme::{FAMILY, SELECTED, brand, c, px, raw};
use crate::wrapped::scenes;
use crate::wrapped::story::Light;
use gpui::{App, Div, FontWeight, Hsla, ObjectFit, Pixels, RenderImage, Styled, StyledImage, div, img, linear_color_stop, linear_gradient, prelude::*, svg};
use oni_engine::wrapped::{Kind, Scene};
use std::sync::Arc;

/// A frame is 360 by 640 units; the film between two frames, and the frames' pitch along the strip.
pub const FRAME: (f32, f32) = (360.0, 640.0);
pub const LINE: f32 = 8.0;
pub const PITCH: f32 = FRAME.1 + LINE;
/// A story's player covers a frame's foot under this: the brand stands on it.
pub const SAFE_BOTTOM: f32 = 512.0;
/// A scene's margin each side, clear of the perforations, the width it leaves, and the brand's band at its foot.
pub const PAD: f32 = 34.0;
pub const INNER: f32 = FRAME.0 - 2.0 * PAD;
const BRAND: f32 = 34.0;
pub const FOOT: f32 = SAFE_BOTTOM - BRAND;
/// The film's edge each side, 5.5 mm of a 135 film, which sets the scale of its Kodak Standard perforations: 2.794 mm
/// across by 1.981 mm along, corners of 0.5 mm, one every 4.75 mm, 2 mm in from the edge.
pub const BAND: f32 = 30.0;
const MM: f32 = BAND / 5.5;
const HOLE: (f32, f32) = (2.794 * MM, 1.981 * MM);
const HOLE_CORNER: f32 = 0.5 * MM;
pub const HOLE_PITCH: f32 = 4.75 * MM;
const HOLE_MARGIN: f32 = 2.0 * MM;
/// How bright the backdrop's light is behind a scene.
const GLOW: f32 = 0.62;
/// The display face's capitals set solid; the text face's lines.
pub const DISPLAY: &str = "Zalando Sans Expanded";
pub const LEADING: f32 = 0.9;
pub const WORDS_LEADING: f32 = 1.25;
/// The app's name beside its mark, as the app writes it.
const NAME: &str = oni_i18n::marked("ONI");
/// The logo's width for its height: its mark is the square at its start.
const LOGO_SHAPE: f32 = 246.0 / 64.0;

/// A length in units at `u` points each, laid on whole points.
pub fn at(v: f32, u: f32) -> Pixels {
    px((v * u).round())
}

/// How far a part has come in: `told` runs 0 to 1 as a scene tells itself, the part over `from` to `to` of it.
pub fn rise(told: f32, from: f32, to: f32) -> f32 {
    1.0 - (1.0 - ((told - from) / (to - from)).clamp(0.0, 1.0)).powi(3)
}

/// Words in the display face, capitals set solid, white.
pub fn display(size: f32, u: f32) -> Div {
    let d = div().font_family(DISPLAY).font_weight(FontWeight::BLACK).text_size(at(size, u)).line_height(at(size * LEADING, u));
    d.text_color(c(SELECTED))
}

/// A line read at length, in the text face.
pub fn words(size: f32, u: f32) -> Div {
    div().font_family(FAMILY).font_weight(FontWeight::MEDIUM).text_size(at(size, u)).line_height(at(size * WORDS_LEADING, u)).text_color(c(brand::WORDS))
}

/// The scene's ink: its photo's own hue, or white for a photo with no colour.
pub fn ink(light: &Light) -> Hsla {
    light.ink.map_or(c(SELECTED), |[r, g, b]| raw(u32::from_be_bytes([r, g, b, 0xff])))
}

/// Black at `a`, the ground a scene's light falls off on.
pub fn shade(a: f32) -> Hsla {
    brand::faded(brand::GROUND, a)
}

/// What a frame shows: its scene, how far told and how far the eye has drifted into it, its place on the strip, its
/// photos as read, its light, and its photos out of their flash.
pub struct Laid<'a> {
    pub scene: &'a Scene,
    pub u: f32,
    pub told: f32,
    pub drift: f32,
    pub number: usize,
    pub photos: Vec<Option<Arc<RenderImage>>>,
    pub light: Light,
    pub exposure: f32,
}

/// One scene on its frame: a frame not told yet is dark, as film not exposed.
pub fn frame(l: &Laid, cx: &App) -> Div {
    let u = l.u;
    let mut frame = div().relative().w(at(FRAME.0, u)).h(at(FRAME.1, u)).overflow_hidden().bg(c(brand::GROUND));
    if let Some(backdrop) = l.light.backdrop.clone() {
        frame = frame.child(img(backdrop).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).opacity(GLOW * rise(l.told, 0.0, 0.3)));
    }
    // The light falls off toward the foot, where the brand is read.
    let falling = |top: f32, from: f32, to: f32, share: f32| {
        let fall = linear_gradient(180.0, linear_color_stop(shade(from), 0.0), linear_color_stop(shade(to), 1.0));
        div().absolute().left_0().right_0().top(at(FRAME.1 * top, u)).h(at(FRAME.1 * share, u)).bg(fall)
    };
    frame = frame.child(falling(0.0, 0.05, 0.3, 0.55)).child(falling(0.55, 0.3, 0.62, 0.45));
    let scene = match l.scene.kind {
        Kind::Mosaic => scenes::mosaic(l, cx),
        Kind::Palette => scenes::palette(l, cx),
        _ => scenes::hero(l, cx),
    };
    let along = (l.number.saturating_sub(1)) as f32 * PITCH;
    frame.child(scene).child(perforations(u, along, false)).child(perforations(u, along, true)).child(brand_band(u, ink(&l.light)))
}

/// The film's perforations down one side, punched through the photo: they run on from frame to frame, `along` being
/// how far down the strip the frame begins.
pub fn perforations(u: f32, along: f32, right: bool) -> Div {
    let side = div().absolute().top_0().bottom_0().w(at(BAND, u)).overflow_hidden();
    let side = if right { side.right_0() } else { side.left_0() };
    let begun = along.rem_euclid(HOLE_PITCH);
    let holes = (FRAME.1 / HOLE_PITCH).ceil() as usize + 1;
    let hole = |k: usize| {
        let y = (k as f32 + 0.5) * HOLE_PITCH - begun - HOLE.1 / 2.0;
        let hole = div().absolute().top(at(y, u)).w(at(HOLE.0, u)).h(at(HOLE.1, u)).rounded(at(HOLE_CORNER, u));
        let hole = if right { hole.right(at(HOLE_MARGIN, u)) } else { hole.left(at(HOLE_MARGIN, u)) };
        hole.border_1().border_color(c(brand::HOLE_EDGE)).bg(c(brand::GROUND))
    };
    side.children((0..holes).map(hole))
}

/// Who made the picture, at a frame's foot: ONI's mark and name, and what to tag when it is posted.
fn brand_band(u: f32, accent: Hsla) -> Div {
    let band = div().absolute().left(at(PAD, u)).top(at(FOOT, u)).w(at(INNER, u)).h(at(BRAND, u));
    // The mark alone: the logo laid at the mark's height, cut at its square.
    let logo = svg().path("icons/oni-logo.svg").h(at(30.0, u)).w(at(30.0 * LOGO_SHAPE, u)).flex_none().text_color(c(SELECTED));
    let mark = div().absolute().left_0().top(at(2.0, u)).size(at(30.0, u)).overflow_hidden().child(logo);
    let name = display(21.0, u).absolute().left(at(35.0, u)).top_0().h_full().flex().items_center().child(NAME);
    let hashtag = display(12.5, u).absolute().right_0().top(at(2.0, u)).whitespace_nowrap().text_color(accent).child(oni_engine::year::HASHTAG);
    let account = words(11.5, u).absolute().right_0().top(at(19.0, u)).whitespace_nowrap().text_color(c(SELECTED));
    band.child(mark).child(name).child(hashtag).child(account.child(oni_engine::year::ACCOUNT))
}
