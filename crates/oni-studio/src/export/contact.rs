//! The contact sheet the export writes, fitted to the export's card: its black ground, each frame's picture at its place
//! with its number in amber under it as a film's edge print, and the logo's band under a full row.

use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{Div, FontWeight, ObjectFit, RenderImage, Stateful, div, img, prelude::*};
use oni_engine::contact::sheet::{Sheet, laid};
use oni_engine::contact::{MARGIN, NUMBER, UNKNOWN, under};
use std::sync::Arc;

/// The scale that fits `sheet` inside `room`, and its corner there, centred both ways.
pub fn fitted(sheet: &Sheet, room: (f32, f32)) -> (f64, (f64, f64)) {
    let (w, h) = (f64::from(room.0.max(0.0)), f64::from(room.1.max(0.0)));
    let k = (w / sheet.size.0.max(1.0)).min(h / sheet.size.1.max(1.0));
    (k, ((w - sheet.size.0 * k) / 2.0, (h - sheet.size.1 * k) / 2.0))
}

impl Studio {
    /// Every frame's shape in the export's order, once all are read: the sheet the file draws is laid on them.
    pub(crate) fn sheet_shapes(&self) -> Option<Vec<(f64, f64)>> {
        self.export.sheet.line.sizes.iter().copied().collect()
    }

    /// The contact sheet's pixels as its file draws them, and its first tile's longest side, once every shape is read.
    pub(crate) fn sheet_drawn(&self) -> Option<((f64, f64), f64)> {
        let sheet = laid(&self.sheet_shapes()?);
        let (w, h) = sheet.drawn(1.0);
        let &(_, _, tw, th) = sheet.pictures.first()?;
        Some(((f64::from(w), f64::from(h)), tw.max(th)))
    }

    /// The sheet as laid on the frames' shapes, a shape not yet read taken as 3:2's.
    fn sheet_laid(&self) -> Sheet {
        let shapes: Vec<(f64, f64)> = self.export.sheet.line.sizes.iter().map(|s| s.unwrap_or(UNKNOWN)).collect();
        laid(&shapes)
    }

    /// The logo of the sheet's band drawn once at the band's full width, as the file prints it; none under a short row.
    pub(crate) fn lay_sheet_logo(&mut self) {
        let Some(band) = self.on_contact_sheet().then(|| self.sheet_laid().band).flatten() else { return };
        let width = band.2 as usize;
        if self.export.sheet.logo.as_ref().is_some_and(|(w, _)| *w == width) {
            return;
        }
        let [.., ink] = theme::SHEET_INKS.map(|v| [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8].map(|c| f32::from(c) / 255.0));
        let plate = oni_engine::contact::logo::drawn(width, ink);
        // The plate holds each ink times its coverage: GPUI's images take it unmultiplied.
        let unmultiplied = |p: &[f32; 4]| {
            let a = p[3].max(1e-6);
            [p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        };
        let rgba: Vec<u8> = plate.pixels.iter().flat_map(unmultiplied).collect();
        self.export.sheet.logo = crate::gallery::picture(rgba, plate.width, plate.height).map(|logo| (width, logo));
    }

    /// The sheet fitted to `room`: every length laid on a whole point, each tile its photo's.
    pub(crate) fn sheet_preview(&self, room: (f32, f32)) -> Stateful<Div> {
        let sheet = self.sheet_laid();
        let (k, (x0, y0)) = fitted(&sheet, room);
        let at = |v: f64| px(v.round() as f32);
        let [ground, ink, _] = theme::SHEET_INKS;
        let paths = &self.export.sheet.line.paths;
        let tile = |(i, &(x, y, w, h)): (usize, &(f64, f64, f64, f64))| {
            let shown = paths.get(i).and_then(|p| self.shown_tile(&p.to_string_lossy())).map(|t: Arc<RenderImage>| img(t).size_full().object_fit(ObjectFit::Fill));
            div().absolute().left(at(x0 + x * k)).top(at(y0 + y * k)).w(at(w * k)).h(at(h * k)).children(shown)
        };
        let (size, band) = (NUMBER as f64 * k, MARGIN as f64 * k);
        let number = |(x, y, n): (f64, f64, usize)| {
            let label = div().absolute().left(at(x0 + x * k)).top(at(y0 + y * k)).h(at(band)).flex().items_center().text_size(at(size));
            label.font_weight(FontWeight(theme::SHEET_NUMBER_WEIGHT)).text_color(theme::raw(ink)).child(n.to_string())
        };
        let numbers = under(&self.export.sheet.line.numbers, &sheet.pictures).into_iter().map(number);
        let logo = sheet.band.zip(self.export.sheet.logo.clone()).map(|((bx, by, bw, bh), (_, logo))| {
            img(logo).absolute().left(at(x0 + bx * k)).top(at(y0 + by * k)).w(at(bw * k)).h(at(bh * k))
        });
        let paper = div().absolute().left(at(x0)).top(at(y0)).w(at(sheet.size.0 * k)).h(at(sheet.size.1 * k)).bg(theme::raw(ground));
        div().id("export-sheet-preview").absolute().inset_0().child(paper).children(sheet.pictures.iter().enumerate().map(tile)).children(numbers).children(logo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_fits_its_room_on_its_narrower_side_and_stands_centred() {
        let sheet = laid(&[(3.0, 2.0); 7]);
        let wide = (sheet.size.0 as f32 * 2.0, sheet.size.1 as f32);
        let (k, (x, y)) = fitted(&sheet, wide);
        // The room is in points as f32: a few parts in ten million of it are rounding.
        assert!((k - 1.0).abs() < 1e-6, "a room twice as wide fits the sheet on its height: {k}");
        assert!((x - sheet.size.0 / 2.0).abs() < 1e-3 && y.abs() < 1e-3, "centred across: {x}, {y}");
        // Twin: the room turned tall fits it on its width instead, centred down.
        let tall = (sheet.size.0 as f32, sheet.size.1 as f32 * 2.0);
        let (k, (x, y)) = fitted(&sheet, tall);
        assert!((k - 1.0).abs() < 1e-6 && x.abs() < 1e-3 && (y - sheet.size.1 / 2.0).abs() < 1e-3, "{k}, {x}, {y}");
    }
}
