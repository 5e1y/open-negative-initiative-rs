//! A roll opened from its folder, and its photos one after the other.

use super::*;
use crate::screen::Ahead;
use oni_core::balance::Auto;
use oni_decode::Abandon;
use std::sync::MutexGuard;
use std::sync::atomic::Ordering;

/// Whether the file at `path` is a photo by its name. A hidden file is none: a Mac lays a `._` twin of each file on a
/// card, a photo's extension on it and no picture in it.
pub(crate) fn is_photo(path: &Path) -> bool {
    if let Some(cut) = oni_settings::cut::of(path) {
        return cut.scan.is_file();
    }
    let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
    !hidden && path.is_file() && oni_library::library::is_importable(path)
}

/// The photos of `folder` the engine reads, each RAW paired with its JPEG, in name order.
fn photos_in(folder: &Path) -> Done<Vec<String>> {
    let entries = std::fs::read_dir(folder).map_err(|e| failed(e.to_string()))?;
    let mut photos: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_photo(p))
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    photos.sort();
    oni_engine::adobe_dng::superseded(&mut photos);
    oni_library::folders::paired(&mut photos, |p| oni_settings::sidecar::url_for(Path::new(p)).exists());
    oni_settings::cut::standing(&mut photos);
    Ok(photos)
}

#[uniffi::export]
impl Core {
    /// Opens the roll in `folder`, the one roll the phone holds; the photo open before is written and closed.
    pub fn open_roll(&self, folder: String) -> Done<Roll> {
        let folder = PathBuf::from(folder);
        if crate::loose::is_loose(&folder) {
            return self.open_photos(folder.to_string_lossy().into_owned(), Vec::new());
        }
        // The disk answers its first question once awake: until it does, no photo can be counted.
        let doing = self.counter.acting(crate::Act::Waiting);
        let photos = photos_in(&folder)?;
        doing.over(crate::Act::Reading, photos.len(), Vec::new());
        self.opened_as_roll(folder, photos, false, || doing.one(None))
    }

    /// Why no sidecar can be written in the open roll's folder now, the system's own words; none when one can, or no
    /// roll is open.
    pub fn refusal(&self) -> Option<String> {
        let folder = self.lock().folder.clone()?;
        refusal(&folder)
    }

    /// The open roll's writes its folder refused, tried again once it takes one: none when every one landed, else the
    /// first refusal; while the folder still refuses, the system's words, nothing written.
    pub fn heal(&self) -> Option<String> {
        let mut st = self.lock();
        let folder = st.folder.clone()?;
        if let Some(words) = refusal(&folder) {
            return Some(words);
        }
        // The refusal said before is the one tried again, its words now its outcome's.
        st.store.failure = None;
        let retried = st.store.retry_unsaved(None);
        let flushed = st.store.flush();
        retried.or(flushed).or_else(|| st.store.failure.take())
    }

    /// Opens photo `index` of the roll, the photo asked last (asked now when none is), laying what the automatic modes
    /// read on it as it opens; another photo asked before or while it reads calls it off, nothing laid.
    pub fn open_photo(&self, index: u32) -> Done<Photo> {
        // An export yields to a photo opening, from the hand's tap to its first frame asked.
        let _opening = self.screens.viewing.opening();
        let asked = self.screens.asking.open(index);
        if asked.abandoned() {
            return Err(failed(tr("Another photo was asked.")));
        }
        let mut st = self.lock();
        // A refused open leaves the open photo asked, its frames painting on.
        let refused = |st: &State, why: String| {
            self.screens.asking.back(index, st.open.map(|o| o as u32));
            Err(failed(why))
        };
        let Some(path) = st.photos.get(index as usize).cloned() else { return refused(&st, tr("This photo is no longer in the roll.").into()) };
        // Its disk away takes its sidecar along: the photo would read as one its roll never prepared.
        if oni_settings::sidecar::writer::stamp(Path::new(&path)).is_none() {
            return refused(&st, tr(oni_core::store::UNSEEN).into());
        }
        // A photo its roll has not measured opens nothing, as the studio's gallery keeps it.
        if !oni_engine::prepare::prepared(&path) {
            return refused(&st, tr("This photo is not prepared yet: prepare the roll first.").into());
        }
        st.store.flush();
        // A sidecar that cannot be read is said and the frame opens on its rest, as the studio's does.
        let unread = st.store.open(&path).err().map(|e| e.to_string());
        st.open = Some(index as usize);
        // What the photo left was refused is its own: an edit no disk took is kept, and the next flush tells it.
        st.store.failure = None;
        if !self.counter.exporting.load(Ordering::Acquire) {
            self.let_go(Some(&path));
        }
        let opened = st.settings().clone();
        st = match self.read_open(st, &path, &asked) {
            Ok(st) => st,
            Err(Unread::Asked) => return Err(failed(tr("Another photo was asked."))),
            // A step that closed the photo meanwhile (a Prepare) leaves it unopened, said so.
            Err(Unread::Closed) => return refused(&self.lock(), tr("The roll changed while this photo opened.").into()),
        };
        // What the automatic modes laid on a photo no hand moved is still the roll's look, no edit.
        if *st.settings() != opened {
            let after = st.settings().clone();
            self.followed(&st, &[(path.clone(), opened)], |_| Some(after.clone()));
        }
        let ahead = self.around(&st, index as usize);
        let photo = st.photo();
        // The size its header reads, so the view is laid before its first frame; a roll awaiting its base opens fitted.
        let s = st.settings();
        let full = oni_decode::full_size(Path::new(&path)).map(|(w, h)| oni_engine::render::shown((w as f64, h as f64), s));
        let (turn, keep) = (crate::screen::Turn::of(s), !reference(s).is_some_and(|r| r.awaiting_base));
        drop(st);
        self.opened(index, ahead, full, turn, keep);
        if let Some(why) = unread {
            self.screens.refuse(why);
        }
        photo
    }

    /// Photo `index`, which its roll's Prepare left out, joined to the roll and opened: the roll's preparation and settings
    /// laid on it from the open photo, else the roll's first prepared one, its own look kept, written outside the undo.
    pub fn measure_photo(&self, index: u32) -> Done<Photo> {
        let (path, donor, by) = {
            let mut st = self.lock();
            let path = st.photos.get(index as usize).cloned().ok_or_else(|| failed(tr("This photo is no longer in the roll.")))?;
            if self.flat_field(&st) == Some(index as usize) {
                return Err(failed(tr("The light source photo is not measured with its roll.")));
            }
            st.store.flush();
            let open = st.path().ok().filter(|p| oni_engine::prepare::prepared(p)).map(|p| (st.settings().clone(), p));
            let first = || st.photos.iter().find(|p| oni_engine::prepare::prepared(p)).map(|p| (kept(p), p.clone()));
            let (donor, by) = open.or_else(first).ok_or_else(|| failed(tr("No photo of this roll is prepared yet: prepare the roll first.")))?;
            (path, donor, by)
        };
        // Measured, the photo is the one asked.
        self.ask_photo(index);
        if !oni_engine::prepare::prepared(&path) {
            let file = Path::new(&path);
            // Evened out with the roll as its Prepare would have: the shared black lies on every photo's bare film alike.
            let stops = oni_engine::prepare::captures::joining(&path, &by, donor.capture_stops);
            let joined = |loaded: &PipelineSettings| match oni_core::store::joining(&donor, &path, loaded) {
                Some(joined) => oni_core::auto::joined(PipelineSettings { capture_stops: stops, ..joined }, Modes::current()),
                None => loaded.clone(),
            };
            oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), joined).map_err(|e| failed(e.to_string()))?;
            // Written beside the store, which holds the roll's frames it found: they are found again, this one with them.
            self.lock().store.forget_measured();
        }
        self.open_photo(index)
    }
}

/// Why what the open photo reads of itself was not all laid: another photo asked, or the photo closed meanwhile.
pub(crate) enum Unread {
    Asked,
    Closed,
}

impl Core {
    /// The roll as the screen reads it ahead from photo `i`, open: the next one first, then the one before, walking away
    /// from it to the roll's ends.
    pub(super) fn around(&self, st: &State, i: usize) -> Ahead {
        let around = (1..st.photos.len()).flat_map(|n| [i + n, i.wrapping_sub(n)]);
        Ahead { open: self.named(st.photos.get(i).into_iter()).pop(), others: self.named(around.filter_map(|n| st.photos.get(n))), scanned: self.scanned() }
    }

    /// What the open photo at `path` reads of itself laid on it, no step of its own: the window its picture is found in,
    /// its own reading and what the automatic modes read, each under `asked` with the state free.
    pub(crate) fn read_open<'a>(&'a self, mut st: MutexGuard<'a, State>, path: &str, asked: &Abandon) -> Result<MutexGuard<'a, State>, Unread> {
        let again = || {
            let st = self.lock();
            if asked.abandoned() {
                return Err(Unread::Asked);
            }
            if st.path().ok().as_deref() == Some(path) { Ok(st) } else { Err(Unread::Closed) }
        };
        let doing = self.counter.acting(crate::Act::Reading);
        if let Some(window) = crate::window::missing(path, st.settings(), &self.scanned()) {
            st.store.lay_found_window(path, window);
        }
        // The decode the photo is shown from, made first, gives the copy each read below asks: one decode serves them all.
        let decoded = |s: &PipelineSettings| {
            let reading = oni_engine::render::Reading::of(s);
            if !oni_engine::render::copies::holds(Path::new(path), &reading) {
                let _ = self.negatives.of(&self.engine, path, reading);
            }
        };
        // A photo alone is laid on the base it shows; a roll's is laid by its Prepare or a pick.
        if st.stands_alone() && st.unfound() {
            let s = st.settings().clone();
            drop(st);
            let found = {
                let _watched = crate::asked::Watched::by(asked);
                decoded(&s);
                doing.at(crate::Act::Black);
                base::found(&[(path.to_string(), s)], |_| ())
            };
            st = again()?;
            if let Ok(found) = found {
                let at = found.as_ref().map(|f| f.shown.at);
                if let Some(r) = found.and_then(|f| f.laid) {
                    st.store.lay_own_reading(path, &r);
                }
                let place = Place::on(st.settings(), at);
                st.bases.insert(path.to_string(), place);
            }
        }
        if reference(st.settings()).is_some_and(RollReference::unread) {
            let s = st.settings().clone();
            drop(st);
            let read = {
                let _watched = crate::asked::Watched::by(asked);
                decoded(&s);
                doing.at(crate::Act::Converting);
                own::made(path, &s, &self.scanned())
            };
            st = again()?;
            if let Some(read) = read {
                st.store.lay_own_reading(path, &read);
            }
        }
        if own::unwhitened(st.settings()) {
            let s = st.settings().clone();
            drop(st);
            let white = {
                let _watched = crate::asked::Watched::by(asked);
                decoded(&s);
                doing.at(crate::Act::Converting);
                own::white(path, &s)
            };
            st = again()?;
            if let Some(white) = white {
                st.store.lay_read_white(path, white);
            }
        }
        for a in oni_params::automations() {
            let s = st.settings().clone();
            let mut opening = a.opening(&Reader, path, &s);
            if opening == Opening::Reads {
                // Read outside the lock and under the ask, so a photo asked since opens without waiting for this read.
                drop(st);
                let read = {
                    let _watched = crate::asked::Watched::by(asked);
                    decoded(&s);
                    doing.at(crate::Act::Converting);
                    a.read(&Reader, path, &s)
                };
                st = again()?;
                if read.is_none() {
                    continue;
                }
                opening = a.opening(&Reader, path, st.settings());
            }
            if let Opening::Lays(next) = opening {
                st.store.lay_read_balance(path, &next);
            }
        }
        Ok(st)
    }

    /// `photos` opened as the one roll the phone holds, kept in `folder`, their sidecars there where `apart`, else beside
    /// each, the photo open before written and closed; `read` hears each photo as the disk has given what an opening asks.
    pub(crate) fn opened_as_roll(&self, folder: PathBuf, photos: Vec<String>, apart: bool, read: impl Fn() + Sync) -> Done<Roll> {
        let mut st = self.lock();
        st.store.flush();
        st.store.close();
        st.store.retry_unsaved(None);
        // The steps are the list's: on another they would write photos the screen no longer shows, or their other sidecar.
        let mut lists = [st.photos.clone(), photos.clone()];
        lists.iter_mut().for_each(|l| l.sort_unstable());
        if st.folder.as_ref() != Some(&folder) || apart && lists[0] != lists[1] {
            st.store.forget_history();
            if !self.counter.exporting.load(Ordering::Acquire) {
                self.let_go(None);
            }
        }
        // A photo in a roll and among the single photos has a sidecar in each: none may land in the other's.
        let left: Vec<&Path> = st.photos.iter().map(Path::new).collect();
        oni_settings::sidecar::pending::settle(&left);
        match apart {
            true => oni_settings::sidecar::keep_apart(&folder, photos.iter().map(PathBuf::from)),
            false => oni_settings::sidecar::keep_beside(photos.iter().map(Path::new)),
        }
        st.store.set_archive_paths(photos.clone());
        let prepared: Vec<bool> = oni_engine::across::each(&photos, |p| {
            let prepared = oni_engine::prepare::prepared(p);
            // Its header too, which the screen asks of every photo next: the count then ends with what the disk is asked.
            oni_decode::full_size(Path::new(p));
            read();
            prepared
        });
        let names = photos.iter().map(|p| name_of(p)).collect();
        // What was asked behind the hand was the roll left's; the same roll opened again, a Prepare written, keeps it.
        let same = st.folder.as_ref() == Some(&folder);
        if !same {
            self.behind.clear();
            self.apart_again();
        }
        *self.paths.lock().unwrap_or_else(|e| e.into_inner()) = photos.clone();
        // Single photos come from any camera: none says where another's picture lies.
        let format = self.scanned().format.filter(|_| same);
        let together = if crate::loose::is_loose(&folder) { Vec::new() } else { photos.clone() };
        *self.scanned.lock().unwrap_or_else(|e| e.into_inner()) = Scanned { photos: Arc::new(together), format };
        (st.folder, st.photos, st.open, st.flat) = (Some(folder.clone()), photos, None, None);
        *self.loose.lock().unwrap_or_else(|e| e.into_inner()) = apart.then(|| folder.clone());
        st.negatives.clear();
        self.screens.release();
        self.unlooked();
        // A format's change moves a photo's look by no hand: what it lays is the roll's own, never an edit.
        let before = |p: &String| oni_settings::migrate::before(Path::new(p)).map(|s| (p.clone(), s));
        let older: Vec<(String, PipelineSettings)> = oni_engine::across::each(&st.photos, before).into_iter().flatten().collect();
        self.followed(&st, &older, |p| Some(kept(p)));
        self.unbalanced(&folder, &st.photos);
        // The roll read from its opening, while its film is chosen: its tiles, its measure and its photos then wait on no RAW,
        // and it reads each look as just laid.
        self.screens.read_ahead(Ahead { open: None, others: self.named(st.photos.iter()), scanned: self.scanned() });
        self.read_behind();
        let film = st.photos.iter().zip(&prepared).find(|(_, ready)| **ready).and_then(|(p, _)| Film::of(kept(p).mode));
        let stock = film.and(oni_library::folders::roll(&folder.to_string_lossy()).and_then(|f| f.stock));
        let stock_name = stock.as_deref().and_then(stock_named);
        Ok(Roll { name: name_of(&folder.to_string_lossy()), photos: names, prepared, refusal: refusal(&folder), film, stock, stock_name })
    }

    /// The Soft balance photos of `folder` opened on by default taken off them, once a roll: the roll's own look, no edit.
    /// A roll prepared elsewhere keeps its own, and another choice or a filter the hand moved stays.
    fn unbalanced(&self, folder: &Path, photos: &[String]) {
        let record = Record::load(&self.support, folder);
        if record.unbalanced {
            return;
        }
        let taken = if record.prepared_here() || crate::loose::is_loose(folder) {
            oni_engine::across::each(photos, |p| {
                let before = kept(p);
                if before.auto_balance_mode() != Some(Auto::Soft) {
                    return Ok(None);
                }
                let file = Path::new(p);
                let after = oni_core::balance::original(&before);
                oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), oni_core::balance::original).map(|moved| moved.then_some((before, after)))
            })
        } else {
            Vec::new()
        };
        Record::update(&self.support, folder, |record| {
            // A photo whose write was refused is tried again as the roll next opens.
            record.unbalanced = taken.iter().all(Result::is_ok);
            for (photo, moved) in photos.iter().zip(taken) {
                if let Ok(Some((before, after))) = moved {
                    record.followed(photo, &before, &after);
                }
            }
            true
        });
    }
}
