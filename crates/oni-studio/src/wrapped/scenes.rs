//! The year on film's scenes: a column of words standing on the brand's band, over a photo filling the frame, a photo
//! laid whole as a print, a wall of photos or the year's colours; each part comes in as `told` runs 0 to 1.

use crate::ds::theme::{FAMILY, SELECTED, brand, c, raw};
use crate::wrapped::frame::{BAND, DISPLAY, FOOT, FRAME, INNER, LEADING, Laid, PAD, WORDS_LEADING, at, display, ink, rise, shade, words};
use gpui::{App, Div, FontWeight, ObjectFit, RenderImage, Styled, StyledImage, div, img, linear_color_stop, linear_gradient, prelude::*};
use oni_engine::wrapped::{Kind, figure};
use std::sync::Arc;

/// The room between a scene's parts, and between the words' lines.
const GAP: f32 = 14.0;
const SPACING: f32 = 7.0;
/// A photo filling its frame is veiled under the words: from this far above them, this much once this far under
/// their top, and this much at the frame's foot.
const FADE: f32 = 70.0;
const VEILED: f32 = 22.0;
const VEIL: f32 = 0.78;
const VEIL_FOOT: f32 = 0.9;
/// Where a print begins, under what a story's player lays over a frame's top.
const ROOM_TOP: f32 = 62.0;
const EYEBROW: f32 = 11.0;
const HEADLINE: f32 = 21.0;
const NOTE: f32 = 18.0;
const LINE_ROW: f32 = 23.0;
const LINE_SIZE: f32 = 17.0;

/// How many lines `text` takes `width` points wide in `family` at `weight`, `size` points, as GPUI wraps it.
fn lines(cx: &App, text: &str, (family, weight): (&'static str, FontWeight), size: f32, width: f32) -> usize {
    let font = gpui::Font { weight, ..gpui::font(family) };
    let mut wrapper = cx.text_system().line_wrapper(font, gpui::px(size));
    text.split('\n').map(|p| wrapper.wrap_line(&[gpui::LineFragment::text(p)], gpui::px(width), gpui::IndentAdjustment::NoIndent).count() + 1).sum()
}

/// How wide `text` is in the display face at `size` points, its signs' advances summed.
fn width(cx: &App, text: &str, size: f32) -> f32 {
    let system = cx.text_system();
    let font = system.resolve_font(&gpui::Font { weight: FontWeight::BLACK, ..gpui::font(DISPLAY) });
    text.chars().filter_map(|ch| system.advance(font, gpui::px(size), ch).ok()).map(|a| f32::from(a.width)).sum()
}

/// The words' column as laid: its top, where its figure ends, and its parts, standing on the brand's band.
struct Column {
    top: f32,
    figure_foot: f32,
    words: Div,
}

fn column(l: &Laid, figure_text: String, cx: &App) -> Column {
    let (s, u, told) = (l.scene, l.u, l.told);
    let accent = ink(&l.light);
    let room = (INNER * u).round();
    let mut parts: Vec<(f32, Div)> = Vec::new();
    if !s.eyebrow.is_empty() {
        let tag = display(EYEBROW, u).text_color(shade(1.0)).whitespace_nowrap().child(s.eyebrow.clone());
        let pill = div().bg(accent).pl(at(6.0, u)).pr(at(6.0, u)).pt(at(3.5, u)).pb(at(3.0, u)).child(tag);
        parts.push(((EYEBROW * LEADING + 6.5) * u, div().flex().opacity(rise(told, 0.0, 0.2)).child(pill)));
    }
    // The figure as it stands once counted, measured: where the face makes it wider than its room, set that much smaller.
    let whole = s.count.filter(|n| *n > 0).map_or_else(|| s.figure.clone(), |n| format!("{}{}", figure(n), s.unit));
    let size = if s.size > 0.0 { s.size } else { 64.0 };
    let widest = whole.split('\n').map(|line| width(cx, line, size * u)).fold(0.0, f32::max);
    let size = size * (room / widest.max(1.0)).min(1.0);
    let figure_lines = figure_text.split('\n').count().max(1) as f32;
    let figure_height = figure_lines * size * LEADING * u;
    if !figure_text.is_empty() {
        // Lands with a blow: set larger, then back to its size, from its foot's corner.
        let slam = 1.0 + 0.45 * (1.0 - ((told - 0.14) / 0.26).clamp(0.0, 1.0)).powi(3);
        let figure = display(size * slam, u).absolute().left_0().bottom_0().whitespace_nowrap().text_color(accent).child(figure_text);
        parts.push((figure_height, div().relative().h(at(figure_height, 1.0)).opacity(rise(told, 0.14, 0.24)).child(figure)));
    }
    let figure_at = parts.len();
    if !s.headline.is_empty() {
        let n = lines(cx, &s.headline, (DISPLAY, FontWeight::BLACK), (HEADLINE * u).round(), room);
        parts.push((n as f32 * HEADLINE * LEADING * u, display(HEADLINE, u).opacity(rise(told, 0.34, 0.54)).child(s.headline.clone())));
    }
    if !s.note.is_empty() {
        let note = oni_i18n::spoken(&s.note);
        let n = lines(cx, &note, (FAMILY, FontWeight::MEDIUM), (NOTE * u).round(), room);
        parts.push((n as f32 * NOTE * WORDS_LEADING * u, words(NOTE, u).opacity(rise(told, 0.5, 0.8)).child(note)));
    }
    for (i, line) in s.lines.iter().enumerate() {
        let shown = rise(told, 0.35 + i as f32 * 0.08, 0.6 + i as f32 * 0.08);
        // A line wider than its room is set that much smaller.
        let wide = width(cx, &line.value, LINE_SIZE * u) + width(cx, &line.label, LINE_SIZE * u);
        let size = LINE_SIZE * ((INNER - SPACING) * u / wide.max(1.0)).min(1.0);
        let value = display(size, u).text_color(accent).child(line.value.clone());
        let row = div().h(at(LINE_ROW, u)).flex().items_center().gap(at(SPACING, u)).whitespace_nowrap().opacity(shown);
        parts.push((LINE_ROW * u, row.child(value).child(display(size, u).child(line.label.clone()))));
    }
    let height: f32 = parts.iter().map(|(h, _)| h).sum::<f32>() + SPACING * u * parts.len().saturating_sub(1) as f32;
    let top = (FOOT - GAP) * u - height;
    let figure_foot = top + parts.iter().take(figure_at).map(|(h, _)| h + SPACING * u).sum::<f32>() - if figure_at > 0 { SPACING * u } else { 0.0 };
    // Laid from its foot, so a line measured a point short never lifts it off the brand's band.
    let words = div().absolute().left(at(PAD, u)).bottom(at(FRAME.1 - FOOT + GAP, u)).w(at(INNER, u)).flex().flex_col().gap(at(SPACING, u));
    Column { top, figure_foot, words: words.children(parts.into_iter().map(|(_, d)| d)) }
}

/// The figure as it stands now: a count counted up as the scene tells itself, else its words.
fn figure_now(l: &Laid) -> String {
    match l.scene.count.filter(|n| *n > 0) {
        Some(n) => format!("{}{}", figure((n as f32 * rise(l.told, 0.14, 0.5)).round() as usize), l.scene.unit),
        None => l.scene.figure.clone(),
    }
}

/// A photo filling its box, the eye drifting `zoom` into it while its scene holds.
fn filling(picture: Arc<RenderImage>, (w, h): (f32, f32), zoom: f32, fit: ObjectFit) -> Div {
    let (zw, zh) = (w * (1.0 + zoom), h * (1.0 + zoom));
    let photo = img(picture).absolute().left(at((w - zw) / 2.0, 1.0)).top(at((h - zh) / 2.0, 1.0)).w(at(zw, 1.0)).h(at(zh, 1.0)).object_fit(fit);
    div().absolute().inset_0().overflow_hidden().child(photo)
}

/// What fills a frame under its words: its own light blurred until its photos come out of a white flash, and the
/// veil the words are read on, from above their top down.
fn bleed(l: &Laid, words_top: f32, exposed: bool, photos: Div) -> Div {
    let (u, told) = (l.u, l.told);
    let exposure = if exposed { l.exposure } else { 0.0 };
    let mut bleed = div().absolute().inset_0().overflow_hidden();
    if let Some(backdrop) = l.light.backdrop.clone().filter(|_| exposure < 1.0) {
        bleed = bleed.child(img(backdrop).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).opacity(rise(told, 0.0, 0.3) * (1.0 - exposure)));
    }
    bleed = bleed.child(photos.opacity(exposure * rise(told, 0.0, 0.16)));
    let fall = |from: f32, to: f32| linear_gradient(180.0, linear_color_stop(shade(from), 0.0), linear_color_stop(shade(to), 1.0));
    let (veil_top, veil_foot) = (words_top - FADE * u, words_top + VEILED * u);
    bleed = bleed.child(div().absolute().left_0().right_0().top(at(veil_top, 1.0)).h(at(veil_foot - veil_top, 1.0)).bg(fall(0.0, VEIL)));
    bleed = bleed.child(div().absolute().left_0().right_0().top(at(veil_foot, 1.0)).bottom_0().bg(fall(VEIL, VEIL_FOOT)));
    // The frame exposed: a flash of white its photos come out of, as the scene is told or as they are developed.
    let flash = if exposed { (1.0 - rise(told, 0.02, 0.26)).max(1.0 - exposure) } else { 0.0 };
    bleed.child(div().absolute().inset_0().bg(c(SELECTED)).opacity(flash))
}

/// One photo and the scene's words: the photo fills the frame under them, or a print is laid whole above them.
pub fn hero(l: &Laid, cx: &App) -> Div {
    let u = l.u;
    let size = (FRAME.0 * u, FRAME.1 * u);
    let column = column(l, figure_now(l), cx);
    let photo = l.photos.first().cloned().flatten();
    let scene = div().absolute().inset_0();
    if l.scene.kind != Kind::Print {
        let photos = div().absolute().inset_0().children(photo.clone().map(|p| filling(p, size, 0.08 * l.drift, ObjectFit::Cover)));
        return scene.child(bleed(l, column.top, photo.is_some(), photos)).child(column.words);
    }
    let Some(photo) = photo else { return scene.child(column.words) };
    let shape = photo.size(0);
    let ratio = shape.height.0 as f32 / (shape.width.0 as f32).max(1.0);
    let room_h = column.top - GAP * u - ROOM_TOP * u;
    let w = (INNER * u).min(room_h / ratio);
    let h = w * ratio;
    let (x, y) = (PAD * u + (INNER * u - w) / 2.0, ROOM_TOP * u + room_h - h + (1.0 - rise(l.told, 0.0, 0.3)) * 26.0 * u);
    let edge = 2.5 * u;
    let inside = div().absolute().left(at(edge, 1.0)).top(at(edge, 1.0)).w(at(w - 2.0 * edge, 1.0)).h(at(h - 2.0 * edge, 1.0)).overflow_hidden();
    let inside = inside.bg(c(brand::GROUND)).child(filling(photo, (w - 2.0 * edge, h - 2.0 * edge), 0.06 * l.drift, ObjectFit::Contain));
    let flash = div().absolute().inset_0().bg(c(SELECTED)).opacity(1.0 - rise(l.told, 0.02, 0.26));
    let shadow = gpui::BoxShadow { color: shade(0.6), offset: gpui::point(gpui::px(0.0), at(8.0, u)), blur_radius: at(18.0, u), spread_radius: gpui::px(0.0), inset: false };
    let print = div().absolute().left(at(x, 1.0)).top(at(y, 1.0)).w(at(w, 1.0)).h(at(h, 1.0)).bg(c(brand::PAPER)).shadow(vec![shadow]);
    scene.child(print.opacity(rise(l.told, 0.0, 0.16)).child(inside.child(flash))).child(column.words)
}

/// A wall of photos two across, from one edge of the film to the other, down to the figure's foot.
pub fn mosaic(l: &Laid, cx: &App) -> Div {
    let u = l.u;
    let column = column(l, figure_now(l), cx);
    let n = l.photos.len();
    let rows = n.div_ceil(2).max(1) as f32;
    let (left, between) = (BAND * u, 3.0 * u);
    let cell = (FRAME.0 * u - 2.0 * left - between) / 2.0;
    let cell_h = (column.figure_foot - (rows - 1.0) * between) / rows;
    let tile = |(i, photo): (usize, &Option<Arc<RenderImage>>)| {
        let (x, y) = (left + (i % 2) as f32 * (cell + between), (i / 2) as f32 * (cell_h + between));
        let tile = div().absolute().left(at(x, 1.0)).top(at(y, 1.0)).w(at(cell, 1.0)).h(at(cell_h, 1.0)).overflow_hidden();
        let tile = tile.opacity(rise(l.told, i as f32 * 0.05, 0.2 + i as f32 * 0.05));
        tile.children(photo.clone().map(|p| filling(p, (cell, cell_h), 0.08 * l.drift, ObjectFit::Cover)))
    };
    let wall = div().absolute().inset_0().children(l.photos.iter().enumerate().map(tile));
    div().absolute().inset_0().child(bleed(&Laid { exposure: 1.0, ..clone(l) }, column.top, true, wall)).child(column.words)
}

/// The year's colours: for each, a slice of the photo nearest it, as wide as the colour's share, from the frame's top
/// down to a block of the colour itself, over the words.
pub fn palette(l: &Laid, cx: &App) -> Div {
    let u = l.u;
    let column = column(l, l.scene.figure.clone(), cx);
    let height = column.top - GAP * u;
    let slice = |(i, (rgb, share)): (usize, &([u8; 3], f32))| {
        let risen = rise(l.told, 0.05 + i as f32 * 0.08, 0.4 + i as f32 * 0.08);
        let colour = raw(u32::from_be_bytes([rgb[0], rgb[1], rgb[2], 0xff]));
        let photo = l.photos.get(i).cloned().flatten().map(|p| img(p).w_full().h(at(height - 44.0 * u, 1.0)).object_fit(ObjectFit::Cover));
        let block = div().absolute().left_0().right_0().top(at(height * (1.0 - risen), 1.0)).h(at(height, 1.0)).bg(colour).children(photo);
        div().relative().h_full().flex_basis(gpui::px(0.0)).flex_grow(*share).min_w(at(22.0, u)).overflow_hidden().child(block)
    };
    let slices = div().absolute().left(at(BAND, u)).right(at(BAND, u)).top_0().h(at(height, 1.0)).flex().gap(at(3.0, u));
    div().absolute().inset_0().child(column.words).child(slices.children(l.scene.swatches.iter().enumerate().map(slice)))
}

fn clone<'a>(l: &Laid<'a>) -> Laid<'a> {
    Laid { scene: l.scene, u: l.u, told: l.told, drift: l.drift, number: l.number, photos: l.photos.clone(), light: l.light.clone(), exposure: l.exposure }
}
