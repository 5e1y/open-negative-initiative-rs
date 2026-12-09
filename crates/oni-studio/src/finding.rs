//! A mode's finder in the editor, as the app's Auto De-dust: DETECT reads the framed frame at full resolution off the
//! interface thread, its finds ringed on the canvas at the Sensitivity the hand sets, REMOVE lays them as one step.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, ObjectFit, RenderImage, SharedString, div, img, prelude::*, px};
use std::sync::Arc;
use oni_engine::preferences::{DUST_SENSITIVITY, Preferences};
use oni_core::Command;
use oni_i18n::{tr, trn};
use oni_measure::dust::Limits;
use oni_params::{Found, Mode};
use oni_settings::PipelineSettings;
use oni_settings::frame::Geometry;
use oni_settings::id::Id;
use std::path::Path;

/// The Sensitivity's step on its keys.
const STEP: f32 = 0.1;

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
    found: Option<(Read, Box<dyn Found>)>,
    /// The veil drawn for the reading standing, at the notch it was drawn at.
    veil: Option<(u32, Arc<RenderImage>)>,
    busy: bool,
    /// From 0 to 1, kept for every photo and launch as the app keeps it.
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
    /// The finds standing on the photo as it reads now.
    pub fn standing(&self) -> Option<&dyn Found> {
        let (read, found) = self.finder.found.as_ref()?;
        (*read == Read::of(self.path(), self.settings())).then_some(found.as_ref())
    }

    /// DETECT: the photo decoded whole and framed, then read by `m`'s finder, all off the interface thread.
    pub fn detect(&mut self, m: &'static dyn Mode, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned().filter(|_| !self.finder.busy) else { return };
        self.finder.busy = true;
        cx.notify();
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = move || {
            let decoded = oni_engine::render::decode_full(Path::new(&path), oni_engine::render::Reading::of(&s)).ok()?;
            let full = engine.full(decoded).ok()?;
            let scan = full.extent();
            let (width, framed) = engine.lock().and_then(|mut e| e.framed_whole(&full, &s)).ok()?;
            let found = m.find(&framed, width, &s, &s.placing((f64::from(scan.w), f64::from(scan.h))))?;
            Some((Read::of(&path, &s), found))
        };
        let _ = std::thread::Builder::new().name("finder".into()).spawn(move || drop(tx.send(read())));
        cx.spawn(async move |this, cx| {
            let found = rx.await.ok().flatten();
            let _ = this.update(cx, |this, cx| {
                this.finder.busy = false;
                this.finder.found = found;
                this.veil_again(true, cx);
            });
        })
        .detach();
    }

    /// REMOVE: what the reading finds at the Sensitivity laid as one step, the reading gone with it.
    pub fn remove_found(&mut self, cx: &mut Context<Self>) {
        let at = self.finder.sensitivity;
        let Some(next) = self.standing().filter(|f| f.count(at) > 0).map(|f| f.lay(at, self.settings())) else { return };
        self.finder.found = None;
        self.veil_again(true, cx);
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// The Sensitivity set to `at`, kept for every photo and launch.
    pub fn sense(&mut self, at: f32, cx: &mut Context<Self>) {
        self.finder.sensitivity = at.clamp(0.0, 1.0);
        let _ = Preferences::load(&self.support).set(DUST_SENSITIVITY, f64::from(self.finder.sensitivity).into());
        self.veil_again(false, cx);
    }

    /// The veil drawn again for a `fresh` reading or where its notch moved, the image it replaces let go.
    fn veil_again(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let at = self.finder.sensitivity;
        let veil = self.finder.found.as_ref().and_then(|(_, f)| f.veil(at));
        if fresh || veil.as_ref().map(|v| v.notch) != self.finder.veil.as_ref().map(|(n, _)| *n) {
            let colour = crate::theme::hex(theme::SCRIM);
            let drawn = veil.and_then(|v| {
                let mask = oni_engine::display::dust_mask(v.texels, v.notch, [colour.r, colour.g, colour.b, colour.a]);
                crate::gallery::picture(mask, v.width as usize, v.height as usize).map(|p| (v.notch, p))
            });
            if let Some((_, old)) = std::mem::replace(&mut self.finder.veil, drawn) {
                cx.drop_image(old, None);
            }
        }
        cx.notify();
    }

    /// The finder's keys under the mode's: DETECT and REMOVE, the Sensitivity, and what the reading found.
    pub fn finder_block(&self, m: &'static dyn Mode, cx: &Context<Self>) -> Option<gpui::Div> {
        let label = m.finder()?;
        let at = self.finder.sensitivity;
        let count = self.standing().map(|f| f.count(at));
        let key = |id: &str, text: String, on: bool| {
            div()
                .id(SharedString::from(format!("{id}-{}", m.id())))
                .flex_1()
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c(if on { theme::TEXT } else { theme::TEXT_TERTIARY }))
                .when(on, |k| k.cursor_pointer())
                .child(text)
        };
        let detect = if self.finder.busy { "…".to_string() } else { tr(label).to_string() };
        let detect = key("detect", detect, !self.finder.busy && count.is_none()).on_click(cx.listener(move |this, _e, _w, cx| this.detect(m, cx)));
        let remove = key("remove-found", tr("REMOVE").to_string(), count.is_some_and(|n| n > 0)).on_click(cx.listener(|this, _e, _w, cx| this.remove_found(cx)));
        let step = |glyph: &'static str, by: f32| {
            let id = SharedString::from(format!("sense-{glyph}"));
            let k = div().id(id).w(px(22.0)).h(px(22.0)).flex().items_center().justify_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
            k.cursor_pointer().child(glyph).on_click(cx.listener(move |this, _e, _w, cx| this.sense(this.finder.sensitivity + by, cx)))
        };
        let sensitivity = div()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_SM))
            .child(div().flex_1().text_color(c(theme::TEXT)).child(tr("Sensitivity").to_string()))
            .child(div().text_color(c(theme::TEXT_SECONDARY)).child(format!("{:.0}%", at * 100.0)))
            .child(step("−", -STEP))
            .child(step("+", STEP));
        let note = count.map(|n| match n {
            0 if at >= 1.0 => tr("No dust found, even at full Sensitivity").to_string(),
            0 => tr("No dust found: raise Sensitivity to catch fainter specks").to_string(),
            n => trn("{n} speck of dust ringed", "{n} specks of dust ringed", n as u64),
        });
        let keys = div().flex().gap(px(theme::SPACE_XS)).child(detect).child(remove);
        let note = note.map(|n| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(n));
        Some(div().flex().flex_col().gap(px(theme::SPACE_XS)).text_size(px(theme::LABEL_SIZE)).child(sensitivity).child(keys).children(note))
    }

    /// The frame under the veil but for what the reading standing reads, laid over the framed frame.
    pub fn found_veil(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let ((_, veil), Some((_, _, backing))) = (self.finder.veil.as_ref().filter(|_| self.standing().is_some())?, self.frame(cx)) else { return None };
        let (x, y, w, h) = self.canvas.read(cx).shown.as_ref()?.placed;
        let d = div().absolute().left(px((x / backing) as f32)).top(px((y / backing) as f32)).w(px((w / backing) as f32)).h(px((h / backing) as f32));
        Some(d.child(img(veil.clone()).size_full().object_fit(ObjectFit::Fill)).into_any_element())
    }

    /// Each find standing ringed on the canvas, a few points clear of its bounds.
    pub fn found_rings(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let (Some(found), Some((_, _, backing))) = (self.standing(), self.frame(cx)) else { return Vec::new() };
        let Some((x, y, w, h)) = self.canvas.read(cx).shown.as_ref().map(|l| l.placed) else { return Vec::new() };
        let clear = 3.0;
        let ring = |r: [f64; 4]| {
            let (left, top) = ((x + r[0] * w) / backing - clear, (y + r[1] * h) / backing - clear);
            let (wide, tall) = (r[2] * w / backing + 2.0 * clear, r[3] * h / backing + 2.0 * clear);
            let d = div().absolute().left(px(left as f32)).top(px(top as f32)).w(px(wide as f32)).h(px(tall as f32));
            d.rounded_full().border_1().border_color(c(theme::SELECTED)).into_any_element()
        };
        found.rings(self.finder.sensitivity).into_iter().map(ring).collect()
    }
}
