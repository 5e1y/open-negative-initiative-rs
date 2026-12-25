//! A roll on the phone: its photos, its Prepare, the film base, the open photo's render and the roll's export.

use crate::exports::{ExportRecord, FrameMark, Record, fnv, kept_all};
use crate::window::windowed;
use crate::{Core, Done, Picture, State, failed};
use oni_core::auto::Modes;
use oni_core::store::Reach;
use oni_engine::display::{Params, Screen};
use oni_engine::masks::{self, MaskLine};
use oni_engine::prepare::prepared_on;
use oni_engine::prepare::window_found::Scanned;
use oni_engine::render;
use oni_i18n::tr;
use oni_params::{Eyes, Opening};
use oni_settings::cg::Point;
use oni_settings::frame::{FlatField, Lights, RollReference};
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) mod base;
mod kinds;
pub(crate) mod lights;
mod opening;
pub(crate) mod own;
mod pictures;
pub(crate) mod together;
pub(crate) use opening::is_photo;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) use base::{Place, found, start};
pub use kinds::*;
pub(crate) use pictures::tile_key;

/// A refusal in the system's own words, with the kind and the number the phone's log and a report carry.
pub(crate) fn system(e: &std::io::Error) -> String {
    format!("{e} ({:?}, {:?})", e.kind(), e.raw_os_error())
}

/// Whether the folder takes a file written as a sidecar is, through the same writer: the system's refusal if not.
pub(crate) fn refusal(folder: &Path) -> Option<String> {
    let probe = folder.join(".oni-write-check.json");
    let written = oni_settings::atomic::write_atomically(&probe, b"{}");
    let _ = std::fs::remove_file(&probe);
    written.err().map(|e| system(&e))
}

/// The engine's own reader, an automation's eyes.
pub(crate) struct Reader;

impl Eyes for Reader {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        oni_engine::measuring::measured(path, s)
    }

    fn kept_balance(&self, path: &str, s: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        oni_engine::measuring::kept(path, s)
    }

    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::read(path, s, true)
    }

    fn kept_white(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::kept(path, s)
    }
}

/// A stock's name as the screen lists it: a generic stock's in the app's language, a maker's as it sells it.
fn stock_name(k: &oni_settings::film::FilmStockKind) -> String {
    if k.generic { tr(k.display_name).to_string() } else { k.display_name.to_string() }
}

/// The name of the stock keyed `key`, none where no file defines it.
pub(crate) fn stock_named(key: &str) -> Option<String> {
    oni_settings::film::stocks().iter().find(|k| k.id == key).map(stock_name)
}

/// The settings kept beside `path`, a new photo's when none is.
pub(crate) fn kept(path: &str) -> PipelineSettings {
    let file = Path::new(path);
    oni_settings::sidecar::read(file, oni_decode::decodes_via_mosaic(file)).map(|l| l.settings).unwrap_or_default()
}

/// The settings the photo at `path` shows: those among `held`, which its sidecar may not have, else its sidecar's.
pub(crate) fn current(path: &str, held: &[(String, PipelineSettings)]) -> PipelineSettings {
    held.iter().find(|(p, _)| p == path).map_or_else(|| kept(path), |(_, s)| s.clone())
}

pub(crate) fn name_of(path: &str) -> String {
    Path::new(path).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The stock a photo's Film setting names: a digital photo's film's, else the one its reference stands on.
pub(crate) fn stock_of(s: &PipelineSettings) -> Option<String> {
    match s.mode {
        ConversionMode::Digital => {
            let film = s.film()?.stock;
            oni_settings::film::stocks().iter().find(|k| k.film == Some(film)).map(|k| k.id.to_string())
        }
        _ => filmed(s).and_then(|r| r.stock.clone()),
    }
}

/// The stocks a photo of `film` is laid on, under their brands, in the order the app lists them.
pub(crate) fn stocks_of(film: Film) -> Vec<Brand> {
    let mode = film.mode();
    let all = oni_settings::film::stocks();
    let takes = |i: &usize| all.get(*i).filter(|k| prepared_on(k.id, mode) == k.id).map(|k| Stock { key: k.id.to_string(), name: stock_name(k) });
    oni_engine::stocks::every_by_brand(None)
        .into_iter()
        .map(|(brand, list)| Brand { name: tr(brand).to_string(), stocks: list.iter().filter_map(takes).collect() })
        .filter(|b| !b.stocks.is_empty())
        .collect()
}

/// The roll a base is picked for, while the photo is a measured negative.
pub(crate) fn reference(s: &PipelineSettings) -> Option<&RollReference> {
    let negative = matches!(s.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    s.roll_reference.as_ref().filter(|_| negative && s.sheet.is_none())
}

/// The reference whose whites and film the hand chooses, one that names its film's spans.
pub(crate) fn filmed(s: &PipelineSettings) -> Option<&RollReference> {
    reference(s).filter(|r| r.film.is_some())
}

/// `negative` developed on `s`, `side` on its long side, as the sRGB screen shows it.
pub(crate) fn developed(engine: &render::Shared, negative: &render::Negative, s: &PipelineSettings, side: u32) -> Done<Picture> {
    let linear = engine.lock().map_err(|_| failed(tr("the render engine failed earlier")))?.render(negative, s, Some(side as usize)).map_err(failed)?;
    let (w, h) = (linear.width, linear.height);
    Ok(Picture::of((render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, 0), 1), w, h)))
}

/// The photo at `path` on `s`, on the balance it opens on, read only where one is laid: the one long read of a step.
pub(crate) fn balanced(path: &str, s: PipelineSettings) -> PipelineSettings {
    let default = Modes::current().balance;
    let balances = oni_core::balance::opening_choice(&s, None, default).is_some_and(|a| a != oni_core::balance::Auto::Original);
    let outcome = if balances { Reader.kept_balance(path, &s).or_else(|| Reader.balance(path, &s)) } else { None };
    oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s)
}

impl State {
    /// The settings memory alone may hold: the open photo's live, then the edits each write refused left here, for the
    /// file they were made over.
    pub(crate) fn held(&self) -> Vec<(String, PipelineSettings)> {
        let open = self.path().ok().map(|p| (p, self.settings().clone()));
        let refused = self.store.unsaved().into_iter().filter(oni_core::store::Unsaved::stands);
        open.into_iter().chain(refused.map(|u| (u.path, u.settings))).collect()
    }

    /// Whether the open photo stands alone, on a reference of its own: a roll's frames share theirs.
    pub(crate) fn stands_alone(&self) -> bool {
        self.folder.as_ref().is_some_and(|f| crate::loose::is_loose(f))
    }

    /// The open photo developed on `s`, `side` on its long side, as the sRGB screen shows it.
    pub(crate) fn developed(&mut self, s: &PipelineSettings, side: u32) -> Done<Picture> {
        let negative = self.negative()?;
        developed(&self.engine, &negative, s, side)
    }

    pub(crate) fn photo(&self) -> Done<Photo> {
        let index = self.open.ok_or_else(|| failed(tr("No photo is open.")))?;
        let s = self.settings();
        Ok(Photo {
            index: index as u32,
            name: name_of(&self.path()?),
            awaiting_base: reference(s).is_some_and(|r| r.awaiting_base),
            can_undo: self.store.can_undo(),
            can_redo: self.store.can_redo(),
            quarter_turns: s.geometry.quarter_turns.rem_euclid(4) as u32,
            mirrored: s.geometry.mirrored,
            has_base: reference(s).is_some(),
            whites: filmed(s).map(|r| r.whites.into()),
            conversions: filmed(s).map(|r| Whites::offered(s.mode, r.whites.into())).unwrap_or_default(),
            // A single photo's lights are its own until it is read with others.
            linked: filmed(s).filter(|r| !self.stands_alone() || matches!(r.lights, Some(Lights::Over(_)))).and_then(RollReference::linked),
            stock: stock_of(s),
            stock_name: stock_of(s).as_deref().and_then(stock_named),
            laid_film: match s.mode {
                ConversionMode::Digital => Some(Film::Digital),
                _ => filmed(s).map(|_| if s.mode == ConversionMode::Monochrome { Film::Monochrome } else { Film::Colour }),
            },
            window: crate::window::shown(s),
            base_shown: self.base_shown(),
            base_laid: base::laid(s),
        })
    }

    /// The photos a step on the open photo's reference reaches: every photo of the folder, which is one roll whatever
    /// reference each was left on, or those sharing its own where it stands alone.
    fn reach(&self, from: oni_settings::Id) -> Reach {
        if self.stands_alone() { Reach::Measured(from) } else { Reach::Frames(self.photos.clone()) }
    }

    /// `reference` laid on every photo `reach` names, a base picked or passed on the open photo, one step.
    fn lay_roll(&mut self, reach: Reach, reference: &RollReference, step: &str) -> Done<()> {
        let based = oni_core::balance::rebased(reference, self.settings());
        let followed = self.balanced_on(&based, None)?;
        self.store.lay_base(reach, reference, step, followed);
        Ok(())
    }

    /// The roll `from` carried onto another reference of its own, its whites, its film or its decode chosen otherwise, its
    /// frames dyed as `stock` where one is named, one step named `step`.
    pub(crate) fn lay_carried(&mut self, from: oni_settings::Id, reference: &RollReference, stock: Option<String>, step: &str) -> Done<()> {
        self.lay_moved(from, reference, &self.settings().clone(), stock, step)
    }

    /// `lay_carried`, the open photo standing on `moved`, its own settings changed by the same step.
    pub(crate) fn lay_moved(&mut self, from: oni_settings::Id, reference: &RollReference, moved: &PipelineSettings, stock: Option<String>, step: &str) -> Done<()> {
        self.lay_reaching(self.reach(from), reference, moved, stock, step)
    }

    /// `lay_moved` on the photos `reach` names.
    fn lay_reaching(&mut self, reach: Reach, reference: &RollReference, moved: &PipelineSettings, stock: Option<String>, step: &str) -> Done<()> {
        let based = oni_core::balance::carried(reference, moved);
        let followed = self.balanced_on(&based, stock)?;
        self.store.lay_carried(reach, reference, step, followed);
        Ok(())
    }

    /// What a step on the roll lays on each frame after it: `stock`'s dyes where one is named, and on the open photo,
    /// `based` once the step is laid, the balance read for it.
    fn balanced_on(&self, based: &PipelineSettings, stock: Option<String>) -> Done<impl Fn(&str, PipelineSettings) -> PipelineSettings + Send + Sync + 'static> {
        let path = self.path()?;
        let dyed = move |mut s: PipelineSettings| {
            oni_engine::prepare::dyed(&mut s, stock.as_deref());
            s
        };
        let based = dyed(based.clone());
        // Its lights lie elsewhere on the reference it moves to: an automatic White point is read there, in this step.
        let based = own::moved_under(&path, based);
        let laid = balanced(&path, based);
        Ok(move |p: &str, s: PipelineSettings| {
            if p == path { laid.clone() } else { oni_core::auto::waiting(dyed(s), Modes::current()) }
        })
    }
}

#[uniffi::export]
impl Core {
    /// The open roll's photos, by their index, whose roll still awaits its film base picked, as their sidecars hold it.
    pub fn awaiting(&self) -> Vec<u32> {
        let Some((_, _, settings)) = self.roll_settings() else {
            return Vec::new();
        };
        let waits = |s: &PipelineSettings| reference(s).is_some_and(|r| r.awaiting_base);
        settings.iter().enumerate().filter(|(_, s)| waits(s)).map(|(i, _)| i as u32).collect()
    }

    /// The stocks a roll of `film` is prepared on, under their brands.
    pub fn stocks(&self, film: Film) -> Vec<Brand> {
        stocks_of(film)
    }

    /// The stock a roll of `film` takes when none is chosen.
    pub fn default_stock(&self, film: Film) -> Option<String> {
        oni_settings::film::default_stock_id(film.mode()).map(str::to_string)
    }

    /// The file at `path` taken as the roll's flat-field, read as its mask, left out of the measure when it is one of the
    /// roll's photos; none takes none.
    pub fn set_flat(&self, path: Option<String>) -> Done<()> {
        let Some(path) = path else {
            self.lock().flat = None;
            return Ok(());
        };
        let entry = oni_engine::flat_fields::load(&self.support, Path::new(&path), |p| masks::picture(&self.apart, p)).map_err(|f| failed(tr(f.message())))?;
        let flat = masks::chose(&FlatField::default(), MaskLine::Custom(entry.id));
        let mut st = self.lock();
        // A file of the roll is left out of its measure; one taken elsewhere on the phone stands apart from it.
        let index = st.photos.iter().position(|p| Path::new(p) == Path::new(&path));
        st.flat = Some((index, FlatField { amount: FlatField::default().amount, ..flat }));
        Ok(())
    }

    /// The open photo's keys as they stand.
    pub fn photo(&self) -> Done<Photo> {
        self.lock().photo()
    }

    /// The open photo turned by `quarters` quarter turns counter-clockwise, its frame with it.
    pub fn rotate(&self, quarters: i32) -> Done<Photo> {
        self.geometry(|g, image| g.rotate(i64::from(quarters), image))
    }

    /// The open photo flipped left to right, its frame with it.
    pub fn mirror(&self) -> Done<Photo> {
        self.geometry(|g, _| g.mirror())
    }

    /// Each photo of the open roll as the strip marks it: edited since Prepare wrote it, and its export, current, stale
    /// or none, read from the phone's record and the files themselves.
    pub fn frames(&self) -> Vec<FrameMark> {
        let Some((folder, photos, settings)) = self.roll_settings() else { return Vec::new() };
        let record = Record::load(&self.support, &folder);
        photos.iter().zip(&settings).map(|(p, s)| record.mark(p, s)).collect()
    }

    /// The open roll's last export: when it ended, how many photos changed since and how many stand exported; none
    /// before its first file.
    pub fn export_record(&self) -> Option<ExportRecord> {
        let (folder, photos, settings) = self.roll_settings()?;
        let record = Record::load(&self.support, &folder);
        record.summary(&photos.iter().zip(&settings).map(|(p, s)| record.mark(p, s)).collect::<Vec<_>>())
    }
}

/// `photos` of the roll in `folder`, each from the settings given, moved by an automatic step to what `after` reads: an
/// untouched one takes its new look too, so the step reads as no edit.
fn follow(support: &Path, folder: &Path, photos: &[(String, PipelineSettings)], after: impl Fn(&str) -> Option<PipelineSettings>) {
    Record::update(support, folder, |record| photos.iter().filter(|(p, before)| after(p).is_some_and(|a| record.followed(p, before, &a))).count() > 0);
}

impl Core {
    /// The open roll's folder, photos and each one's settings as they show.
    fn roll_settings(&self) -> Option<(PathBuf, Vec<String>, Vec<PipelineSettings>)> {
        let (folder, photos, held) = {
            let st = self.lock();
            (st.folder.clone()?, st.photos.clone(), st.held())
        };
        let settings = kept_all(&photos, &held);
        Some((folder, photos, settings))
    }

    /// `follow` on the open roll.
    pub(crate) fn followed(&self, st: &State, photos: &[(String, PipelineSettings)], after: impl Fn(&str) -> Option<PipelineSettings>) {
        if let Some(folder) = &st.folder {
            follow(&self.support, folder, photos, after);
        }
    }

    /// `step` laid on the open photo and asked of the screen, then on the photos it reaches on the disk, `between` read
    /// before they are written: the hand sees its step at once, however long its roll takes to write.
    pub(crate) fn seen_first<T, B>(&self, st: &mut State, step: impl FnOnce(&mut State) -> T, between: impl FnOnce() -> B) -> (T, B) {
        self.written_last(st, step, |st| {
            self.draw_as(st, |s| s.clone());
            between()
        })
    }

    /// `step` laid on the open photo, then `between`, then what it reaches on the disk written.
    pub(crate) fn written_last<T, B>(&self, st: &mut State, step: impl FnOnce(&mut State) -> T, between: impl FnOnce(&State) -> B) -> (T, B) {
        st.store.defer_rewrites(true);
        let laid = step(st);
        st.store.defer_rewrites(false);
        let read = between(st);
        if let Some(others) = st.store.parked() {
            let done = others.run();
            st.store.land_rewrite(done);
        }
        (laid, read)
    }

    /// What the step just laid was refused, a write its disk did not take included: told as a command's, the step standing.
    pub(crate) fn told(&self, st: &mut State) {
        let flushed = st.store.flush();
        if let Some(why) = st.store.failure.take().or(flushed) {
            self.screens.refuse(why);
        }
    }

    /// `lay` laying a roll on every frame of it, each untouched frame's new look taken as its own.
    pub(crate) fn laid_on_roll(&self, st: &mut State, lay: impl FnOnce(&mut State) -> Done<()>) -> Done<()> {
        let (photos, held) = (st.photos.clone(), st.held());
        let (laid, before) = self.seen_first(st, lay, || kept_all(&photos, &held));
        laid?;
        self.told(st);
        let after: std::collections::HashMap<String, PipelineSettings> = photos.iter().cloned().zip(kept_all(&photos, &st.held())).collect();
        let pairs: Vec<(String, PipelineSettings)> = photos.into_iter().zip(before).collect();
        self.followed(st, &pairs, |p| after.get(p).cloned());
        // What was read ahead read the roll as it stood before.
        if let Some(i) = st.open {
            self.screens.read_ahead(self.around(st, i));
        }
        Ok(())
    }
}

impl Core {
    /// The roll's flat-field among its photos: the one Prepare takes now, else the one its prepared frames' mask was
    /// made from, by the name its mask keeps.
    pub(crate) fn flat_field(&self, st: &State) -> Option<usize> {
        if let Some((i, _)) = &st.flat {
            return *i;
        }
        let donor = st.photos.iter().find(|p| oni_engine::prepare::prepared(p)).map(|p| kept(p))?;
        let custom = donor.flat_field.custom.filter(|_| donor.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom)?;
        let name = oni_engine::flat_fields::entries(&self.support).into_iter().find(|e| e.id == custom)?.name;
        st.photos.iter().position(|p| Path::new(p).file_stem().is_some_and(|s| s.to_string_lossy() == name))
    }

    fn geometry(&self, turn: impl FnOnce(&mut oni_settings::frame::Geometry, (f64, f64))) -> Done<Photo> {
        let mut st = self.lock();
        let image = st.negative()?.full();
        let mut s = st.settings().clone();
        turn(&mut s.geometry, image);
        st.store.apply(oni_core::command::Command::Write(Box::new(s)));
        st.store.flush();
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}
