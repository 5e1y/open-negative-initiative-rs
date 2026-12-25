//! Photos opened one at a time, from the gallery or the files: no roll of their own, their list and their sidecars kept
//! in a folder of the app's, each read in place, its film read off its preview and laid with no frame read.

use crate::roll::base::PICTURE_YIELD;
use crate::roll::{Film, Photo, Roll, Whites, balanced, base, developed, filmed, own, reference};
use crate::{Core, Done, Picture, failed};
use oni_core::auto::Modes;
use oni_engine::prepare::{film_read, roll_measure};
use oni_engine::render::Reading;
use oni_i18n::tr;
use oni_settings::cg::Rect;
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The file naming the loose photos, the latest opened first, in the folder that keeps their sidecars.
const LIST: &str = "photos.json";

/// Whether `folder` keeps loose photos rather than holding a roll.
pub(crate) fn is_loose(folder: &Path) -> bool {
    folder.join(LIST).is_file()
}

pub(crate) fn listed(folder: &Path) -> Vec<String> {
    std::fs::read(folder.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Whether the file a loose photo's pixels lie in is there, its card in.
fn here(photo: &str) -> bool {
    oni_settings::cut::source(Path::new(photo)).is_file() && Path::new(photo).is_file()
}

/// The list written whole beside itself, then moved over the last, so a write cut short never loses it.
pub(crate) fn list(folder: &Path, photos: &[String]) -> Done<()> {
    let (at, beside) = (folder.join(LIST), folder.join(format!("{LIST}.new")));
    let bytes = serde_json::to_vec(photos).map_err(|e| failed(e.to_string()))?;
    std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, &at)).map_err(|e| failed(crate::roll::system(&e)))
}

/// The loose photos kept in `apart`, the latest opened first, read off their list alone; one whose file is gone is left
/// out, its place on the list kept for the day it is back.
#[uniffi::export]
pub fn loose_photos(apart: String) -> Vec<String> {
    listed(Path::new(&apart)).into_iter().filter(|p| here(p)).collect()
}

/// `photos` taken out of the loose photos kept in `apart`, no photo touched; their sidecars stay, so one added again
/// finds its edits.
#[uniffi::export]
pub fn forget_photos(apart: String, photos: Vec<String>) -> Done<()> {
    let folder = Path::new(&apart);
    let mut left = listed(folder);
    left.retain(|p| !photos.contains(p));
    list(folder, &left)
}

#[uniffi::export]
impl Core {
    /// The tile of the loose photo at `photo`, whatever roll is open, `side` on its long side, drawn and kept as `thumbnail`
    /// does: on the sidecar `apart` keeps of it, even while a roll holding it too is open.
    pub fn loose_tile(&self, apart: String, photo: String, side: u32) -> Done<Picture> {
        let (folder, path) = (Path::new(&apart), Path::new(&photo));
        self.lock().store.flush();
        let read = oni_settings::sidecar::read_apart(folder, path, oni_decode::decodes_via_mosaic(path));
        let settings = read.map_err(|_| failed(tr("The photo cannot be read.")))?.settings;
        let key = format!("{}-{side}", crate::roll::tile_key(&photo, Some(folder)));
        self.tile(&photo, &key, &settings, side.max(1) as usize)
    }

    /// The loose photos listed in `apart`, `added` leading, opened as the phone's roll: each read in place, its sidecar in
    /// `apart`; a new one is laid as its preview reads, a negative on its generic film, a digital photo on the neutral one.
    pub fn open_photos(&self, apart: String, added: Vec<String>) -> Done<Roll> {
        let folder = PathBuf::from(apart);
        std::fs::create_dir_all(&folder).map_err(|e| failed(crate::roll::system(&e)))?;
        let fresh: Vec<String> = added
            .into_iter()
            .filter(|p| crate::roll::is_photo(Path::new(p)))
            .collect();
        // A file away, its card out, keeps its place on the list and is only left out of the photos opened.
        let mut photos = listed(&folder);
        photos.retain(|p| !fresh.contains(p));
        photos.splice(0..0, fresh);
        list(&folder, &photos)?;
        photos.retain(|p| here(p));
        let mut roll = self.opened_as_roll(folder, photos.clone(), true, || {})?;
        let read: Vec<(String, ConversionMode)> = photos
            .iter()
            .zip(&roll.prepared)
            .filter(|(_, ready)| !**ready)
            .map(|(p, _)| (p.clone(), film_read::film_of(Path::new(p)).unwrap_or(ConversionMode::Negative)))
            .collect();
        let (digital, negatives): (Vec<_>, Vec<_>) = read.into_iter().partition(|(_, film)| *film == ConversionMode::Digital);
        let digital: Vec<String> = digital.into_iter().map(|(p, _)| p).collect();
        let written: Vec<_> = negatives.into_iter().flat_map(|(p, film)| generic(p, film, None)).collect();
        if !written.is_empty() || !digital.is_empty() {
            let mut st = self.lock();
            st.store.land_roll(&written, None, None).map_err(|_| failed(tr("The photos could not be written.")))?;
            st.store.make_digital(&digital, VirtualStock::NEUTRAL).map_err(|_| failed(tr("The photos could not be written.")))?;
            let refused = st.store.flush();
            if let Some(why) = st.store.failure.take().or(refused) {
                return Err(failed(why));
            }
        }
        roll.prepared = oni_engine::across::each(&photos, |p| oni_engine::prepare::prepared(p));
        roll.name = tr("Single photos").to_string();
        Ok(roll)
    }

    /// The open photo's film named `stock`: a digital photo shot on its virtual film; a negative on the generic
    /// film under that name, its base kept, every photo sharing its reference following.
    pub fn set_stock(&self, stock: String) -> Done<Photo> {
        if self.lock().settings().mode == ConversionMode::Digital {
            self.choose("film.stock".into(), Some(oni_engine::prepare::digital_base(Some(&stock)).key().to_string()))?;
            return self.lock().photo();
        }
        let mut st = self.lock();
        let s = st.settings().clone();
        let r = filmed(&s).ok_or_else(|| failed(tr("This photo has no film to choose.")))?;
        let to = oni_measure::roll::filmed(r.clone(), Some(&stock), s.mode).ok_or_else(|| failed(tr("This photo has no film to choose.")))?;
        if to != *r {
            self.laid_on_roll(&mut st, |st| st.lay_carried(r.id, &to, Some(stock), oni_i18n::marked("Film")))?;
        }
        self.read_behind();
        st.photo()
    }
}

/// `path` laid on `film`'s generic reference over `held`, else over what its sidecar holds, no frame read: a reference of
/// its own, so a base picked on it lays on it alone.
fn generic(path: String, film: ConversionMode, held: Option<&PipelineSettings>) -> Vec<oni_core::store::roll::WrittenFrame> {
    let asked = roll_measure::Asked {
        open: held.map(|s| (path.clone(), s.clone())),
        frames: vec![path],
        film,
        window: Rect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
        mask: None,
        stock: None,
        modes: Modes::current(),
        whites: Whites::at_first(film),
    };
    roll_measure::generic(asked).written.unwrap_or_default()
}

#[uniffi::export]
impl Core {
    /// The open single photo read as `film` where its preview misread it: a negative laid on that film's generic
    /// reference, its base asked again, a digital photo on the neutral film; one step.
    pub fn set_film(&self, film: Film) -> Done<Photo> {
        let mut st = self.lock();
        let path = st.path()?;
        if Film::of_photo(st.settings()) == Some(film) {
            return st.photo();
        }
        let refused = st.store.flush();
        if let Some(why) = st.store.failure.take().or(refused) {
            return Err(failed(why));
        }
        let at = path.clone();
        let laid = match film {
            Film::Digital => st.store.make_digital(&[path], VirtualStock::NEUTRAL).map(|_| ()),
            _ => st.store.land_roll(&generic(path, film.mode(), None), None, None).map(|_| ()),
        };
        laid.map_err(|_| failed(tr("The photos could not be written.")))?;
        // The other film's base lies elsewhere, its lamp told another way.
        st.bases.remove(&at);
        let asked = st.open.map(|i| self.screens.asking.of(i as u32)).unwrap_or_default();
        let st = self.read_open(st, &at, &asked).map_err(|_| failed(tr("Another photo was asked.")))?;
        self.draw_as(&st, |s| s.clone());
        st.photo()
    }

    /// Photo `index`, a single one, as `set_film` would leave it on `film`, `side` on its long side, nothing laid; on its
    /// own film, as it stands. None once another photo is open: what it reads of itself is read with the state free.
    pub fn film_picture(&self, index: u32, film: Film, side: u32) -> Done<Option<Picture>> {
        let on = |st: &crate::State| st.open == Some(index as usize);
        let (path, s) = {
            let st = self.lock();
            if !on(&st) {
                return Ok(None);
            }
            (st.path()?, st.settings().clone())
        };
        let asked = self.screens.asking.of(index);
        let read = {
            let _watched = crate::asked::Watched::by(&asked);
            let shown = if Film::of_photo(&s) == Some(film) { Ok(s) } else { self.read_on(&path, &s, film) };
            shown.and_then(|s| Ok((self.negatives.of(&self.engine, &path, Reading::of(&s)).map_err(failed)?, s)))
        };
        // Its decode is called off with the photo it was for: no fault of the file's.
        if asked.abandoned() {
            return Ok(None);
        }
        let (negative, shown) = read?;
        self.screens.viewing.yielded(PICTURE_YIELD);
        if !on(&self.lock()) {
            return Ok(None);
        }
        developed(&self.engine, &negative, &shown, side).map(Some)
    }
}

impl Core {
    /// The single photo at `path` on `s` turned to `film`, with all its opening there reads of it.
    fn read_on(&self, path: &str, s: &PipelineSettings, film: Film) -> Done<PipelineSettings> {
        let laid = match film {
            Film::Digital => Some(oni_core::store::roll::digital(s, VirtualStock::NEUTRAL)),
            _ => generic(path.to_string(), film.mode(), Some(s)).pop().map(|(.., now)| now),
        };
        let mut s = laid.ok_or_else(|| failed(tr("The photo cannot be read.")))?;
        // One decode, made first, gives the copy each read below asks.
        self.negatives.of(&self.engine, path, Reading::of(&s)).map_err(failed)?;
        let scanned = self.scanned();
        if let Some(window) = crate::window::missing(path, &s, &scanned) {
            s.geometry.measure_window = Some(window);
        }
        if reference(&s).is_some_and(|r| r.awaiting_base)
            && let Ok(Some(found)) = base::found(&[(path.to_string(), s.clone())], |_| ())
            && let Some(r) = found.laid
        {
            s = oni_core::auto::waiting(oni_core::balance::carried(&r, &s), Modes::current());
        }
        Ok(balanced(path, own::settled(path, s, &scanned)))
    }
}
