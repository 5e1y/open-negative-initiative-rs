//! What a photo reads of itself alone over the black its roll shares, where its whites stand on it: read before the photo is
//! shown, then written with it, so no other photo and no fixed film decides for it.

use super::*;
use oni_core::auto::Found;
use oni_measure::roll::Measured;
use oni_settings::frame::Own;
use oni_settings::span::placed;
use oni_spreads::Readings;
use std::sync::PoisonError;

/// How far each channel moves from the gains `m` was read at to `r`'s, in shares of the axis.
fn moved(r: &RollReference, m: &Measured, mode: ConversionMode) -> [f32; 3] {
    [0, 1, 2].map(|c| oni_settings::axis::graduation::shift(r.stops[c] - m.stops[c], mode))
}

/// How the film spreads on the photo at `path`, over the black of its reference `r`, `m` its lights.
pub(super) fn readings(path: &str, s: &PipelineSettings, r: &RollReference, m: &Measured) -> Option<Readings> {
    let by = moved(r, m, s.mode);
    let black = [0, 1, 2].map(|c| r.black[c] - by[c]);
    oni_engine::prepare::spreads::of(path, &start(s), black, m.tails.map(|t| t[1]))
}

/// `r`, the reference of the photo at `path`, given the photo's own reading where its whites wait on it, the lights alone
/// of a black and white one put back alone; as it is where nothing could be read.
pub(crate) fn read(path: &str, s: &PipelineSettings, r: RollReference, scanned: &Scanned) -> RollReference {
    let colour = s.mode == ConversionMode::Negative;
    if !r.unread() || !colour && r.linked() != Some(false) {
        return r;
    }
    let s = &windowed(path, s, scanned);
    let Some(m) = lights::of(path, s) else { return r };
    let spreads = colour.then(|| readings(path, s, &r, &m)).flatten().map(|x| oni_engine::prepare::spreads::heard(&x)).unwrap_or_default();
    let by = moved(&r, &m, s.mode);
    let own = Own { black: r.black, lights: [0, 1, 2].map(|c| m.tails[c][1] + by[c]), spreads };
    placed(RollReference { own: Some(own), ..r })
}

/// Whether the whites of a colour photo wait on what it reads of itself.
fn unread(s: &PipelineSettings) -> bool {
    s.mode == ConversionMode::Negative && filmed(s).is_some_and(RollReference::unread)
}

/// The reference of the photo at `path` on `s`, its own reading made; none where it waited on none or none could be made.
/// A black and white photo stands as stored: only a hand putting it back alone has it read.
pub(crate) fn made(path: &str, s: &PipelineSettings, scanned: &Scanned) -> Option<RollReference> {
    let r = filmed(s).filter(|_| unread(s))?;
    Some(read(path, s, r.clone(), scanned)).filter(|read| !read.unread())
}

/// Whether the photo's automatic White point may be read: it waits on it, its base answered and its whites its own, as
/// either moves where its lights lie.
pub(crate) fn unwhitened(s: &PipelineSettings) -> bool {
    Modes::current().white && reference(s).is_none_or(|r| !r.awaiting_base) && !unread(s) && oni_core::auto::waits(s)
}

/// The White point the photo at `path` reads on `s`, which holds its window, where its automatic one waits on it.
pub(crate) fn white(path: &str, s: &PipelineSettings) -> Option<f32> {
    unwhitened(s).then(|| oni_engine::measuring::white::read(path, s, false)).flatten()
}

/// `s`, the open photo at `path` once its film's black, whites or window moved, its automatic White point read again there.
pub(crate) fn moved_under(path: &str, s: PipelineSettings) -> PipelineSettings {
    let s = oni_core::auto::waiting(s, Modes::current());
    Found { balance: None, white: white(path, &s) }.laid(&s)
}

/// `s` as the photo at `path` is shown: on its own reading where its whites wait on it, then on its own White point.
pub(crate) fn settled(path: &str, s: PipelineSettings, scanned: &Scanned) -> PipelineSettings {
    let s = match made(path, &s, scanned) {
        Some(r) => oni_core::balance::carried(&r, &s),
        None => s,
    };
    if !unwhitened(&s) {
        return s;
    }
    let white = white(path, &windowed(path, &s, scanned));
    Found { balance: None, white }.laid(&s)
}

/// The photo at `path` decoded for what reads its copy, the decode kept for its opening, unless its copy is held.
pub(super) fn copied(path: &str, s: &PipelineSettings) {
    let reading = render::Reading::of(s);
    if !render::copies::holds(Path::new(path), &reading) {
        render::keep(Path::new(path), &reading);
    }
}

/// The photo at `path` of the open roll read for itself where it waits on it, every picture of the roll found first, then
/// written; the open one is read as it opens.
pub(crate) fn written(roll: &crate::behind::Roll, path: &str, scanned: &Scanned) {
    let lock = || roll.state.lock().unwrap_or_else(PoisonError::into_inner);
    let held = |st: &State| st.photos.iter().any(|p| p == path) && st.path().ok().as_deref() != Some(path);
    if !held(&lock()) {
        return;
    }
    let before = kept(path);
    if !unread(&before) && !unwhitened(&before) {
        return;
    }
    for other in scanned.photos.iter() {
        // A roll left has no more of its pictures found.
        if !held(&lock()) {
            return;
        }
        scanned.ahead(other);
    }
    // Twenty readings take every core: they wait for the hand to rest.
    roll.viewing.rested();
    copied(path, &before);
    let read = settled(path, before.clone(), scanned);
    if read == before {
        return;
    }
    let own = filmed(&read).and_then(|r| r.own);
    let st = lock();
    if !held(&st) {
        return;
    }
    let file = Path::new(path);
    // The roll may have moved while the photo was read: a reading over another black or other whites is made again, never laid.
    let laid = |s: &PipelineSettings| {
        let on = match (filmed(s), own) {
            (Some(r), Some(own)) if r.unread() && r.black == own.black => oni_core::balance::carried(&placed(RollReference { own: Some(own), ..r.clone() }), s),
            _ => s.clone(),
        };
        let white = read.auto_white_point.filter(|_| on.levels == read.levels && oni_core::auto::waits(&on));
        Found { balance: None, white }.laid(&on)
    };
    let wrote = oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), laid);
    if let (Ok(true), Some(folder)) = (wrote, &st.folder) {
        follow(&roll.support, folder, &[(path.to_string(), before)], |p| Some(kept(p)));
    }
}

impl Core {
    /// Every photo of the open roll whose whites or White point wait on its own reading read behind the hand, one at a time.
    pub(crate) fn read_behind(&self) {
        let photos = self.paths.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let roll = crate::behind::Roll { state: self.state.clone(), support: self.support.clone(), viewing: self.screens.viewing.clone() };
        self.behind.own(photos, &self.scanned(), &roll);
    }
}

#[uniffi::export]
impl Core {
    /// The open photo on what its roll's photos, or those read with it, say together, or put back on its own reading
    /// alone; its black and every edit stay, one step. Refused where nothing was read together, or on the photo alone.
    pub fn set_linked(&self, linked: bool) -> Done<Photo> {
        let mut st = self.lock();
        let (path, s) = (st.path()?, st.settings().clone());
        let r = filmed(&s).filter(|r| r.linked().is_some()).ok_or_else(|| failed(tr("This roll was never measured.")))?;
        let to = placed(read(&path, &s, RollReference { alone: !linked, ..r.clone() }, &self.scanned()));
        if !linked && to.unread() {
            return Err(failed(tr("Nothing could be read on this photo.")));
        }
        if to != *r {
            self.laid_on_roll(&mut st, |st| st.lay_reaching(Reach::Frames(vec![path]), &to, &s, None, oni_i18n::marked("Conversion")))?;
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}
