//! The contact sheet's print around its frames: each frame's place on its roll in amber under its picture, as a film's
//! edge print, and the logo under a full row, sized and placed as the view lays the sheet.

use super::Landed;
use crate::ds::theme::{self, px};
use gpui::{AnyElement, FontWeight, Window, div, img, prelude::*};
use oni_engine::contact::{MARGIN, NUMBER, under};
use oni_engine::viewport::Rect;

/// The whole sheet's box on the canvas under the view its landing lies by, in drawable pixels.
pub(super) fn sheet_box(l: &Landed) -> Rect {
    l.view.0.placement(l.full, l.view.1).image
}

/// Each number and the logo where the view lays the sheet; the numbers off the canvas are left out.
pub(super) fn marks(l: &Landed, window: &Window) -> Vec<AnyElement> {
    let Some(contact) = l.contact.as_ref() else { return Vec::new() };
    let s = f64::from(window.scale_factor());
    let (x0, y0, w, _) = sheet_box(l);
    let k = w / l.full.0.max(1.0);
    // The sheet scales with the view: each length rounded to a whole point where it is laid.
    let at = |v: f64| px((v / s).round() as f32);
    let (size, band) = (NUMBER as f64 * k, MARGIN as f64 * k);
    let (cw, ch) = l.view.1;
    let weight = FontWeight(theme::SHEET_NUMBER_WEIGHT);
    let [_, ink, _] = theme::SHEET_INKS;
    let mut out: Vec<AnyElement> = under(&contact.numbers, &contact.sheet.pictures)
        .into_iter()
        .map(|(x, y, n)| (x0 + x * k, y0 + y * k, n))
        .filter(|(x, y, _)| *x < cw && *y < ch && *x + 4.0 * size > 0.0 && *y + band > 0.0)
        .map(|(x, y, n)| {
            let number = div().absolute().left(at(x)).top(at(y)).h(at(band)).flex().items_center();
            number.text_size(at(size)).font_weight(weight).text_color(theme::raw(ink)).child(n.to_string()).into_any_element()
        })
        .collect();
    if let (Some(logo), Some((bx, by, bw, bh))) = (contact.logo.clone(), contact.sheet.band) {
        out.push(img(logo).absolute().left(at(x0 + bx * k)).top(at(y0 + by * k)).w(at(bw * k)).h(at(bh * k)).into_any_element());
    }
    out
}
