//! Prepare the Roll, in the gallery's column while a photo of the folder waits on it: the film type picked, then the
//! roll written digital at once, or every frame measured through the app's own measure; such a photo opens nothing.

pub mod window;
pub mod flat;
pub mod passes;
pub mod draft;
pub mod landing;
pub mod column;
pub mod flat_slider;
pub mod panel;
pub mod measure_floor;
pub mod floor;
pub mod negative;
pub mod trace;
pub mod differ;

use crate::studio::Studio;
use futures::StreamExt;
use gpui::Context;
use oni_engine::prepare::{digital_base, prepared_on, roll_measure};
use oni_i18n::tr;
use oni_settings::ConversionMode;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The film types a roll is prepared as, with their labels.
pub(crate) const FILMS: [(ConversionMode, &str); 4] = [
    (ConversionMode::Negative, oni_i18n::marked("Negative")),
    (ConversionMode::Positive, oni_i18n::marked("Positive")),
    (ConversionMode::Monochrome, oni_i18n::marked("B&W")),
    (ConversionMode::Digital, oni_i18n::marked("Digital")),
];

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
    /// The photo picked and the folder's frames measured on another roll than its, which the roll leaves out; none
    /// while they are read.
    pub others: Option<(String, Option<BTreeSet<String>>)>,
    /// PREPARE ROLL pressed while those frames are read: the Prepare goes on once they are, however many presses.
    pub goes_on: bool,
    /// The automatic modes laid on the roll measured, done of total; its frames being written once measured.
    pub laying: Option<(usize, usize)>,
    pub writing: bool,
    /// What the measure's screens hold.
    pub floor: crate::prepare::floor::Floor,
    pub exposures: differ::Exposures,
    /// The stock picked that the roll's film type did not take, the one laid instead and that type: said as it lands.
    pub fell_back: Option<(String, String, ConversionMode)>,
}

impl Default for Prepare {
    fn default() -> Self {
        let (drawn, draft_id, written) = (None, None, None);
        let (film, digitised, landed) = (ConversionMode::Negative, Default::default(), None);
        let (unprepared, marks_read) = (Default::default(), false);
        let (others, laying, floor, exposures) = (None, None, Default::default(), Default::default());
        let (progress, stop, placing, asked, writing) = (None, Arc::default(), None, false, false);
        let (goes_on, fell_back, stock) = (false, None, None);
        Prepare { film, stock, progress, stop, placing, digitised, asked, drawn, draft_id, written, landed, unprepared, marks_read, others, goes_on, laying, writing, floor, exposures, fell_back }
    }
}

/// The listing the stock's button opens.
pub const STOCKS: &str = "prepare.stock";

impl Prepare {
    /// Whether a roll is measured or written, which no choice may change.
    pub fn busy(&self) -> bool {
        self.progress.is_some() || self.writing
    }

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

/// What the measure's thread says: a frame read, the automatic modes laid so far, or the measure ended.
enum Heard {
    Read(Box<floor::Landed>),
    Laying(usize, usize),
    Ended(roll_measure::Ended, landing::Landing),
}

/// The photos of `paths` that wait on a Prepare, by index, read off their sidecars.
pub fn unprepared(paths: &[String]) -> BTreeSet<usize> {
    paths.iter().enumerate().filter(|(_, p)| !roll_measure::prepared(p)).map(|(i, _)| i).collect()
}

impl Prepare {
    /// The choices let go for other photos; a measure under way is kept, as it lands on the roll it was started on.
    pub fn clear(&mut self) {
        let fell_back = self.fell_back.take().filter(|_| self.busy());
        let (progress, stop, laying, writing) = (self.progress.take(), self.stop.clone(), self.laying, self.writing);
        *self = Prepare { progress, stop, laying, writing, fell_back, floor: std::mem::take(&mut self.floor), ..Default::default() };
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

    /// The folder's frames this roll leaves out, measured on another roll than the photo picked, as read.
    pub fn others(&self) -> BTreeSet<String> {
        let read = self.prepare.others.as_ref().filter(|(picked, _)| picked == self.path());
        read.and_then(|(_, others)| others.clone()).unwrap_or_default()
    }

    /// Whether the frames another roll holds were read for the photo picked, or are being read.
    pub fn others_asked(&self) -> Option<bool> {
        self.prepare.others.as_ref().filter(|(picked, _)| picked == self.path()).map(|(_, read)| read.is_some())
    }

    /// The frames measured on another roll than the photo picked's, read off this thread.
    pub fn read_others(&mut self, cx: &mut Context<Self>) {
        self.read_others_then(false, cx);
    }

    /// The frames of another roll read, then the Prepare gone on with when `go_on`, once the photo picked is the same;
    /// one read at a time for a photo.
    fn read_others_then(&mut self, go_on: bool, cx: &mut Context<Self>) {
        if self.others_asked() == Some(false) {
            self.prepare.goes_on |= go_on;
            return;
        }
        self.prepare.goes_on = go_on;
        let picked = self.path().to_string();
        self.prepare.others = Some((picked.clone(), None));
        let roll: Vec<String> = self.paths.iter().filter(|p| self.in_roll(p) && **p != picked).cloned().collect();
        let read = cx.background_executor().spawn(async move {
            let own = oni_library::roll_membership::reference(&picked);
            let others = roll.into_iter().filter(|p| oni_library::roll_membership::reference(p).is_some_and(|r| Some(r) != own)).collect();
            (picked, Some(others))
        });
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.path() == read.0 {
                    this.prepare.others = Some(read);
                    if std::mem::take(&mut this.prepare.goes_on) {
                        this.prepare_roll(cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether photo `i` waits on a Prepare, which opens it nothing: as the marks read say, else as its own sidecar says
    /// while they are read.
    pub fn waits_on_prepare(&self, i: usize) -> bool {
        match self.prepare.marks_read {
            true => self.prepare.unprepared.contains(&i),
            false => self.paths.get(i).is_some_and(|p| !roll_measure::prepared(p)),
        }
    }

    pub fn pick_stock(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.prepare.busy() {
            (self.prepare.stock, self.prepare.fell_back) = (Some(id.to_string()), None);
            self.listing = None;
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// A film type pressed: the stock picked kept, so a type pressed back finds it; PREPARE ROLL lays its generic one
    /// where that type does not take it.
    pub fn pick_film(&mut self, film: ConversionMode, cx: &mut Context<Self>) {
        if !self.prepare.busy() {
            self.prepare.film = film;
            self.save_draft(cx);
            cx.notify();
        }
    }

    /// The stock picked that `film` does not take replaced by that type's generic one, the change kept to be said as
    /// the roll lands, over the window step's second press.
    fn fall_back(&mut self, film: ConversionMode) {
        let Some(stock) = self.prepare.stock.clone() else { return };
        let generic = prepared_on(&stock, film).to_string();
        if generic != stock {
            (self.prepare.stock, self.prepare.fell_back) = (Some(generic.clone()), Some((stock, generic, film)));
        }
    }

    /// PREPARE ROLL: every photo of the folder written digital as one step, or measured on its film off this thread.
    pub fn prepare_roll(&mut self, cx: &mut Context<Self>) {
        if self.prepare.busy() || self.busy_said(tr("Prepare the Roll")) {
            return cx.notify();
        }
        self.narrow_to_roll(cx);
        // The frames another roll holds are known before any frame is measured or written.
        if self.others_asked() != Some(true) {
            return self.read_others_then(true, cx);
        }
        let frames = self.roll_frames();
        let film = self.prepare.film;
        self.fall_back(film);
        if film == ConversionMode::Digital {
            let base = digital_base(self.prepare.stock.as_deref());
            let laid = frames.clone();
            let lay = move |store: &mut oni_core::EditorStore| store.make_digital(&laid, base);
            return self.land_off(frames.clone(), lay, |this, _, cx| this.roll_landed(cx), cx);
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
        self.measure_ended(cx);
        self.prepare.progress = Some((0, frames.len()));
        let others = self.others();
        let paths = self.paths.iter().filter(|p| !others.contains(*p)).cloned().collect();
        let (folder, stock, mask) = (self.roll_folder(), self.prepare.stock_or_default(), self.prepare.digitised.mask_frame.clone());
        let roll = landing::Measuring { folder, paths, stock, frames: frames.clone(), mask };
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
        let on = roll.clone();
        let _ = std::thread::Builder::new().name("prepare".into()).spawn(move || {
            let read = |l: roll_measure::Landed<'_>| drop(tx.unbounded_send(Heard::Read(Box::new(floor::Landed::of(l, film)))));
            let ended = roll_measure::measure(asked, &stop, read, &|done, total| drop(tx.unbounded_send(Heard::Laying(done, total))));
            let _ = tx.unbounded_send(Heard::Ended(ended, landing::landing_of(&on)));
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
