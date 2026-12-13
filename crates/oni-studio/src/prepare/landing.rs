//! A measure lands on the roll it was started on, whatever the gallery shows by then: its frames written off this thread
//! under "Writing the roll", its folder marked or its photos' film laid, its draft dropped, the frames it left said, and
//! the editor on its first frame while the roll is still shown.

use super::Heard;
use crate::studio::Studio;
use gpui::Context;
use oni_core::EditorStore;
use oni_core::store::Writing;
use oni_core::store::roll::Beside;
use oni_i18n::{tr, trn};
use oni_library::history::Marker;
use oni_library::paths;
use oni_settings::ConversionMode;
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

/// The roll a measure was started on: its folder, its photos, the stock picked, the frames it measures and the frame
/// kept out as its flat-field.
#[derive(Clone)]
pub struct Measuring {
    pub folder: String,
    pub paths: Vec<String>,
    pub stock: Option<String>,
    pub frames: Vec<String>,
    pub mask: Option<String>,
}

/// What a roll's frames land with: its folder marked a roll, or the film its photos name laid beside them.
pub type Landing = (Option<Marker>, Option<Beside>);

/// How often the frames written are counted again while the roll is written, a few times a second to read as moving.
const COUNTED: std::time::Duration = std::time::Duration::from_millis(100);

impl Studio {
    /// What the measure's thread says of `roll`: a frame read, the automatic modes laid, or the measure ended and its
    /// frames landed on `roll`.
    pub(super) fn heard(&mut self, h: Heard, roll: &Measuring, cx: &mut Context<Self>) {
        match h {
            Heard::Read(landed) => {
                if let Some(p) = self.prepare.progress.as_mut() {
                    p.0 += 1;
                }
                for image in self.prepare.floor.landed(*landed, |b| crate::gallery::picture(b.rgba, b.width, b.height)) {
                    cx.drop_image(image, None);
                }
            }
            Heard::Laying(done, total) => self.prepare.laying = Some((done, total)),
            Heard::Ended(ended, (marker, beside)) => {
                let Some(mut written) = ended.written.filter(|w| !w.is_empty()) else {
                    self.measure_ended(cx);
                    if !ended.stopped {
                        let said = tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.");
                        self.ask(crate::app::asking::Ask::advice(tr("Something Went Wrong"), said), |_, _, _| {}, cx);
                    }
                    return cx.notify();
                };
                if let Some((_, lay)) = &beside {
                    written.iter_mut().for_each(|(_, _, now)| *now = lay(now));
                }
                let said = left_out(&roll.frames, &written, &ended.blank);
                let photos = written.iter().map(|(p, _, _)| p.clone()).collect();
                let roll = roll.clone();
                let landed = move |this: &mut Studio, count: usize, cx: &mut Context<Studio>| {
                    this.measure_ended(cx);
                    this.prepare.placing = None;
                    this.passes_landed();
                    this.journal_note(oni_library::journal::Kind::Measured, None, 0, count as u32);
                    this.measured_landed(&roll, cx);
                    if let Some(said) = said.filter(|_| !this.notice.is_some()) {
                        this.notice.tell(tr("Prepare the Roll"), said);
                    }
                };
                self.land_off(photos, move |store| store.land_roll(&written, marker, beside), landed, cx);
            }
        }
        cx.notify();
    }

    /// A roll's step laid on the store by `lay`, its sidecars rewritten off this thread as "Writing the roll", every other
    /// gesture on the disk waiting, then `landed` with the frames it wrote; laid once the disk is free, as the store
    /// refuses it under another gesture's writes.
    pub(super) fn land_off(
        &mut self,
        photos: Vec<String>,
        lay: impl FnOnce(&mut EditorStore) -> Result<usize, Writing> + 'static,
        landed: impl FnOnce(&mut Studio, usize, &mut Context<Studio>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.disk_busy.is_some() {
            return self.after_disk(move |this, cx| this.land_off(photos, lay, landed, cx), cx);
        }
        self.store.defer_rewrites(true);
        let laid = lay(&mut self.store);
        self.store.defer_rewrites(false);
        let Ok(count) = laid else {
            self.busy_said(tr("Prepare the Roll"));
            return self.measure_ended(cx);
        };
        let Some(deferred) = self.store.parked() else { return landed(self, count, cx) };
        self.prepare.writing = Some(deferred.progress());
        let run = move || catch_unwind(AssertUnwindSafe(|| deferred.run())).ok();
        let written = move |this: &mut Studio, done: Option<oni_core::store::Rewritten>, cx: &mut Context<Studio>| match done {
            Some(done) => {
                let (rewritten, _) = this.store.land_rewrite(done);
                this.prepare.writing = None;
                landed(this, count + rewritten, cx);
            }
            None => {
                this.store.abandoned();
                this.measure_ended(cx);
                this.notice.tell(tr("Writing the roll"), tr("It stopped halfway: read the folder again to see where each file is."));
            }
        };
        self.on_disk((tr("Writing the roll").to_string(), photos), run, written, cx);
        // A thread that never started frees the disk at once, the gesture said lost.
        if self.disk_busy.is_none() {
            self.measure_ended(cx);
            return cx.notify();
        }
        // The status line counts the frames written as the writing thread does.
        cx.spawn(async move |this, cx| {
            while this.update(cx, |this, cx| this.prepare.writing.is_some().then(|| cx.notify())).ok().flatten().is_some() {
                cx.background_executor().timer(COUNTED).await;
            }
        })
        .detach();
        cx.notify();
    }

    /// The measure or the writing over: the screens dark, the column off its progress.
    pub(super) fn measure_ended(&mut self, cx: &mut Context<Self>) {
        let p = &mut self.prepare;
        (p.progress, p.laying, p.writing) = (None, None, None);
        for image in self.prepare.floor.cleared() {
            cx.drop_image(image, None);
        }
    }

    /// `roll` measured: its draft dropped in its folder, then the editor on its first frame while the gallery shows it,
    /// else the photos shown marked again; the roll shown takes the choices its frames now hold.
    fn measured_landed(&mut self, roll: &Measuring, cx: &mut Context<Self>) {
        (self.prepare.draft_id, self.prepare.written, self.prepare.on) = (None, None, None);
        let names = super::draft::marked(&roll.frames, roll.mask.as_deref()).into_keys().collect();
        self.queue_draft_in(PathBuf::from(&roll.folder), names, None, cx);
        if self.roll_folder() == roll.folder {
            return self.roll_landed(cx);
        }
        self.failure_told(tr("Prepare the Roll"));
        self.unprepared_read();
        cx.notify();
    }

    /// The roll landed: the tiles drawn again, and the editor on its first frame, whose film base it waits on; Settings
    /// may ask for every frame together instead, led by the photo shown when it was prepared.
    pub(super) fn roll_landed(&mut self, cx: &mut Context<Self>) {
        self.drop_draft(cx);
        self.failure_told(tr("Prepare the Roll"));
        self.unprepared_read();
        let p = &mut self.prepare;
        (p.asked, p.others, p.from_editor, p.laid, p.on) = (false, None, false, None, None);
        // The roll's own photos alone, whatever other rolls the gallery shows beside it.
        let roll: Vec<usize> = (0..self.paths.len()).filter(|&i| self.in_roll(&self.paths[i])).collect();
        roll.iter().for_each(|&i| self.gallery.drawer.ask_first(&self.paths[i]));
        let whole = oni_engine::preferences::Preferences::load(&self.support).whole_roll_after_prepare();
        let prepared: BTreeSet<usize> = roll.iter().copied().filter(|i| !self.prepare.unprepared.contains(i)).collect();
        if !whole || !prepared.contains(&self.index) {
            self.index = prepared.first().copied().unwrap_or(self.index);
        }
        let picked = if whole { prepared } else { BTreeSet::from([self.index]) };
        self.select(picked, Some(self.index), self.index, crate::gallery::Moves::NONE);
        self.edit(cx);
        self.prepare.landed = (!whole && roll.len() > 1).then(|| self.path().to_string());
        self.tell_fell_back();
    }

    /// A stock its film type did not take, told with the one laid instead once the roll lands, the key opening the Roll
    /// tab on the blocks naming the roll's type and stock.
    fn tell_fell_back(&mut self) {
        let Some((from, to, film)) = self.prepare.fell_back.take() else { return };
        let name = |id: &str| oni_i18n::named(&oni_settings::film::film_stock(Some(id)).map_or(id.to_string(), |k| super::named(&k)));
        let (from, to) = (name(&from), name(&to));
        let said = match film {
            ConversionMode::Negative => oni_i18n::tr!("{from} isn't a colour negative: the roll uses {to}.", from = from, to = to),
            ConversionMode::Positive => oni_i18n::tr!("{from} isn't a slide film: the roll uses {to}.", from = from, to = to),
            ConversionMode::Monochrome => oni_i18n::tr!("{from} isn't a black and white film: the roll uses {to}.", from = from, to = to),
            ConversionMode::Digital => oni_i18n::tr!("{from} has no film for digital photos: the roll uses {to}.", from = from, to = to),
        };
        self.notice.tell(tr("Film Stock"), said);
        self.notice.act(tr("Open Roll Settings"), |this, _w, cx| this.open_roll_settings(cx));
    }
}

/// The frames a measure could not read, then those that held nothing to read, each by its name.
pub fn left_out(asked: &[String], written: &[oni_core::store::roll::WrittenFrame], blank: &[String]) -> Option<String> {
    // A template's {names} laid as the frames' names, marked so the log never says them.
    let named = |said: String, frames: &[&String]| {
        let names = frames.iter().map(|p| paths::name(p)).collect::<Vec<_>>().join(", ");
        said.replace("{names}", &oni_i18n::named(&names))
    };
    let unread: Vec<&String> = asked.iter().filter(|p| !written.iter().any(|(w, _, _)| w == *p)).collect();
    let empty: Vec<&String> = blank.iter().filter(|p| written.iter().any(|(w, _, _)| w == *p)).collect();
    let (n_unread, n_empty) = (unread.len() as u64, empty.len() as u64);
    let lines: Vec<String> = [
        (n_unread > 0).then(|| named(trn("{names} could not be read and was left as it was.", "{names} could not be read and were left as they were.", n_unread), &unread)),
        (n_empty > 0).then(|| named(trn("{names} holds nothing to measure: it takes the roll's settings without weighing on them.",
            "{names} hold nothing to measure: they take the roll's settings without weighing on them.", n_empty), &empty)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}

/// What `roll`'s measure lands with, read on the measure's thread: its folder's own roll; else the film every photo
/// names, which takes the stock picked on each photo, no folder marked; else its folder marked a roll on that stock.
pub fn landing_of(roll: &Measuring) -> Landing {
    let Some(folder) = Some(roll.folder.clone()).filter(|f| !f.is_empty()) else { return (None, None) };
    let before = oni_library::folders::roll(&folder);
    if let Some(film) = before.is_none().then(|| named_film(&roll.paths)).flatten() {
        let Some(stock) = roll.stock.clone() else { return (None, None) };
        let dyes = (film.stock.as_deref() != Some(&stock)).then(|| stock.clone());
        let film = oni_settings::Film { stock: Some(stock), ..film };
        let lay = move |s: &oni_settings::PipelineSettings| {
            let mut s = s.clone();
            s.film = Some(film.clone());
            oni_engine::prepare::dyed(&mut s, dyes.as_deref());
            s
        };
        return (None, Some((roll.paths.clone(), Arc::new(lay))));
    }
    let mut film = before.clone().unwrap_or_else(|| oni_settings::Film::new(&paths::name(&folder)));
    film.stock = roll.stock.clone().or(film.stock);
    (Some(Marker { folder, before, after: Some(film) }), None)
}

/// The film every photo at `paths` names in its sidecar, when they all name one.
fn named_film(paths: &[String]) -> Option<oni_settings::Film> {
    let film = |p: &String| {
        let path = std::path::Path::new(p);
        oni_settings::sidecar::read(path, oni_decode::decodes_via_mosaic(path)).ok().and_then(|l| l.settings.film)
    };
    let films: Vec<_> = paths.iter().map(film).collect();
    let first = films.first().cloned().flatten()?;
    films.iter().all(|f| f.as_ref().is_some_and(|f| f.id == first.id)).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::PipelineSettings;

    /// A frame unread and a frame holding nothing are each said by name, a frame read and voting never; twin: every frame
    /// read and voting, nothing is said.
    #[test]
    fn a_measure_names_the_frames_it_could_not_read_and_those_that_held_nothing() {
        let asked: Vec<String> = ["/r/a.RW2", "/r/b.RW2", "/r/c.RW2"].map(String::from).into();
        let written: Vec<_> = asked[..2].iter().map(|p| (p.clone(), PipelineSettings::default(), PipelineSettings::default())).collect();
        let said = oni_i18n::spoken(&left_out(&asked, &written, &asked[1..2]).expect("two frames to name"));
        assert!(said.contains("c.RW2 could not be read") && said.contains("b.RW2 holds nothing to measure"), "{said}");
        assert!(!said.contains("a.RW2"));
        assert_eq!(left_out(&asked[..2], &written, &[]), None);
    }
}
