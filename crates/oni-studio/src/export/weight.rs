//! The file's estimated weight: the first photo's reduced decode rendered at the scale the file draws it at and encoded
//! as it would be, then extrapolated to the file's pixels, off the interface thread.

use crate::studio::Studio;
use gpui::Context;
use oni_engine::render::{self, Reading};
use oni_export::resize::Resize;
use std::path::Path;

/// The scale the first photo of `full` pixels is drawn at in the file, and the file's pixels; on a contact sheet of
/// `sheet` (its pixels and its first tile's longest side), the photo's tile in the whole sheet as `resize` caps it.
pub fn weighed_at(resize: Resize, (fw, fh): (f64, f64), sheet: Option<((f64, f64), f64)>) -> (f64, f64) {
    let ((w, h), tile) = sheet.unwrap_or(((fw, fh), fw.max(fh)));
    let (ow, oh) = resize.output_size(w, h);
    (resize.scale(w, h) * tile / fw.max(fh), ow * oh)
}

/// What was last asked, the photo, its edit and the export's settings, and what it weighed.
#[derive(Default)]
pub struct Weight {
    asked: String,
    pub weighed: Option<u64>,
}

impl Studio {
    /// The first photo weighed again once it, its edit, the export's settings or the contact sheet's frames moved; a
    /// sheet waits for every frame's shape.
    pub(crate) fn weigh_export(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned() else { return };
        let Some(path) = self.export_targets().first().cloned() else { return };
        let sheet = match self.on_contact_sheet() {
            true => match self.sheet_drawn() {
                Some(drawn) => Some(drawn),
                None => return,
            },
            false => None,
        };
        let export = self.export_kept();
        let open = self.editing && path == self.path();
        let edit = if open { serde_json::to_string(self.settings()).unwrap_or_default() } else { String::new() };
        let key = format!("{path}\n{edit}\n{}\n{sheet:?}", export.raw_value());
        if key == self.export.sheet.weight.asked {
            return;
        }
        self.export.sheet.weight = Weight { asked: key.clone(), weighed: None };
        let settings = match open {
            true => self.settings().clone(),
            false => oni_settings::sidecar::read(Path::new(&path), oni_decode::decodes_via_mosaic(Path::new(&path))).map(|l| l.settings).unwrap_or_default(),
        };
        let (tx, rx) = futures::channel::oneshot::channel();
        let weigh = move || {
            let negative = engine.prepare(render::decode(Path::new(&path), Reading::of(&settings)).ok()?).ok()?;
            let full = oni_engine::export::cropped_size(negative.full(), &settings);
            let (scale, pixels) = weighed_at(export.resize, full, sheet);
            let sample = oni_engine::export::sample(&engine, &negative, &settings, scale)?;
            Some(oni_export::estimate(&sample, pixels, &export))
        };
        let _ = std::thread::Builder::new().name("export estimate".into()).spawn(move || {
            let _ = tx.send(weigh());
        });
        cx.spawn(async move |this, cx| {
            let weighed = rx.await.ok().flatten();
            this.update(cx, |this, cx| {
                if this.export.sheet.weight.asked == key {
                    this.export.sheet.weight.weighed = weighed;
                    cx.notify();
                }
            })
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_sheet_weighs_its_whole_pixels_with_its_first_photo_drawn_at_its_tiles_scale() {
        let photo = (6000.0, 4000.0);
        assert_eq!(weighed_at(Resize::Full, photo, None), (1.0, 24e6), "a photo is drawn whole over its own pixels");
        let sheet = Some(((2200.0, 900.0), 1024.0));
        let (scale, pixels) = weighed_at(Resize::Full, photo, sheet);
        assert_eq!(pixels, 2200.0 * 900.0, "a sheet weighs its own pixels, not its first photo's");
        assert!((scale - 1024.0 / 6000.0).abs() < 1e-12, "its photo drawn at the tile's scale: {scale}");
        let (capped, pixels) = weighed_at(Resize::LongestEdge(1100), photo, sheet);
        assert_eq!(pixels, 1100.0 * 450.0, "a size typed caps the whole sheet");
        assert!((capped - scale / 2.0).abs() < 1e-12, "twin: the tile shrinks with the sheet: {capped}");
    }
}
