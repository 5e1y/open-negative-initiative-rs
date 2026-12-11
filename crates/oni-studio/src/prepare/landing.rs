//! A measure lands on the roll it was started on, whatever the gallery shows by then: its frames written, its folder
//! marked or its photos' film laid, its draft dropped, and the editor on its first frame while the roll is still shown.

use super::Heard;
use crate::studio::Studio;
use gpui::Context;
use oni_core::store::roll::Beside;
use oni_i18n::tr;
use oni_library::history::Marker;
use oni_library::paths;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// The roll a measure was started on: its folder, its photos, the stock picked and the frames it measures.
pub struct Measuring {
    pub folder: String,
    pub paths: Vec<String>,
    pub stock: Option<String>,
    pub frames: Vec<String>,
}

impl Studio {
    /// What the measure's thread says of `roll`: a frame read, or the measure ended and its frames landed on `roll`.
    pub(super) fn heard(&mut self, h: Heard, roll: &Measuring, cx: &mut Context<Self>) {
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
                    Some(mut written) => {
                        self.prepare.placing = None;
                        let (marker, beside) = landing_of(roll);
                        if let Some((_, lay)) = &beside {
                            written.iter_mut().for_each(|(_, _, now)| *now = lay(now));
                        }
                        let landed = self.store.land_roll(&written, marker, beside).unwrap_or(0);
                        self.passes_landed();
                        self.journal_note(oni_library::journal::Kind::Measured, None, 0, landed as u32);
                        self.measured_landed(roll, cx);
                    }
                    None if !ended.stopped => {
                        self.notice.set(Some(tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.").to_string()));
                        cx.notify();
                    }
                    None => cx.notify(),
                }
            }
        }
    }

    /// `roll` measured: its draft dropped in its folder, then the editor on its first frame while the gallery shows it,
    /// else the photos shown marked again.
    fn measured_landed(&mut self, roll: &Measuring, cx: &mut Context<Self>) {
        (self.prepare.draft_id, self.prepare.written) = (None, None);
        let names = roll.frames.iter().map(|f| paths::name(f)).collect();
        self.queue_draft_in(PathBuf::from(&roll.folder), names, None, cx);
        if self.roll_folder() == roll.folder {
            return self.roll_landed(cx);
        }
        self.notice.set(self.store.failure.take().map(|f| crate::editor::reader::said(&f)));
        self.unprepared_read();
        cx.notify();
    }

    /// The roll landed: the tiles drawn again, and the editor on its first frame, whose film base it waits on; Settings
    /// may ask for every frame together instead, led by the photo shown when it was prepared.
    pub(super) fn roll_landed(&mut self, cx: &mut Context<Self>) {
        self.drop_draft(cx);
        self.notice.set(self.store.failure.take().map(|f| crate::editor::reader::said(&f)));
        self.unprepared_read();
        self.prepare.asked = false;
        self.paths.iter().for_each(|p| self.gallery.drawer.ask_first(p));
        let whole = oni_engine::preferences::Preferences::load(&self.support).whole_roll_after_prepare();
        let prepared: BTreeSet<usize> = (0..self.paths.len()).filter(|i| !self.prepare.unprepared.contains(i)).collect();
        if !whole || !prepared.contains(&self.index) {
            self.index = prepared.first().copied().unwrap_or(0);
        }
        self.selected = if whole { prepared } else { BTreeSet::from([self.index]) };
        self.edit(cx);
        self.prepare.landed = (!whole && self.paths.len() > 1).then(|| self.path().to_string());
    }
}

/// What `roll`'s measure lands with: its folder's own roll; else the film every photo names, which takes the stock picked
/// on each photo, no folder marked; else its folder marked a roll on that stock.
fn landing_of(roll: &Measuring) -> (Option<Marker>, Option<Beside>) {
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
