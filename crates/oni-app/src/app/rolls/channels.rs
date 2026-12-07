//! A colour negative's roll measured through the camera's matrix, measured again in the camera's own channels as one of
//! its photos opens: every frame read as a Prepare reads it, its bare film picked again where it was, the hand's moves kept.

use crate::Remeasure;
use crate::app::prepare::measure::measuring_start;
use crate::app::prepare::{base_radius, mosaic, uncropped};
use crate::app::{Ctl, with_shell};
use oni_i18n::tr;
use oni_measure::{auto_levels, key, roll};
use oni_settings::frame::RollReference;
use oni_settings::{Id, PipelineSettings, sidecar};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

thread_local! {
    /// The rolls measured again or given up on in this session: a roll whose bare film is found nowhere keeps its
    /// earlier measure, asked again at the next launch.
    static TAKEN: RefCell<HashSet<Id>> = RefCell::default();
}

/// What the thread hands back: the roll's new reference, its members and the open photo's balance read on it.
type Laid = (RollReference, Vec<String>, String, Option<oni_core::balance::Outcome>);

impl Ctl {
    /// The open photo's roll measured again off this thread when it owes the camera's own channels, once a session.
    pub(in crate::app) fn channels_owed(self: &Rc<Self>) {
        let job = {
            let mut s = self.state.borrow_mut();
            let live = s.store.settings().clone();
            let (Some(open), Some(old)) = (s.open_path().map(str::to_string), live.roll_reference.clone()) else { return };
            if !live.owes_channels() || !s.store.writable() || TAKEN.with(|t| !t.borrow_mut().insert(old.id)) {
                return;
            }
            let members: Vec<String> = s.store.measured_with(old.id).into_iter().collect();
            (open, old, live, members, base_radius(&s), s.roll_stock())
        };
        crate::timing::line(&format!("channels: a roll of {} photos measured again in the camera's own channels", job.3.len()));
        self.channels_progressed(0, job.3.len());
        std::thread::spawn(move || {
            // The window waits on this answer: a frame whose reading panics still lifts the sheet, the roll unchanged.
            let laid = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| remeasured(job))).ok().flatten();
            with_shell(move |c| c.channels_laid(laid));
        });
    }

    /// The sheet the window waits under while the roll is measured again, with how far it has come.
    fn channels_progressed(&self, done: usize, total: usize) {
        let Some(w) = self.window() else { return };
        let sheet = w.global::<Remeasure>();
        sheet.set_count(tr!("{done} of {total}", done = done, total = total).into());
        sheet.set_fraction(if total > 0 { done as f32 / total as f32 } else { -1.0 });
        sheet.set_shown(true);
    }

    /// The new measure laid on every frame of the roll, the open photo on the balance read for it, one step.
    fn channels_laid(self: &Rc<Self>, laid: Option<Laid>) {
        if self.landing_held() {
            return self.after_disk(move |c| c.channels_laid(laid));
        }
        if let Some(w) = self.window() {
            w.global::<Remeasure>().set_shown(false);
        }
        let Some((reference, members, open, outcome)) = laid else {
            crate::timing::line("channels: the roll keeps its earlier measure, none of its frames read");
            return;
        };
        let default = self.automatic_modes().balance;
        let followed = move |p: &str, s: PipelineSettings| if p == open { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s };
        let label = tr("Measure the Roll Again");
        let count = members.len();
        let asked = if reference.awaiting_base { ", its bare film asked again" } else { "" };
        self.gesture_as(label, &members, |store| store.lay_remeasured(&reference, &members, label, followed));
        crate::timing::line(&format!("channels: the roll measured again laid on its {count} photos{asked}"));
        self.publish_film_base();
    }
}

/// The roll read again off the interface thread: each frame on its own start, the reading the camera's own channels;
/// `None` when nothing could be read. A picked bare film found on no frame is asked again.
fn remeasured((open, old, live, members, radius, stock): (String, RollReference, PipelineSettings, Vec<String>, f64, Option<String>)) -> Option<Laid> {
    let m = crate::measuring::measurer()?;
    let total = members.len();
    let mut frames = Vec::new();
    let mut starts = Vec::new();
    for (i, path) in members.iter().enumerate() {
        let before = if *path == open { Some(live.clone()) } else { sidecar::read(Path::new(path), mosaic(path)).ok().filter(|l| l.writable).map(|l| l.settings) };
        let Some(before) = before.filter(|b| b.roll_reference.as_ref().is_some_and(|r| r.id == old.id)) else { continue };
        let window = before.geometry.measure_window.unwrap_or(before.geometry.crop);
        let mut start = measuring_start(&before, before.mode, window, None, before.capture_stops, stock.as_deref());
        (start.rgb_passes, start.camera_channels) = (before.rgb_passes.clone(), true);
        let whole = uncropped(&start);
        if let Some(frame) = m.with(path, &whole, |r, copy| key::roll_measured(r, copy, path, &whole)) {
            frames.push(frame);
        }
        starts.push((path.clone(), start));
        with_shell(move |c| c.channels_progressed(i + 1, total));
    }
    let mode = live.mode;
    let combined = roll::combined(&frames, mode, None)?;
    let mut reference = RollReference { id: old.id, awaiting_base: old.awaiting_base, camera_channels: true, ..combined };
    if let Some(base) = old.base {
        // The disc the hand read, before the roll's gains moved it onto the stored base, sought through the matrix it was
        // read through, then in the camera's own channels, where a Prepare already read a roll.
        let picked = [0, 1, 2].map(|c| base[c] - auto_levels::shift(old.stops[c], mode));
        let mut sought = [false, true].into_iter().flat_map(|own| starts.iter().map(move |(path, start)| (path, start, own)));
        let found = sought.find_map(|(path, start, own)| {
            let unit = m.base_found(path, &PipelineSettings { camera_channels: own, ..start.clone() }, picked, radius)?.0;
            m.base(path, start, unit, radius)
        });
        reference = match found {
            Some(read) => roll::rebased(&reference, read, mode),
            None => RollReference { base: None, awaiting_base: true, ..reference },
        };
    }
    let based = oni_core::balance::remeasured(&old, &reference, &live);
    let outcome = crate::measuring::kept(&open, &based).or_else(|| crate::measuring::measured(&open, &based));
    Some((reference, members, open, outcome))
}
