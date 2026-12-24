//! A film's bare base and its lights: picked, probed, skipped, read together, and the decode they are read on.

use super::*;
use crate::behind::Aim;
use oni_engine::prepare::bare_film;
use std::time::Instant;

/// The reference of a colour photo standing alone once its base is answered, which other photos' lights may be laid on.
pub(super) fn answered(s: &PipelineSettings) -> Option<&RollReference> {
    filmed(s).filter(|r| !r.awaiting_base && s.mode == ConversionMode::Negative)
}

/// The settings the roll was measured from, which a pick reads on, on the decode the photo's levels apply to.
pub(crate) fn start(s: &PipelineSettings) -> PipelineSettings {
    let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
    let mut start = oni_measure::roll::start(s, s.mode, window, None, s.capture_stops);
    start.camera_channels = s.camera_channels;
    start.inverted_source = false;
    start.rgb_passes = s.rgb_passes.clone();
    start
}

/// The disc a base pick reads, in pixels of the measuring copy.
fn base_radius() -> f64 {
    oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS)
}

/// Bare film found on one of the photos looked at, and their reference on it as a pick there reads it, where it is sure
/// enough to be laid.
pub(crate) struct Found {
    pub shown: bare_film::Shown,
    pub laid: Option<RollReference>,
}

/// The bare film of `photos`, one roll's or a photo alone, found with no hand, each told to `read` once it is; none where
/// none shows.
pub(crate) fn found(photos: &[(String, PipelineSettings)], read: impl Fn(&str) + Sync) -> Result<Option<Found>, bare_film::Unread> {
    let Some(shown) = bare_film::shown(photos, read)? else { return Ok(None) };
    let picked = || {
        let (path, s) = photos.iter().find(|(p, _)| *p == shown.path)?;
        let read = oni_engine::measuring::measurer()?.base_reading(path, &start(s), shown.at, base_radius())?;
        Some(oni_measure::roll::rebased(reference(s)?, read.fractions, s.mode))
    };
    let laid = shown.sure.then(picked).flatten();
    Ok(Some(Found { shown, laid }))
}

/// Where a photo's bare film lies on its scan, none where it shows none, and the base laid when it was looked for: on
/// another base it says nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    base: Option<[f32; 3]>,
    at: Option<Point>,
}

impl Place {
    /// `at`, the bare film the photo on `s` was laid on or waits for.
    pub fn on(s: &PipelineSettings, at: Option<Point>) -> Place {
        Place { base: laid_base(s), at }
    }
}

/// The base the photo on `s` stands on; none while it waits for one, or where it was skipped.
fn laid_base(s: &PipelineSettings) -> Option<[f32; 3]> {
    reference(s).filter(|r| !r.awaiting_base)?.base
}

/// Whether the photo on `s` stands on bare film read by a hand or with none.
pub(super) fn laid(s: &PipelineSettings) -> bool {
    laid_base(s).is_some()
}

/// Each channel's density under the decode's white of the base the photo on `s` stands on, as `bare_film` tells a tone.
fn laid_tone(s: &PipelineSettings) -> Option<[f32; 3]> {
    use oni_settings::axis::{density_axis, graduation};
    let (base, r) = (laid_base(s)?, reference(s)?);
    let pedestal = density_axis::pedestal(start(s).density_ceiling);
    let light = |c: usize| 10f32.powf(-graduation::value(base[c] - graduation::shift(r.stops[c], s.mode), s.mode)) - pedestal;
    Some([0, 1, 2].map(|c| light(c).max(1e-4).log10()))
}

/// Where the photo at `path` on `s` shows the bare film it stands on, or the one `guessed` for its roll, else its own guess
/// where none is laid.
fn placed(path: &str, s: &PipelineSettings, guessed: Option<[f32; 3]>) -> Result<Option<Point>, bare_film::Unread> {
    let laid = laid_tone(s);
    if let Some(tone) = laid.or(guessed)
        && let Some(at) = bare_film::held(path, s, tone)?
    {
        return Ok(Some(at));
    }
    if laid.is_some() {
        return Ok(None);
    }
    Ok(bare_film::shown(&[(path.to_string(), s.clone())], |_| ())?.map(|shown| shown.at))
}

/// The bare film's light the window fractions `read` stand for on `start`, each channel's density undone through the
/// graduation and the pedestal, encoded on the sRGB curve as Prepare's frames show the negative.
pub(super) fn swatch(read: [f32; 3], start: &PipelineSettings) -> Vec<u8> {
    use oni_settings::axis::{density_axis, graduation};
    let pedestal = density_axis::pedestal(start.density_ceiling);
    read.iter().map(|f| crate::srgb_code(10f32.powf(-graduation::value(*f, start.mode)) - pedestal)).collect()
}

/// The longest a conversion's picture waits on the viewer's work.
pub(super) const PICTURE_YIELD: std::time::Duration = std::time::Duration::from_millis(500);

/// The reference a photo standing `alone` has its whites placed on, given the photo's own lights as its framing holds
/// them; those read with other photos of its film are kept, and a roll's are its measure's.
fn lit(path: &str, s: &PipelineSettings, alone: bool, r: RollReference, scanned: &Scanned) -> RollReference {
    if !alone || matches!(r.lights, Some(Lights::Over(_))) {
        return r;
    }
    // A photo with nothing to place its lights on keeps its film's spans as they are.
    RollReference { lights: lights::tails(path, &windowed(path, s, scanned)).map(Lights::At), ..r }
}

/// `r`, the reference of the photo at `path` on `s`, on the bare film read at `fractions`, all it waits on read over it.
fn rebased_on(path: &str, s: &PipelineSettings, alone: bool, r: RollReference, fractions: [f32; 3], scanned: &Scanned) -> RollReference {
    let on = oni_measure::roll::rebased(&lit(path, s, alone, r, scanned), fractions, s.mode);
    own::read(path, s, oni_measure::span::placed(on), scanned)
}

/// What a pick of the film `aim` stands on asks of its photo, its White point last, read and kept for it.
pub(crate) fn read_aimed(aim: &Aim) {
    let Some(r) = reference(&aim.settings).cloned() else { return };
    let on = rebased_on(&aim.path, &aim.settings, aim.alone, r, aim.fractions, &aim.scanned);
    own::moved_under(&aim.path, oni_core::balance::rebased(&on, &aim.settings));
}

/// The reference of the photo at `path` on `s` with its whites as `whites` says, all it waits on read. Refused where nothing
/// could be read.
fn on_whites(path: &str, s: &PipelineSettings, alone: bool, whites: Whites, scanned: &Scanned) -> Done<RollReference> {
    let r = filmed(s).ok_or_else(|| failed(tr("This photo has no film to place its whites on.")))?;
    let asked = RollReference { whites: whites.into(), ..r.clone() };
    let to = if s.mode == ConversionMode::Negative || r.linked() == Some(false) {
        own::read(path, s, asked, scanned)
    } else if r.lights.is_none() {
        lit(path, s, alone, asked, scanned)
    } else {
        asked
    };
    // Before its base is answered a photo reads nothing: the pick reads it on the whites chosen.
    let unlit = to.whites == oni_settings::frame::Whites::Extremes && to.lights.is_none() && to.own.is_none() && !to.awaiting_base;
    if to.unread() || unlit {
        return Err(failed(tr("Nothing could be read on this photo.")));
    }
    Ok(oni_measure::span::placed(to))
}

impl State {
    /// Whether the open photo awaits a base not looked for yet.
    pub(super) fn unfound(&self) -> bool {
        reference(self.settings()).is_some_and(|r| r.awaiting_base) && self.place().is_none()
    }

    /// Where the open photo's bare film was looked for on the base it stands on; none before it was.
    fn place(&self) -> Option<Place> {
        let place = *self.bases.get(&self.path().ok()?)?;
        (place.base == laid_base(self.settings())).then_some(place)
    }

    /// Where the open photo's bare film lies, fractions of its scan from the top left, once it was looked for.
    pub(super) fn base_shown(&self) -> Option<ScanPoint> {
        self.place()?.at.map(|at| ScanPoint { x: at.x, y: at.y })
    }

    /// The tone the open photo's roll was found to stand on, though not surely enough to be laid.
    fn guessed(&self) -> Option<[f32; 3]> {
        self.guessed.get(self.folder.as_ref()?).copied()
    }

    /// `lit` for the open photo.
    pub(crate) fn lit(&self, r: RollReference, s: &PipelineSettings, scanned: &Scanned) -> Done<RollReference> {
        Ok(lit(&self.path()?, s, self.stands_alone(), r, scanned))
    }

    /// The bare film read at `x`, `y`, fractions of the photo shown from its top left, as a pick reads it: the disc,
    /// where it lies on the scan, the roll it would rebase and the photo's settings.
    pub(super) fn base_at(&mut self, x: f64, y: f64) -> Done<(oni_measure::pipette::Reading, Point, RollReference, PipelineSettings)> {
        let (path, s) = (self.path()?, self.settings().clone());
        let scan = self.negative()?.full();
        let at = s.placing(scan).on_scan(Point::new(x, y));
        let measurer = oni_engine::measuring::measurer().ok_or_else(|| failed(tr("The reader is not ready.")))?;
        let r = reference(&s).ok_or_else(|| failed(tr("This photo has no roll to pick a base for.")))?.clone();
        let read = measurer
            .base_reading(&path, &start(&s), at, base_radius())
            .ok_or_else(|| failed(tr("Nothing could be read there: click inside the photo, on bare film.")))?;
        Ok((read, at, r, s))
    }
}

#[uniffi::export]
impl Core {
    /// The bare film read at `x`, `y`, fractions of the photo shown from its top left, and the roll rebased on it.
    pub fn pick_base(&self, x: f64, y: f64) -> Done<Photo> {
        let _first = self.screens.viewing.opening();
        let mut st = self.lock();
        let (read, at, r, s) = st.base_at(x, y)?;
        let shared = r.spreads.is_some() && !st.stands_alone();
        self.behind.picked(oni_measure::roll::rebased(&r, read.fractions, s.mode).black);
        let path = st.path()?;
        let rebased = rebased_on(&path, &s, st.stands_alone(), r, read.fractions, &self.scanned());
        self.laid_on_roll(&mut st, |st| st.lay_roll(st.reach(rebased.id), &rebased, oni_i18n::marked("Pick the Film Base")))?;
        let place = Place::on(st.settings(), Some(at));
        st.bases.insert(path, place);
        if shared {
            // The proportions a roll shares are read over its black: its photos say them again over the one picked, and
            // their White points are read once those are laid.
            self.share_again(&st, &rebased);
        } else {
            self.read_behind();
        }
        st.photo()
    }

    /// Where the open photo shows the bare film it stands on, looked for where it was not yet, fractions of its scan from the
    /// top left; none where it shows none, so a point laid there would read another black.
    pub fn find_base(&self) -> Option<ScanPoint> {
        let _first = self.screens.viewing.opening();
        let (path, s, guessed) = {
            let st = self.lock();
            if st.place().is_some() || reference(st.settings()).is_none() {
                return st.base_shown();
            }
            (st.path().ok()?, st.settings().clone(), st.guessed())
        };
        let at = placed(&path, &s, guessed).ok()?;
        let mut st = self.lock();
        st.bases.insert(path, Place::on(&s, at));
        st.base_shown()
    }

    /// What a pick at `x`, `y` would read, fractions of the photo shown from its top left, laid nowhere: the bare film's
    /// colour, whether the disc holds film unevenly (grain, dust or the image), and its radius; none where nothing reads.
    pub fn probe_base(&self, x: f64, y: f64) -> Option<BaseProbe> {
        let _first = self.screens.viewing.opening();
        let mut st = self.lock();
        let (read, _, r, s) = st.base_at(x, y).ok()?;
        // What the photo says over the film aimed at is read while the hand stands there, so its pick finds it made.
        let black = oni_measure::roll::rebased(&r, read.fractions, s.mode).black;
        let (path, alone, fractions) = (st.path().ok()?, st.stands_alone(), read.fractions);
        self.behind.aimed(Aim { path, scanned: self.scanned(), settings: s.clone(), alone, fractions, black, since: Instant::now() });
        let negative = st.negative().ok()?;
        let (full, shown) = (negative.full(), negative.shown(&s));
        // The disc's radius is in pixels of the measuring copy, its long side the scan's at most `MEASURE_SIDE`.
        let copy = oni_measure::reader::MEASURE_SIDE.min(full.0.max(full.1));
        let radius = base_radius() / copy * full.0.max(full.1) / shown.0.max(1.0);
        Some(BaseProbe { swatch: swatch(read.fractions, &start(&s)), uneven: read.spread > oni_measure::roll::BASE_UNEVEN, radius })
    }

    /// Skip: the roll goes on with the blacks it stands on, those its frames read or, none read, its film's own.
    pub fn skip_base(&self) -> Done<Photo> {
        let mut st = self.lock();
        let r = reference(st.settings()).filter(|r| r.awaiting_base).map(|r| RollReference { awaiting_base: false, ..r.clone() });
        if let Some(r) = r {
            let r = own::read(&st.path()?, &st.settings().clone(), r, &self.scanned());
            self.laid_on_roll(&mut st, |st| st.lay_roll(Reach::Measured(r.id), &r, oni_i18n::marked("Skip the Film Base")))?;
        }
        self.read_behind();
        st.photo()
    }

    /// The open photo's whites, and its whole roll's, as `whites` says, all else kept: each colour photo on its own reading
    /// until its roll is read together (`measure_roll`). Refused where nothing could be read.
    pub fn set_whites(&self, whites: Whites) -> Done<Photo> {
        let mut st = self.lock();
        let s = st.settings().clone();
        let r = filmed(&s).ok_or_else(|| failed(tr("This photo has no film to place its whites on.")))?.clone();
        let to = on_whites(&st.path()?, &s, st.stands_alone(), whites, &self.scanned())?;
        if to != r {
            self.laid_on_roll(&mut st, |st| st.lay_carried(r.id, &to, None, oni_i18n::marked("Conversion")))?;
        }
        self.read_behind();
        st.photo()
    }

    /// Photo `index` as `set_whites` would leave it on `whites`, `side` on its long side, nothing laid; none once another
    /// photo is open. What the photo says of itself is read with the engine free, so a hand never waits on it.
    pub fn whites_picture(&self, index: u32, whites: Whites, side: u32) -> Done<Option<Picture>> {
        let on = |st: &State| st.open == Some(index as usize);
        let (path, s, alone) = {
            let st = self.lock();
            if !on(&st) {
                return Ok(None);
            }
            (st.path()?, st.settings().clone(), st.stands_alone())
        };
        let to = on_whites(&path, &s, alone, whites, &self.scanned())?;
        // Its White point is read here, kept for the picture and for the hand that picks it.
        own::moved_under(&path, oni_core::balance::carried(&to, &s));
        self.screens.viewing.yielded(PICTURE_YIELD);
        let mut st = self.lock();
        if !on(&st) {
            return Ok(None);
        }
        let laid = oni_core::balance::carried(&to, &s);
        let shown = st.balanced_on(&laid, None)?(&path, laid);
        st.developed(&shown, side).map(Some)
    }

    /// The photos of the pile whose base is answered, which `read_together` may take along: each on a reference of its own.
    pub fn readable_together(&self) -> Vec<bool> {
        let st = self.lock();
        let open = st.open;
        let alone = st.stands_alone();
        let settings = |i: usize, p: &String| if Some(i) == open { st.settings().clone() } else { kept(p) };
        st.photos.iter().enumerate().map(|(i, p)| alone && answered(&settings(i, p)).is_some()).collect()
    }

    /// The open single photo and the photos `with` read together, as the roll they were taken on: how far most of their
    /// lights reach over their bare film, and how it spreads, laid over each photo's own black, on a reference of its own.
    pub fn read_together(&self, with: Vec<u32>) -> Done<Photo> {
        let mut st = self.lock();
        let open = st.open.ok_or_else(|| failed(tr("No photo is open.")))?;
        if !st.stands_alone() {
            return Err(failed(tr("This photo stands on its roll: measure the roll instead.")));
        }
        let mut indices: Vec<usize> = with.into_iter().map(|i| i as usize).chain([open]).collect();
        indices.sort_unstable();
        indices.dedup();
        let doing = self.counter.acting(crate::Act::Measuring);
        doing.over(crate::Act::Measuring, indices.len(), Vec::new());
        let mut ones: Vec<(usize, String, RollReference, [f32; 3])> = Vec::new();
        let mut said = Vec::new();
        for i in indices {
            let Some(path) = st.photos.get(i).cloned() else { continue };
            let s = if i == open { st.settings().clone() } else { kept(&path) };
            let Some(r) = answered(&s).cloned() else { continue };
            let s = windowed(&path, &s, &self.scanned());
            if let Some(read) = lights::of(&path, &s) {
                said.extend(own::readings(&path, &s, &r, &read));
                ones.push((i, path, r, read.tails.map(|t| t[1])));
            }
            doing.one(None);
        }
        if !ones.iter().any(|o| o.0 == open) {
            return Err(failed(tr("Nothing could be read on this photo.")));
        }
        if ones.len() < 2 {
            return Err(failed(tr("Choose another photo of the same roll to read this one with.")));
        }
        let (blacks, lights): (Vec<_>, Vec<_>) = ones.iter().map(|o| (o.2.black, o.3)).unzip();
        let reach = oni_measure::span::roll_reach(&blacks, &lights).ok_or_else(|| failed(tr("Nothing could be read on this photo.")))?;
        let spreads = Some(lights::heard(&said));
        for (i, path, r, _) in ones {
            let to = oni_measure::span::placed(RollReference { lights: Some(Lights::Over(reach)), spreads, alone: false, ..r });
            if i == open {
                self.laid_on_roll(&mut st, |st| st.lay_carried(to.id, &to, None, oni_i18n::marked("Photos Read Together")))?;
            } else {
                let file = Path::new(&path);
                let laid = |loaded: &PipelineSettings| oni_core::auto::waiting(oni_core::balance::carried(&to, loaded), Modes::current());
                oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), laid).map_err(|e| failed(e.to_string()))?;
            }
        }
        self.read_behind();
        st.photo()
    }
}
