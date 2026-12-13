//! Auto De-dust: DETECT reads the framed frame at full resolution off the interface thread, the specks past the
//! window's dense end ringed on the canvas at the Sensitivity the hand sets, REMOVE lays them as one step.

use crate::ds::Told;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, ObjectFit, RenderImage, div, img, prelude::*};
use crate::ds::theme::px;
use std::sync::Arc;
use oni_engine::preferences::{DUST_SENSITIVITY, Preferences};
use oni_core::Command;
use oni_i18n::{tr, trn};
use oni_measure::dust::{self, Limits};
use oni_settings::PipelineSettings;
use oni_settings::frame::Geometry;
use oni_settings::geometry::Placing;
use oni_settings::id::Id;
use std::path::Path;
use oni_engine::viewport::Size;

/// The Sensitivity's rail, the studio's own value.
pub const SENSITIVITY: &str = "dedust.sensitivity";

/// The mask's long side the reading draws, about a 6K window's picture.
const MASK_SIDE: usize = 3072;

/// The specks a reading found, kept with the map from the framed frame back to the scan.
struct Specks {
    reading: dust::Reading,
    placing: Placing,
}

impl Specks {
    fn count(&self, sensitivity: f32) -> usize {
        self.reading.at(sensitivity).len()
    }

    /// Each speck's bounds on the framed frame, in fractions: left, top, width, height.
    fn rings(&self, sensitivity: f32) -> Vec<[f64; 4]> {
        dust::rings(&self.reading.at(sensitivity), self.reading.width, self.reading.height)
    }

    /// The photo with a correction on each speck found at `sensitivity`.
    fn laid(&self, sensitivity: f32, s: &PipelineSettings) -> PipelineSettings {
        let mut next = s.clone();
        next.corrections.extend(dust::corrections(&self.reading.at(sensitivity), self.reading.width, self.reading.height, &self.placing));
        next
    }
}

/// What a reading was made on: a change to any of it leaves its finds no longer standing.
#[derive(PartialEq)]
struct Read {
    path: String,
    corrections: Vec<Id>,
    geometry: Geometry,
    limits: Limits,
}

impl Read {
    fn of(path: &str, s: &PipelineSettings) -> Read {
        Read { path: path.to_string(), corrections: s.corrections.iter().map(|c| c.id).collect(), geometry: s.geometry, limits: Limits::of(s) }
    }
}

#[derive(Default)]
pub struct Finder {
    found: Option<(Read, Specks)>,
    /// The veil drawn for the reading standing, at the notch it was drawn at.
    veil: Option<(u32, Arc<RenderImage>)>,
    busy: bool,
    /// From 0 to 1, kept for every photo and launch.
    pub sensitivity: f32,
}

impl Finder {
    /// Whether a reading runs.
    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn load(support: &Path) -> Finder {
        let kept = Preferences::load(support).value(DUST_SENSITIVITY).and_then(serde_json::Value::as_f64);
        Finder { sensitivity: kept.map_or(0.0, |v| v as f32), ..Finder::default() }
    }
}

impl Studio {
    /// The specks standing on the photo as it reads now.
    fn standing(&self) -> Option<&Specks> {
        let (read, found) = self.editor.finder.found.as_ref()?;
        (*read == Read::of(self.path(), self.settings())).then_some(found)
    }

    /// How many specks stand at the Sensitivity, none before a reading.
    pub fn dust_found(&self) -> Option<usize> {
        self.standing().map(|f| f.count(self.editor.finder.sensitivity))
    }

    /// DETECT: the photo decoded whole and framed, then read for specks, all off the interface thread.
    pub fn detect(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned().filter(|_| !self.editor.finder.busy) else { return };
        self.editor.finder.busy = true;
        cx.notify();
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = move || {
            let decoded = oni_engine::render::decode_full(Path::new(&path), oni_engine::render::Reading::of(&s)).ok()?;
            let full = engine.full(decoded).ok()?;
            let scan = full.extent();
            let (width, framed) = engine.lock().and_then(|mut e| e.framed_whole(&full, &s)).ok()?;
            let reading = dust::read(&framed, width, &Limits::of(&s), MASK_SIDE);
            Some((Read::of(&path, &s), Specks { reading, placing: s.placing((f64::from(scan.w), f64::from(scan.h))) }))
        };
        let _ = std::thread::Builder::new().name("finder".into()).spawn(move || drop(tx.send(read())));
        cx.spawn(async move |this, cx| {
            let found = rx.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.editor.finder.busy = false;
                this.editor.finder.found = found;
                this.veil_again(true, cx);
            });
        })
        .detach();
    }

    /// REMOVE: what the reading finds at the Sensitivity laid as one step, the reading gone with it.
    pub fn remove_found(&mut self, cx: &mut Context<Self>) {
        let at = self.editor.finder.sensitivity;
        let Some(next) = self.standing().filter(|f| f.count(at) > 0).map(|f| f.laid(at, self.settings())) else { return };
        self.editor.finder.found = None;
        self.veil_again(true, cx);
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// The Sensitivity set to `at`, kept for every photo and launch.
    pub fn sense(&mut self, at: f32, cx: &mut Context<Self>) {
        self.editor.finder.sensitivity = at.clamp(0.0, 1.0);
        let _ = Preferences::load(&self.support).set(DUST_SENSITIVITY, f64::from(self.editor.finder.sensitivity).into());
        self.veil_again(false, cx);
    }

    /// The veil drawn again for a `fresh` reading or where its notch moved, the image it replaces let go.
    fn veil_again(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let at = self.editor.finder.sensitivity;
        let notch = dust::notch(at);
        let map = self.editor.finder.found.as_ref().map(|(_, f)| &f.reading.map);
        if fresh || map.map(|_| notch) != self.editor.finder.veil.as_ref().map(|(n, _)| *n) {
            let colour = crate::ds::theme::hex(theme::SCRIM.now());
            let drawn = map.and_then(|m| {
                let mask = oni_engine::display::dust_mask(&m.texels, notch, [colour.r, colour.g, colour.b, colour.a]);
                crate::gallery::picture(mask, m.width as usize, m.height as usize).map(|p| (notch, p))
            });
            if let Some((_, old)) = std::mem::replace(&mut self.editor.finder.veil, drawn) {
                cx.drop_image(old, None);
            }
        }
        cx.notify();
    }

    /// Automatic's body: the Sensitivity, DETECT and REMOVE, and what the reading found.
    pub fn finder_block(&self, cx: &Context<Self>) -> gpui::Div {
        let at = self.editor.finder.sensitivity;
        let count = self.dust_found();
        let key = |id: &str, text: &str, on: bool| crate::ds::cap(format!("dedust-{id}"), None, text, crate::ds::theme::KEYCAP, on).flex_1();
        // DETECT keeps its word, out of reach while it reads or while its reading shows, which answers every Sensitivity.
        let detect = key("detect", tr("DETECT"), !self.editor.finder.busy && count.is_none()).on_click(cx.listener(|this, _e, _w, cx| this.detect(cx)));
        let detect = detect.told(tr("Reads this photo for dust past the roll's whites on a negative, its blacks on a positive; nothing changes until you remove it."));
        let remove = key("remove", tr("REMOVE"), count.is_some_and(|n| n > 0)).on_click(cx.listener(|this, _e, _w, cx| this.remove_found(cx)));
        let remove = remove.told(tr("Lays one patch on each speck of dust ringed."));
        let rail = crate::ds::rail::rail(SENSITIVITY, crate::ds::rail::Rail { at: oni_params::Shown::Same(at), rest: Vec::new(), levels: Vec::new(), ground: None });
        let rail = rail.on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, e: &gpui::MouseDownEvent, _w, cx| this.press_track(SENSITIVITY, e, cx)));
        let sensitivity = self.own_row(crate::editor::panel::own::Own::Sensitivity, oni_i18n::marked("Sensitivity"), rail, cx);
        let note = count.map(|n| match n {
            0 if at >= 1.0 => tr("No dust found, even at full Sensitivity").to_string(),
            0 => tr("No dust found: raise Sensitivity to catch fainter specks").to_string(),
            n => trn("{n} speck of dust ringed", "{n} specks of dust ringed", n as u64),
        });
        let keys = div().flex().gap(px(theme::SPACE_SM)).child(detect).child(remove);
        let note = note.map(|n| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(n));
        div().flex().flex_col().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).child(sensitivity).child(keys).children(note)
    }

    /// The open photo's frame while De-dust shows it alone, where its marks, its reading's veil and rings lie.
    pub(crate) fn dust_frame(&self, cx: &Context<Self>) -> Option<(Size, Size, f64)> {
        let alone = self.canvas.read(cx).shown.as_ref().is_some_and(|l| l.contact.is_none());
        self.frame(cx).filter(|_| alone && self.editor.tab == oni_params::Tab::Dedust)
    }

    /// The frame under the veil but for what the reading standing reads, laid over the framed frame.
    pub fn found_veil(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let ((_, veil), Some((_, _, backing))) = (self.editor.finder.veil.as_ref().filter(|_| self.standing().is_some())?, self.dust_frame(cx)) else {
            return None;
        };
        let (x, y, w, h) = self.canvas.read(cx).shown.as_ref()?.placed;
        // The veil lies on the photo, on the screen's own pixels.
        let at = |v: f64| gpui::px((v / backing) as f32);
        let d = div().absolute().left(at(x)).top(at(y)).w(at(w)).h(at(h));
        Some(d.child(img(veil.clone()).size_full().object_fit(ObjectFit::Fill)).into_any_element())
    }

    /// Each find standing ringed on the canvas, a few points clear of its bounds, over the corrections' own marks.
    pub fn found_rings(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let marks: Vec<AnyElement> = self.correction_marks(cx).into_iter().chain(self.source_marks(cx)).collect();
        let (Some(found), Some((_, _, backing))) = (self.standing(), self.dust_frame(cx)) else { return marks };
        let Some((x, y, w, h)) = self.canvas.read(cx).shown.as_ref().map(|l| l.placed) else { return marks };
        let clear = 3.0;
        let ring = |r: [f64; 4]| {
            let (left, top) = ((x + r[0] * w) / backing - clear, (y + r[1] * h) / backing - clear);
            let (wide, tall) = (r[2] * w / backing + 2.0 * clear, r[3] * h / backing + 2.0 * clear);
            let (left, top, wide, tall) = (left.round(), top.round(), wide.round(), tall.round());
            let d = div().absolute().left(px(left as f32)).top(px(top as f32)).w(px(wide as f32)).h(px(tall as f32));
            d.rounded_full().border_1().border_color(c(theme::SELECTED)).into_any_element()
        };
        marks.into_iter().chain(found.rings(self.editor.finder.sensitivity).into_iter().map(ring)).collect()
    }
}
