//! Prepare the Roll, in the gallery's column while a photo of the folder waits on it: the film type picked, then the
//! roll written digital at once, or every frame measured through the app's own measure; such a photo opens nothing.

use crate::studio::Studio;
use crate::theme::{self, c};
use futures::StreamExt;
use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};
use oni_app::app::prepare::{digital_base, roll_measure};
use oni_i18n::tr;
use oni_settings::ConversionMode;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The film types a roll is prepared as, with their labels.
const FILMS: [(ConversionMode, &str); 4] =
    [(ConversionMode::Negative, "Negative"), (ConversionMode::Positive, "Positive"), (ConversionMode::Monochrome, "B&W"), (ConversionMode::Digital, "Digital")];

/// The roll's Prepare: the film type picked, and while a measure runs, frames read of frames and its Stop.
pub struct Prepare {
    pub film: ConversionMode,
    pub progress: Option<(usize, usize)>,
    pub stop: Arc<AtomicBool>,
}

impl Default for Prepare {
    fn default() -> Self {
        Prepare { film: ConversionMode::Negative, progress: None, stop: Arc::default() }
    }
}

/// What the measure's thread says: a frame read, or the measure ended.
enum Heard {
    Read,
    Ended(roll_measure::Ended),
}

/// The photos of `paths` that wait on a Prepare, by index, read off their sidecars.
pub fn unprepared(paths: &[String]) -> BTreeSet<usize> {
    paths.iter().enumerate().filter(|(_, p)| !roll_measure::prepared(p)).map(|(i, _)| i).collect()
}

impl Studio {
    /// The gallery's column while a photo waits on a Prepare: the film type, then the key, or the measure's progress.
    pub fn prepare_column(&self, cx: &Context<Self>) -> impl IntoElement {
        let key = |id: &'static str, label: String| {
            div()
                .id(id)
                .h(px(28.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_size(px(theme::LABEL_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|s| s.text_color(c(theme::TEXT)))
                .child(label)
        };
        let films = FILMS.iter().map(|&(film, label)| {
            let on = self.prepare.film == film;
            div()
                .id(SharedString::from(format!("film-{label}")))
                .flex_1()
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::radius_badge())
                .when(on, |d| d.bg(c(theme::KEYCAP)))
                .text_size(px(theme::LABEL_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c(if on { theme::TEXT } else { theme::TEXT_SECONDARY }))
                .cursor_pointer()
                .child(tr(label).to_string())
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_film(film, cx)))
        });
        let tabs = div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(films);
        let foot = match self.prepare.progress {
            Some((done, total)) => div()
                .flex()
                .flex_col()
                .gap(px(theme::SPACE_XS))
                .child(div().text_color(c(theme::TEXT_SECONDARY)).child(tr!("Measuring {done} of {total}…", done = done, total = total).to_string()))
                .child(key("prepare-stop", tr("Stop").to_string()).on_click(cx.listener(|this, _e, _w, _cx| this.prepare.stop.store(true, Ordering::Relaxed)))),
            None => div().child(key("prepare-roll", tr("PREPARE ROLL").to_string()).text_color(c(theme::ACCENT)).on_click(cx.listener(|this, _e, _w, cx| this.prepare_roll(cx)))),
        };
        div()
            .w(px(theme::PANEL_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_SM))
            .p(px(theme::SPACE_MD))
            .bg(c(theme::PANEL))
            .border_l_1()
            .border_color(c(theme::SEPARATOR))
            .child(div().text_size(px(theme::TITLE_SIZE)).font_weight(gpui::FontWeight::SEMIBOLD).child(tr("Prepare the Roll").to_string()))
            .child(tabs)
            .child(foot)
    }

    pub fn pick_film(&mut self, film: ConversionMode, cx: &mut Context<Self>) {
        if self.prepare.progress.is_none() {
            self.prepare.film = film;
            cx.notify();
        }
    }

    /// PREPARE ROLL: every photo of the folder written digital as one step, or measured on its film off this thread.
    pub fn prepare_roll(&mut self, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() {
            return;
        }
        let frames = self.paths.clone();
        let film = self.prepare.film;
        if film == ConversionMode::Digital {
            // The studio never defers its writes, so no landing waits on one.
            let _ = self.store.make_digital(&frames, digital_base(None));
            return self.roll_landed(cx);
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.prepare.stop = stop.clone();
        self.prepare.progress = Some((0, frames.len()));
        let asked = roll_measure::Asked {
            frames,
            film,
            window: oni_settings::geometry::proposal(oni_settings::cg::Rect::UNIT, false),
            mask: None,
            stock: oni_settings::film::default_stock_id(film).map(str::to_string),
            modes: oni_core::auto::Modes::current(),
            open: None,
        };
        let (tx, mut heard) = futures::channel::mpsc::unbounded::<Heard>();
        let _ = std::thread::Builder::new().name("prepare".into()).spawn(move || {
            let ended = roll_measure::measure(asked, &stop, |_| drop(tx.unbounded_send(Heard::Read)), &|_, _| {});
            let _ = tx.unbounded_send(Heard::Ended(ended));
        });
        cx.spawn(async move |this, cx| {
            while let Some(h) = heard.next().await {
                let _ = this.update(cx, |this, cx| this.heard(h, cx));
            }
        })
        .detach();
        cx.notify();
    }

    fn heard(&mut self, h: Heard, cx: &mut Context<Self>) {
        match h {
            Heard::Read => {
                if let Some(p) = self.prepare.progress.as_mut() {
                    p.0 += 1;
                }
                cx.notify();
            }
            Heard::Ended(ended) => {
                self.prepare.progress = None;
                match ended.written.filter(|w| !w.is_empty()) {
                    Some(written) => {
                        let _ = self.store.land_roll(&written, None, None);
                        self.roll_landed(cx);
                    }
                    None if !ended.stopped => {
                        self.notice = Some(tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.").to_string());
                        cx.notify();
                    }
                    None => cx.notify(),
                }
            }
        }
    }

    /// The roll landed: the tiles drawn again, and the editor on its first frame, whose film base it waits on.
    fn roll_landed(&mut self, cx: &mut Context<Self>) {
        self.notice = self.store.failure.take().map(|f| crate::eyes::said(&f));
        self.unprepared = unprepared(&self.paths);
        self.paths.iter().for_each(|p| self.drawer.ask_first(p));
        self.index = 0;
        self.selected = BTreeSet::from([0]);
        self.edit(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::PipelineSettings;
    use oni_settings::sidecar::{self, WriteOptions};
    use std::path::Path;

    /// A photo no Prepare reached waits on one and a digital photo does not; twin: a negative never measured still waits.
    #[test]
    fn a_photo_waits_on_a_prepare_until_its_roll_is_measured_or_digital() {
        let dir = std::env::temp_dir().join(format!("oni-studio-prepare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str| {
            let p = dir.join(name);
            std::fs::write(&p, b"").unwrap();
            p.to_string_lossy().into_owned()
        };
        let (bare, digital, negative) = (file("a.tif"), file("b.tif"), file("c.tif"));
        let on = |mode| PipelineSettings { mode, ..PipelineSettings::default() };
        sidecar::write(&on(ConversionMode::Digital), Path::new(&digital), WriteOptions::default()).unwrap();
        sidecar::write(&on(ConversionMode::Negative), Path::new(&negative), WriteOptions::default()).unwrap();
        let waiting = unprepared(&[bare, digital, negative]);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(waiting, BTreeSet::from([0, 2]));
    }
}
