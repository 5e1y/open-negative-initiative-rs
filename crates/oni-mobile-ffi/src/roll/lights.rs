//! A roll's lights: each photo's own, read in its own window, and the whole roll's combined from them.

use super::*;
use oni_measure::roll::Measured;
use oni_settings::frame::Geometry;
use std::sync::MutexGuard;
use std::sync::atomic::Ordering;

/// What the photo at `path` gives its roll on its settings `s`, read in its window.
pub(crate) fn of(path: &str, s: &PipelineSettings) -> Option<Measured> {
    oni_engine::prepare::lights::of(path, &start(s))
}

/// A photo's high tails, each channel's (`oni_measure::key::high_tails`).
pub(super) fn tails(path: &str, s: &PipelineSettings) -> Option<[f32; 3]> {
    of(path, s).map(|m| m.tails.map(|t| t[1]))
}

/// How the film spreads as the photos whose readings `said` holds find it together.
pub(super) fn heard(said: &[oni_spreads::Readings]) -> oni_settings::frame::Spreads {
    oni_engine::prepare::spreads::heard(&oni_spreads::over_roll(said))
}

fn left() -> crate::OniError {
    failed(tr("Another roll was opened while this one was prepared."))
}

#[uniffi::export]
impl Core {
    /// The open photo's roll read together, each photo in its own window and none read twice, its whites then as `whites`
    /// says and its photos linked: the base and every edit stay, one step. `progress` counts the photos, `stop` leaves the roll as it was.
    pub fn measure_roll(&self, whites: Whites) -> Done<Photo> {
        let counter = &self.counter;
        self.roll_measured(whites, || {
            counter.reading();
            counter.done.fetch_add(1, Ordering::Relaxed);
        })
    }
}

impl Core {
    /// `measure_roll`, each photo read told to `landed`, the state free.
    pub(super) fn roll_measured(&self, whites: Whites, landed: impl Fn()) -> Done<Photo> {
        let _preparing = self.preparing()?;
        let st = self.lock();
        let (path, s) = (st.path()?, st.settings().clone());
        let r = filmed(&s).filter(|_| !st.stands_alone()).ok_or_else(|| failed(tr("This roll was never prepared.")))?;
        let (counter, colour) = (&self.counter, s.mode == ConversionMode::Negative);
        let doing = counter.acting(crate::Act::Measuring);
        let begun = |total| {
            counter.begin(total);
            doing.over(crate::Act::Measuring, total, Vec::new());
        };
        let landed = || {
            landed();
            doing.one(None);
        };
        let going = || !counter.stop.load(Ordering::Relaxed);
        let (mut st, mut read, mut black) = self.roll_read(st, &s, r, colour, (begun, landed), going)?;
        doing.at(crate::Act::Converting);
        let (to, live) = loop {
            let live = st.settings().clone();
            // The base may have been picked while the roll was read, or a photo left on another reference opened: the lights
            // are laid on the roll's reference as it stands now, the photo keeping what it read of itself.
            let here = filmed(&live).filter(|_| live.mode == s.mode).ok_or_else(left)?;
            let on = if here.id == r.id { here.clone() } else { RollReference { own: here.own, ..filmed(&kept(&path)).ok_or_else(left)?.clone() } };
            let to = oni_measure::roll::measured_on(&RollReference { alone: false, spreads: read.spreads, ..on.clone() }, &read, whites.into(), live.mode);
            if !colour || black == to.black {
                break (to, live);
            }
            (st, read, black) = self.roll_read(st, &live, &on, colour, (|_| (), || ()), going)?;
        };
        let to = own::read(&st.path()?, &live, to, &self.scanned());
        self.laid_on_roll(&mut st, |st| st.lay_carried(to.id, &to, None, oni_i18n::marked("Conversion")))?;
        // A measure that moved the black has each photo read itself over it.
        self.read_behind();
        st.photo()
    }

    /// The open photo's roll read for the reference `on`, that photo on `s`, the state free meanwhile, with the black `on`
    /// then stands on, over which `spreads` asks how the film spreads; `begun` hears how many are read, `landed` each one.
    pub(crate) fn roll_read<'a>(
        &'a self,
        mut st: MutexGuard<'a, State>,
        s: &PipelineSettings,
        on: &RollReference,
        spreads: bool,
        (begun, landed): (impl FnOnce(usize), impl Fn()),
        going: impl Fn() -> bool,
    ) -> Done<(MutexGuard<'a, State>, RollReference, [f32; 3])> {
        let (folder, open, flat) = (st.folder.clone(), st.path()?, self.flat_field(&st));
        st.store.flush();
        let photos: Vec<String> = st.photos.iter().enumerate().filter(|(i, _)| Some(*i) != flat).map(|(_, p)| p.clone()).collect();
        drop(st);
        begun(photos.len());
        // A roll left, or a hand's stop, reads no more of its photos.
        let goes = || match (self.lock().folder == folder, going()) {
            (false, _) => Err(left()),
            (_, false) => Err(failed(tr("Prepare the Roll was stopped."))),
            _ => Ok(()),
        };
        let mut read: Vec<(String, PipelineSettings, Measured)> = Vec::new();
        let mut said = Vec::new();
        // Every picture of the roll is found before one is read: together they say where each one's window stands.
        let scanned = self.scanned();
        scanned.windows(&photos.iter().map(|p| (p.clone(), Geometry::default())).collect::<Vec<_>>());
        for path in photos {
            goes()?;
            let own = windowed(&path, &if path == open { s.clone() } else { kept(&path) }, &scanned);
            // A base picked is the black whatever the lights say: read with them, the photo is opened once.
            if reference(&own).is_some_and(|_| own.mode == s.mode)
                && let Some((one, readings)) = together::said(&path, &own, on, spreads)
            {
                said.extend(readings);
                read.push((path, own, one));
            }
            landed();
        }
        goes()?;
        let lights: Vec<Measured> = read.iter().map(|(.., m)| m.clone()).collect();
        let found = oni_measure::roll::combined(&lights, s.mode, None).ok_or_else(|| failed(tr("Nothing could be read on this photo.")))?;
        let stands = oni_measure::roll::measured_on(on, &found, on.whites, s.mode);
        if spreads && on.base.is_none() {
            for (path, own, one) in &read {
                goes()?;
                said.extend(own::readings(path, own, &stands, one));
            }
        }
        let found = RollReference { spreads: spreads.then(|| heard(&said)), ..found };
        let st = self.lock();
        if st.folder != folder {
            return Err(left());
        }
        Ok((st, found, stands.black))
    }
}
