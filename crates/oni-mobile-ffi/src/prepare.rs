//! Prepare the Roll: every frame measured with the state free, then the roll written from what was read.

use crate::exports::Record;
use crate::roll::{Film, Whites, Window, kept};
use crate::{Act, Core, Done, failed};
use oni_core::auto::Modes;
use oni_engine::prepare::{bare_film, roll_measure};
use oni_i18n::tr;
use oni_library::history::Marker;
use oni_settings::cg::Rect;
use oni_settings::frame::FlatField;
use oni_settings::ConversionMode;
use std::sync::atomic::Ordering;

/// Why Prepare wrote no roll: nothing could be measured (no frame read, or the window holds nothing to balance), or
/// the roll could not be written; `reason` in the words the screen may show.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PrepareFailure {
    pub kind: PrepareFault,
    pub reason: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareFault {
    Unmeasured,
    Unwritten,
}

#[uniffi::export]
impl Core {
    /// Why the last Prepare wrote no roll; none once it wrote one, or when the hand stopped it.
    pub fn prepare_failure(&self) -> Option<PrepareFailure> {
        self.prepare_failure
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// PREPARE ROLL: every photo but the flat-field measured on `film` and `stock` inside `window`, then written as one
    /// roll; the number of photos written. Blocks until done: `progress` counts it, `stop` ends it.
    pub fn prepare(&self, film: Film, stock: String, window: Window) -> Done<u32> {
        self.prepared(film.mode(), stock, Some(window))
    }

    /// A colour negative roll prepared with no frame read: every photo but the flat-field written on the generic colour
    /// negative and `stock`, each waiting on its base's pick and then read for itself; the number of photos written.
    pub fn prepare_generic(&self, stock: String) -> Done<u32> {
        self.prepared(ConversionMode::Negative, stock, None)
    }
}

impl Core {
    /// The roll measured inside `window`, or laid with no frame read where none is given, then written on `film` and `stock`.
    fn prepared(&self, film: ConversionMode, stock: String, window: Option<Window>) -> Done<u32> {
        let _preparing = self.preparing()?;
        // The roll is measured with the state free, so the screen's calls answer meanwhile; it is written under it.
        let (folder, flat, frames, photos) = {
            let mut st = self.lock();
            let folder = st
                .folder
                .clone()
                .ok_or_else(|| failed(tr("No roll is open.")))?;
            let flat = st.flat.clone();
            let frames: Vec<String> = st
                .photos
                .iter()
                .enumerate()
                .filter(|(i, _)| flat.as_ref().is_none_or(|(f, _)| *f != Some(*i)))
                .map(|(_, p)| p.clone())
                .collect();
            st.store.flush();
            st.store.close();
            st.open = None;
            (folder, flat, frames, st.photos.clone())
        };
        let failing = |kind, reason: String| {
            *self
                .prepare_failure
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(PrepareFailure {
                kind,
                reason: reason.clone(),
            });
            failed(reason)
        };
        *self
            .prepare_failure
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        self.counter.begin(frames.len());
        let area = crate::window::area;
        let whole = Rect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
        let measured = window.is_some();
        let asked = roll_measure::Asked {
            frames: frames.clone(),
            film,
            window: window.as_ref().map_or(whole, area),
            // None named takes off the one the photos stood on: the step shows that none is laid.
            mask: Some(flat.map_or_else(FlatField::default, |(_, f)| f)),
            stock: Some(stock.clone()),
            modes: Modes::current(),
            open: None,
            whites: if measured { oni_settings::frame::Whites::Extremes } else { Whites::at_first(film) },
        };
        let counter = &self.counter;
        let doing = counter.acting(if measured { Act::Measuring } else { Act::Black });
        let ended = if !measured {
            let ended = roll_measure::generic(asked);
            counter.done.fetch_add(frames.len() as u32, Ordering::Relaxed);
            ended
        } else {
            roll_measure::measure_until(
            asked,
            &counter.stop,
            &counter.commit,
            &|_| counter.reading(),
            |landed| {
                if let Some(photo) = photos.iter().position(|p| p == landed.path) {
                    let voted = match landed.roll {
                        roll_measure::SoFar::Frames(_, voted)
                        | roll_measure::SoFar::Slides(_, voted) => voted,
                    };
                    let negative = landed.tile.and_then(crate::shown);
                    counter
                        .measured
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(crate::Measured {
                            photo: photo as u32,
                            negative,
                            voted,
                        });
                }
                counter.done.fetch_add(1, Ordering::Relaxed);
            },
            &|_, _| {},
        )
        };
        let Some(mut written) = ended.written.filter(|w| !w.is_empty()) else {
            if ended.stopped {
                return Err(failed(tr("Prepare the Roll was stopped.")));
            }
            let said = tr(
                "No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.",
            );
            return Err(failing(PrepareFault::Unmeasured, said.to_string()));
        };
        // Its black read on its own bare film before it is written; not sure, the roll waits on the hand's pick, shown where.
        let sampled: Vec<_> = bare_film::sample(&written).map(|(p, _, s)| (p.clone(), s.clone())).collect();
        let at = |path: &str| photos.iter().position(|p| p == path).map(|i| i as u32);
        doing.over(Act::Black, sampled.len(), sampled.iter().filter_map(|(p, _)| at(p)).collect());
        let found = crate::roll::found(&sampled, |path| doing.one(at(path))).ok().flatten();
        // Asked for while its black was looked for, a stop still finds the roll as it was.
        if counter.stop.load(Ordering::Relaxed) {
            return Err(failed(tr("Prepare the Roll was stopped.")));
        }
        if let Some(reference) = found.as_ref().and_then(|f| f.laid.as_ref()) {
            for (_, _, s) in &mut written {
                *s = oni_core::auto::waiting(oni_core::balance::carried(reference, s), Modes::current());
            }
        }
        doing.at(Act::Writing);
        let mut st = self.lock();
        // A roll opened while this one was measured keeps its own sidecars: nothing measured here lands on it.
        if st.folder.as_ref() != Some(&folder) {
            return Err(failed(tr(
                "Another roll was opened while this one was prepared.",
            )));
        }
        let roll = folder.clone();
        let folder = folder.to_string_lossy().into_owned();
        let before = oni_library::folders::roll(&folder);
        let mut after = before.clone().unwrap_or_else(|| oni_settings::Film::new(&oni_library::paths::name(&folder)));
        after.stock = Some(stock);
        let marker = Marker { folder, before, after: Some(after) };
        let count = st
            .store
            .land_roll(&written, Some(marker), None)
            .map_err(|_| {
                failing(
                    PrepareFault::Unwritten,
                    tr("The roll could not be written.").to_string(),
                )
            });
        let flushed = st.store.flush();
        st.negatives.clear();
        self.screens.release();
        // Prepare counts only once its frames read back prepared: a write the disk refused is said, never passed over.
        let refused = st.store.failure.take().or(flushed);
        let unread = written
            .iter()
            .filter(|(p, _, _)| !oni_engine::prepare::prepared(p))
            .count();
        if unread > 0 {
            let why = refused.unwrap_or_else(|| "no sidecar reached the disk".into());
            return Err(failing(
                PrepareFault::Unwritten,
                format!(
                    "{} {unread}/{}: {why}",
                    tr("The roll could not be written."),
                    written.len()
                ),
            ));
        }
        // What was known of the roll's bare film was the base it stood on before.
        for path in &photos {
            st.bases.remove(path);
        }
        st.guessed.remove(&roll);
        if let Some(found) = found {
            if found.laid.is_none() {
                st.guessed.insert(roll.clone(), found.shown.tone);
            }
            let s = kept(&found.shown.path);
            st.bases.insert(found.shown.path, crate::roll::Place::on(&s, Some(found.shown.at)));
        }
        // What was read ahead read the roll as it stood before.
        self.screens.read_ahead(crate::screen::Ahead { open: None, others: self.named(st.photos.iter()), scanned: self.scanned() });
        // Each frame's look as Prepare wrote it, which the strip's edited mark reads against.
        Record::update(&self.support, &roll, |record| {
            record.prepared(written.iter().map(|(p, _, _)| (p.clone(), kept(p))));
            true
        });
        drop(st);
        self.read_behind();
        count.map(|c| c as u32)
    }
}

impl Core {
    /// The counter taken for a step that reads a roll, until dropped: an export counts its frames on the same one, so
    /// either waits for the other's end.
    pub(crate) fn preparing(&self) -> Done<Preparing<'_>> {
        let _taking = self.counter.taking.lock().unwrap_or_else(|e| e.into_inner());
        if self.counter.exporting.load(Ordering::Acquire) {
            return Err(failed(tr("An export is running.")));
        }
        if self.counter.preparing.swap(true, Ordering::AcqRel) {
            return Err(failed(tr("Prepare the Roll is already running.")));
        }
        Ok(Preparing(&self.counter))
    }
}

/// A Prepare under way: however it ends, a panic included, the counter stops saying it runs.
pub(crate) struct Preparing<'a>(&'a crate::Counter);

impl Drop for Preparing<'_> {
    fn drop(&mut self) {
        self.0.running.store(false, Ordering::Relaxed);
        self.0.preparing.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Prepare however it ends, a refusal or a panic, leaves the counter free: memory is handed back and a next one runs.
    #[test]
    fn a_prepare_ended_any_way_no_longer_runs() {
        let counter = crate::Counter::default();
        counter.begin(3);
        counter.preparing.store(true, Ordering::Release);
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _preparing = Preparing(&counter);
            // Twin: while it runs the counter says so.
            assert!(
                counter.running.load(Ordering::Relaxed)
                    && counter.preparing.load(Ordering::Acquire)
            );
            panic!("a frame refused");
        }));
        assert!(ended.is_err());
        assert!(
            !counter.running.load(Ordering::Relaxed) && !counter.preparing.load(Ordering::Acquire)
        );
    }
}
