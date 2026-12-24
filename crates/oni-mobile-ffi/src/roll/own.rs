//! What a photo reads of itself alone over the black its roll shares, where its whites stand on it: read before the photo is
//! shown, then written with it, so no other photo and no fixed film decides for it.

use super::*;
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

/// The reference of the photo at `path` on `s`, its own reading made; none where it waited on none or none could be made.
/// A black and white photo stands as stored: only a hand putting it back alone has it read.
pub(crate) fn made(path: &str, s: &PipelineSettings, scanned: &Scanned) -> Option<RollReference> {
    let r = filmed(s).filter(|r| r.unread() && s.mode == ConversionMode::Negative)?;
    Some(read(path, s, r.clone(), scanned)).filter(|read| !read.unread())
}

/// `s` as the photo at `path` is shown: on its own reading where its whites wait on it.
pub(crate) fn settled(path: &str, s: PipelineSettings, scanned: &Scanned) -> PipelineSettings {
    match made(path, &s, scanned) {
        Some(r) => oni_core::balance::carried(&r, &s),
        None => s,
    }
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
    if !filmed(&before).is_some_and(RollReference::unread) {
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
    let Some(own) = made(path, &before, scanned).and_then(|r| r.own) else { return };
    let st = lock();
    if !held(&st) {
        return;
    }
    let file = Path::new(path);
    // The roll may have moved while the photo was read: a reading over another black is made again, never laid.
    let laid = |s: &PipelineSettings| match filmed(s) {
        Some(r) if r.unread() && r.black == own.black => oni_core::balance::carried(&placed(RollReference { own: Some(own), ..r.clone() }), s),
        _ => s.clone(),
    };
    let wrote = oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), laid);
    if let (Ok(true), Some(folder)) = (wrote, &st.folder) {
        follow(&roll.support, folder, &[(path.to_string(), before)], |p| Some(kept(p)));
    }
}

impl Core {
    /// Every photo of the open roll whose whites wait on its own reading read behind the hand, one at a time.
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
