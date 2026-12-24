//! The proportions a measured roll shares, read again over a base picked: the pick lays on the ones it had, its photos are
//! read behind the hand, and what they say lands on the roll with no step of its own.

use super::*;
use super::lights::of;
use oni_measure::roll::Measured;
use oni_settings::Id;
use oni_settings::frame::Spreads;
use std::sync::{MutexGuard, PoisonError};

/// The proportions of roll `id` over `black`, none until its photos are all read.
#[derive(Clone, Debug)]
pub(crate) struct Again {
    id: Id,
    black: [f32; 3],
    spreads: Option<Spreads>,
}

impl Again {
    fn of(&self, s: &PipelineSettings) -> bool {
        filmed(s).is_some_and(|r| r.id == self.id && r.black == self.black)
    }

    /// `s` on these proportions, its own light and every edit kept, its automatic
    /// White point to read there; none where it stands on them, or on another black.
    fn laid(&self, s: &PipelineSettings) -> Option<PipelineSettings> {
        let r = filmed(s).filter(|r| self.of(s) && r.spreads != self.spreads && self.spreads.is_some())?;
        let on = oni_settings::span::placed(RollReference { spreads: self.spreads, ..r.clone() });
        Some(oni_core::auto::waiting(oni_core::balance::carried(&on, s), Modes::current()))
    }
}

/// What the photo at `path` on `s` gives its roll, and where `spreads` asks it how its film spreads over the base `on`
/// holds, each kept once read.
pub(crate) fn said(path: &str, s: &PipelineSettings, on: &RollReference, spreads: bool) -> Option<(Measured, Option<oni_spreads::Readings>)> {
    let one = of(path, s)?;
    let readings = on.base.filter(|_| spreads).and_then(|_| own::readings(path, s, on, &one));
    Some((one, readings))
}

impl Core {
    fn again(&self) -> MutexGuard<'_, Vec<Again>> {
        self.again.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another roll opened: what the last one's photos were to say is asked no more.
    pub(crate) fn apart_again(&self) {
        self.again().clear();
    }

    /// The photos of the open roll read again over the base `on` was just picked at, one at a time behind the hand; the
    /// watcher is told once all are.
    pub(super) fn share_again(&self, st: &State, on: &RollReference) {
        let flat = self.flat_field(st);
        let photos = st.photos.iter().enumerate().filter(|(i, _)| Some(*i) != flat).map(|(_, p)| p.clone()).collect();
        let mut again = self.again();
        again.retain(|a| (a.id, a.black) != (on.id, on.black));
        again.push(Again { id: on.id, black: on.black, spreads: None });
        drop(again);
        self.behind.shared(photos, on, &self.scanned(), &self.screens);
    }

    /// The proportions known for the roll as `st` holds it laid on every photo of it that stands on others, as one an undo
    /// or a redo laid back does.
    pub(crate) fn lay_known(&self, st: &mut State) {
        let Some(known) = self.again().iter().find(|a| a.spreads.is_some() && a.of(st.settings())).cloned() else { return };
        let Ok(open) = st.path() else { return };
        st.store.flush();
        let before = st.settings().clone();
        if let Some(r) = known.laid(&before).and_then(|s| s.roll_reference) {
            st.store.lay_own_reading(&open, &r);
            if let Some(white) = own::white(&open, st.settings()) {
                st.store.lay_read_white(&open, white);
            }
            self.draw_as(st, |s| s.clone());
        }
        let live = st.settings().clone();
        let others: Vec<String> = st.photos.iter().filter(|p| **p != open).cloned().collect();
        let moved = oni_engine::across::each(&others, |p| {
            let was = kept(p);
            let next = known.laid(&was)?;
            let file = Path::new(p);
            let wrote = oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), |s| known.laid(s).unwrap_or_else(|| s.clone()));
            matches!(wrote, Ok(true)).then(|| (p.clone(), was, next))
        });
        let moved: Vec<_> = moved.into_iter().flatten().chain((live != before).then(|| (open, before, live))).collect();
        let pairs: Vec<_> = moved.iter().map(|(p, was, _)| (p.clone(), was.clone())).collect();
        self.followed(st, &pairs, |p| moved.iter().find(|(m, ..)| m == p).map(|(.., next)| next.clone()));
        self.told(st);
        self.read_behind();
    }
}

#[uniffi::export]
impl Core {
    /// What the roll's photos say together over the base last picked laid on them, no step of its own: asked once the
    /// watcher says `shared`, or by an export, which waits for the photos still to read.
    pub fn lay_shared(&self) {
        let mut st = self.lock();
        let s = st.settings().clone();
        let waits = self.again().iter().any(|a| a.spreads.is_none() && a.of(&s));
        let Some(on) = filmed(&s).filter(|_| waits && st.path().is_ok()) else { return };
        let Ok((again, read, _)) = self.roll_read(st, &s, on, true, (|_| (), || ()), || true) else { return };
        st = again;
        if let Some(a) = self.again().iter_mut().find(|a| (a.id, a.black) == (on.id, on.black)) {
            a.spreads = read.spreads;
        }
        let known = self.again().iter().find_map(|a| a.laid(st.settings()));
        if let (Some(on), Ok(path)) = (known, st.path()) {
            // The White point is read there with the engine free, so a hand never waits on it.
            drop(st);
            own::white(&path, &on);
            st = self.lock();
        }
        self.lay_known(&mut st);
    }
}
