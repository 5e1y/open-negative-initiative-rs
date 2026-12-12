//! The file's estimated weight: the first photo's reduced decode rendered at the scale the file is written at and encoded
//! as it would be, then extrapolated to its pixels, off the interface thread.

use crate::studio::Studio;
use gpui::Context;
use oni_engine::render::{self, Reading};
use std::path::Path;

/// What was last asked, the photo, its edit and the export's settings, and what it weighed.
#[derive(Default)]
pub struct Weight {
    asked: String,
    pub weighed: Option<u64>,
}

impl Studio {
    /// The first photo weighed again once it, its edit or the export's settings moved; a contact sheet is not weighed.
    pub(crate) fn weigh_export(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned() else { return };
        let Some(path) = self.export_targets().first().cloned().filter(|_| !self.on_contact_sheet()) else { return };
        let export = self.export_kept();
        let open = self.editing && path == self.path();
        let edit = if open { serde_json::to_string(self.settings()).unwrap_or_default() } else { String::new() };
        let key = format!("{path}\n{edit}\n{}", export.raw_value());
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
            let (fw, fh) = oni_engine::export::cropped_size(negative.full(), &settings);
            let (w, h) = export.resize.output_size(fw, fh);
            let sample = oni_engine::export::sample(&engine, &negative, &settings, export.resize.scale(fw, fh))?;
            Some(oni_export::estimate(&sample, w * h, &export))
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
