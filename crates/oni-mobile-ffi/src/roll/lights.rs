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
pub(super) fn together(said: &[oni_spreads::Readings]) -> oni_settings::frame::Spreads {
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
        let _preparing = self.preparing()?;
        let st = self.lock();
        let s = st.settings().clone();
        let r = filmed(&s).filter(|_| !st.stands_alone()).ok_or_else(|| failed(tr("This roll was never prepared.")))?;
        let id = r.id;
        let counter = &self.counter;
        let (mut st, read) = self.roll_read(st, &s, s.mode == ConversionMode::Negative, |total| counter.begin(total), || {
            counter.reading();
            counter.done.fetch_add(1, Ordering::Relaxed);
            !counter.stop.load(Ordering::Relaxed)
        })?;
        let live = st.settings().clone();
        // The base may have been picked while the roll was read: its lights are laid on the reference as it stands now.
        let on = filmed(&live).filter(|r| r.id == id).ok_or_else(left)?;
        let on = RollReference { alone: false, spreads: read.spreads, ..on.clone() };
        let to = oni_measure::roll::measured_on(&on, &read, whites.into(), live.mode);
        self.laid_on_roll(&mut st, |st| st.lay_carried(id, &to, None, oni_i18n::marked("Conversion")))?;
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

impl Core {
    /// The open photo's roll read and combined, how its film spreads too where `spreads` asks it, that photo on `s`, the
    /// state free meanwhile, then taken again on the same folder: `begun` hears how many photos are read, `landed` each one and says whether to go on.
    pub(crate) fn roll_read<'a>(
        &'a self,
        mut st: MutexGuard<'a, State>,
        s: &PipelineSettings,
        spreads: bool,
        begun: impl FnOnce(usize),
        landed: impl Fn() -> bool,
    ) -> Done<(MutexGuard<'a, State>, RollReference)> {
        let (folder, open, flat) = (st.folder.clone(), st.path()?, self.flat_field(&st));
        st.store.flush();
        let photos: Vec<String> = st.photos.iter().enumerate().filter(|(i, _)| Some(*i) != flat).map(|(_, p)| p.clone()).collect();
        drop(st);
        begun(photos.len());
        let (mut read, mut said) = (Vec::new(), Vec::new());
        // Every picture of the roll is found before one is read: together they say where each one's window stands.
        let scanned = self.scanned();
        scanned.windows(&photos.iter().map(|p| (p.clone(), Geometry::default())).collect::<Vec<_>>());
        for path in photos {
            // A roll left reads no more of its photos.
            if self.lock().folder != folder {
                return Err(left());
            }
            let own = windowed(&path, &if path == open { s.clone() } else { kept(&path) }, &scanned);
            if let Some(r) = reference(&own).filter(|_| own.mode == s.mode)
                && let Some(one) = of(&path, &own)
            {
                if spreads {
                    said.extend(own::readings(&path, &own, r, &one));
                }
                read.push(one);
            }
            if !landed() {
                return Err(failed(tr("Prepare the Roll was stopped.")));
            }
        }
        let read = oni_measure::roll::combined(&read, s.mode, None).ok_or_else(|| failed(tr("Nothing could be read on this photo.")))?;
        let read = RollReference { spreads: spreads.then(|| together(&said)), ..read };
        let st = self.lock();
        if st.folder != folder {
            return Err(left());
        }
        Ok((st, read))
    }
}
