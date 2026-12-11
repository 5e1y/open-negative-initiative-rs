//! Prepare the Roll, in the gallery's column while a photo of the folder waits on it: the film type picked, then the
//! roll written digital at once, or every frame measured through the app's own measure; such a photo opens nothing.

pub mod window;
pub mod flat;
pub mod passes;
pub mod draft;
pub mod landing;

use crate::studio::Studio;
use crate::ds::theme::{self, c};
use futures::StreamExt;
use gpui::{Context, IntoElement, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::prepare::{digital_base, prepared_on, roll_measure};
use oni_i18n::tr;
use oni_settings::ConversionMode;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The film types a roll is prepared as, with their labels.
const FILMS: [(ConversionMode, &str); 4] =
    [(ConversionMode::Negative, oni_i18n::marked("Negative")), (ConversionMode::Positive, oni_i18n::marked("Positive")), (ConversionMode::Monochrome, oni_i18n::marked("B&W")), (ConversionMode::Digital, oni_i18n::marked("Digital"))];

/// The roll's Prepare: the film type and the stock picked, and while a measure runs, frames read of frames and its Stop.
pub struct Prepare {
    pub film: ConversionMode,
    pub stock: Option<String>,
    pub progress: Option<(usize, usize)>,
    pub stop: Arc<AtomicBool>,
    /// The window step, a film roll's second.
    pub placing: Option<crate::prepare::window::Placing>,
    /// What the roll was digitised with and its flat-field.
    pub digitised: crate::prepare::flat::Digitised,
    /// Prepare the Roll… asked on a roll already prepared: its column shown again until it lands or Escape.
    pub asked: bool,
    /// The window drawn, kept while the film step shows again; the roll's draft once written, and what it last wrote.
    pub drawn: Option<oni_settings::cg::Rect>,
    pub draft_id: Option<oni_settings::Id>,
    pub written: Option<oni_settings::prepare::Draft>,
    /// The frame a roll prepared opened on alone, until the editor leaves it.
    pub landed: Option<String>,
    /// The photos waiting on a Prepare, by index.
    pub unprepared: std::collections::BTreeSet<usize>,
    /// Whether `unprepared` was read for the photos listed: until then each photo's own sidecar says.
    pub marks_read: bool,
}

impl Default for Prepare {
    fn default() -> Self {
        let (drawn, draft_id, written) = (None, None, None);
        let (film, digitised, landed) = (ConversionMode::Negative, Default::default(), None);
        let (unprepared, marks_read) = (Default::default(), false);
        Prepare { film, stock: None, progress: None, stop: Arc::default(), placing: None, digitised, asked: false, drawn, draft_id, written, landed, unprepared, marks_read }
    }
}

/// The listing the stock's button opens.
pub const STOCKS: &str = "prepare.stock";

impl Prepare {
    /// The stock the roll is prepared on: the one picked, else its film type's generic one.
    pub fn stock_or_default(&self) -> Option<String> {
        self.stock.clone().or_else(|| oni_settings::film::default_stock_id(self.film).map(str::to_string))
    }
}

/// Stocks under their brands, and what a press on one does.
pub(crate) type Offered = Vec<(&'static str, Vec<(&'static str, String)>)>;
pub(crate) type Pick = fn(&mut Studio, &'static str, &mut Context<Studio>);

/// A film type's name, as Prepare's tabs say it.
pub(crate) fn mode_name(mode: ConversionMode) -> &'static str {
    FILMS.iter().find(|(m, _)| *m == mode).map_or("", |(_, n)| tr(n))
}

/// A stock as the screen names it, a generic one translated.
pub(crate) fn named(k: &oni_settings::film::FilmStockKind) -> String {
    if k.generic { tr(k.display_name).to_string() } else { k.display_name.to_string() }
}

/// The stocks `film` takes, under their brands, as the film step offers a roll never prepared.
pub(crate) fn offered(film: ConversionMode) -> Offered {
    let all = oni_settings::film::stocks();
    let takes = |i: &usize| all.get(*i).filter(|k| prepared_on(k.id, film) == k.id).map(|k| (k.id, named(k)));
    let by_brand = oni_engine::stocks::every_by_brand(None).into_iter().map(|(brand, list)| (brand, list.iter().filter_map(takes).collect::<Vec<_>>()));
    by_brand.filter(|(_, list)| !list.is_empty()).collect()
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

impl Prepare {
    /// The choices let go for other photos; a measure under way is kept, as it lands on the roll it was started on.
    pub fn clear(&mut self) {
        let (progress, stop) = (self.progress.take(), self.stop.clone());
        *self = Prepare { progress, stop, ..Default::default() };
    }
}

impl Studio {
    /// The photos shown that wait on a Prepare read again; once they change, the library's row of their folder too.
    pub fn unprepared_read(&mut self) {
        self.unprepared_laid(unprepared(&self.paths));
    }

    /// The photos shown that wait on a Prepare, as `read`; once they change, the library's row of their folder read again.
    pub fn unprepared_laid(&mut self, read: BTreeSet<usize>) {
        if read != self.prepare.unprepared {
            let folder = self.shown_folder();
            if let Some(nav) = self.gallery.sides.nav.as_mut() {
                nav.model.list(&folder, true);
            }
        }
        (self.prepare.unprepared, self.prepare.marks_read) = (read, true);
    }

    /// Whether photo `i` waits on a Prepare, which opens it nothing: as the marks read say, else as its own sidecar says
    /// while they are read.
    pub fn waits_on_prepare(&self, i: usize) -> bool {
        match self.prepare.marks_read {
            true => self.prepare.unprepared.contains(&i),
            false => self.paths.get(i).is_some_and(|p| !roll_measure::prepared(p)),
        }
    }

    /// The gallery's column while a photo waits on a Prepare: the film type, then the key, or the measure's progress.
    pub fn prepare_column(&self, cx: &Context<Self>) -> impl IntoElement {
        let key = |id: &'static str, label: String| {
            div()
                .id(id)
                .relative()
                .child(crate::ds::geom::probe(id))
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
        let taken = FILMS.iter().position(|&(film, _)| self.prepare.film == film);
        let tabs = crate::ds::tabs("film", FILMS.map(|(_, label)| tr(label))).selected(taken);
        let tabs = tabs.on_pick(cx.listener(|this, i: &usize, _w, cx| this.pick_film(FILMS[*i].0, cx)));
        let stock = self.stock_choice(cx);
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
            .children(match (self.prepare.placing.is_some(), self.prepare.progress.is_some()) {
                (_, true) => vec![foot.into_any_element()],
                (true, false) => self.window_column(key, cx),
                _ => [tabs.into_any_element(), stock.into_any_element()].into_iter().chain(self.digitised_section(cx)).chain([foot.into_any_element()]).collect(),
            })
    }

    /// The stock's button, and the stocks the film type takes under it while it is open.
    fn stock_choice(&self, cx: &Context<Self>) -> impl IntoElement {
        let chosen = self.prepare.stock_or_default();
        let all = oni_settings::film::stocks();
        let name = all.iter().find(|k| Some(k.id) == chosen.as_deref()).map_or_else(|| "—".to_string(), named);
        let open = self.listing == Some(STOCKS);
        let button = div()
            .id("prepare-stock")
            .flex()
            .items_center()
            .justify_between()
            .h(px(30.0))
            .px(px(theme::SPACE_SM))
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .text_size(px(theme::LABEL_SIZE))
            .cursor_pointer()
            .child(name)
            .child(div().text_color(c(theme::TEXT_TERTIARY)).child(if open { "▴" } else { "▾" }))
            .child(crate::ds::geom::probe("prepare-stock"))
            .on_click(cx.listener(|this, _e, w, cx| this.toggle_stocks(STOCKS, Studio::pick_stock, w, cx)));
        let mut col = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(div().text_size(px(theme::LABEL_SIZE)).child(tr("Film Stock").to_string())).child(button);
        if open {
            col = col.child(self.stock_rows("prepare-stock", offered(self.prepare.film), chosen.as_deref(), Studio::pick_stock, cx));
        }
        col
    }

    pub fn pick_stock(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.prepare.progress.is_none() {
            self.prepare.stock = Some(id.to_string());
            self.listing = None;
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// A film type pressed: the stock picked kept where that type takes it, else its generic one.
    pub fn pick_film(&mut self, film: ConversionMode, cx: &mut Context<Self>) {
        if self.prepare.progress.is_none() {
            self.prepare.film = film;
            self.prepare.stock = self.prepare.stock.take().filter(|s| prepared_on(s, film) == s);
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// PREPARE ROLL: every photo of the folder written digital as one step, or measured on its film off this thread.
    pub fn prepare_roll(&mut self, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() {
            return;
        }
        self.narrow_to_roll(cx);
        let frames = self.roll_frames();
        let film = self.prepare.film;
        if film == ConversionMode::Digital {
            // The studio never defers its writes, so no landing waits on one.
            let _ = self.store.make_digital(&frames, digital_base(self.prepare.stock.as_deref()));
            return self.roll_landed(cx);
        }
        let Some(placing) = self.prepare.placing else {
            self.prepare.placing = Some(self.prepare.drawn.map_or_else(Default::default, crate::prepare::window::Placing::at));
            self.save_draft(cx);
            return cx.notify();
        };
        // The measure acts on the roll shown: a folder asked meanwhile is never laid over it.
        self.leave_read();
        let stop = Arc::new(AtomicBool::new(false));
        self.prepare.stop = stop.clone();
        self.prepare.progress = Some((0, frames.len()));
        let roll = landing::Measuring { folder: self.roll_folder(), paths: self.paths.clone(), stock: self.prepare.stock_or_default(), frames: frames.clone() };
        let asked = roll_measure::Asked {
            frames,
            film,
            window: placing.window,
            mask: self.roll_mask(),
            stock: roll.stock.clone(),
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
                let _ = this.update(cx, |this, cx| this.heard(h, &roll, cx));
            }
        })
        .detach();
        cx.notify();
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
