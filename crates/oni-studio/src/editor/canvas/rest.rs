//! The render thread's loop: the latest job rendered; while none waits and the hand has rested, a digital photo's full
//! scan made a band at a time, its render then asked again sharp, and the notches beside the hand's scanned ahead.

use super::behind::Latest;
use super::{Gpu, Job, Landed, Slot};
use oni_settings::PipelineSettings;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long the hand rests before the thread works ahead of it: a drag's renders come closer than this.
const REST: Duration = Duration::from_millis(150);

type Sender = futures::channel::mpsc::UnboundedSender<Result<Landed, (String, String)>>;

/// The thread's work at rest: the last job rendered, its number and when, and the settings to scan ahead.
#[derive(Default)]
pub(super) struct Rest {
    last: Option<(u64, Job, Instant)>,
    ahead: Vec<PipelineSettings>,
}

/// `now` one notch either side on each notched slider, the one moved from `before` first and the way it moved, so
/// the next notch of any lands at once; none on a photo shot on no film, whose sliders take no notch.
fn beside(before: Option<&PipelineSettings>, now: &PipelineSettings) -> Vec<PipelineSettings> {
    let mut sliders: Vec<(&oni_params::Slider, bool)> = oni_params::all().iter().filter_map(|p| p.slider()).filter(|k| k.levels(now).is_some()).map(|k| (k, false)).collect();
    if let Some(b) = before
        && let Some(i) = sliders.iter().position(|(k, _)| k.knob.get(b) != k.knob.get(now))
    {
        let (k, _) = sliders.remove(i);
        sliders.insert(0, (k, k.knob.get(now) > k.knob.get(b)));
    }
    let mut out = Vec::new();
    for (k, rising) in sliders {
        let levels = k.levels(now).unwrap_or_default();
        let at = oni_settings::effect_levels::nearest(&levels, k.knob.get(now));
        for side in if rising { [1, -1] } else { [-1, 1] } {
            if let Some(v) = at.checked_add_signed(side).and_then(|i| levels.get(i)) {
                out.push(k.knob.set(now, *v));
            }
        }
    }
    out.truncate(oni_engine::render::AHEAD);
    out
}

impl Gpu {
    /// Jobs taken one at a time, each landed on `landed`, the work at rest between them; returns once the interface is gone.
    pub(super) fn serve(&mut self, slot: &Arc<Slot>, landed: &Sender) {
        loop {
            let pending = self.engine.lock().is_ok_and(|e| e.scanning()) || !self.rest.ahead.is_empty();
            let since = self.rest.last.as_ref().map(|(.., at)| *at).filter(|_| pending);
            let taken = {
                let mut held = slot.job.lock().expect("slot");
                loop {
                    if held.is_some() {
                        break held.take();
                    }
                    match since.map(|at| REST.saturating_sub(at.elapsed())) {
                        None => held = slot.ready.wait(held).expect("slot"),
                        Some(left) if left.is_zero() => break None,
                        Some(left) => held = slot.ready.wait_timeout(held, left).expect("slot").0,
                    }
                }
            };
            let Some((seq, job)) = taken else {
                self.at_rest(slot);
                continue;
            };
            if let Some(together) = job.sheet.clone() {
                let rendered = self.render_sheet(seq, &job, &together, slot).map_err(|e| (job.path.clone(), e));
                if landed.unbounded_send(rendered).is_err() {
                    return;
                }
                (self.rest.last, self.rest.ahead) = (None, Vec::new());
                continue;
            }
            let rendered = self.render(seq, &job);
            let short = matches!(rendered, Ok((_, true)));
            if landed.unbounded_send(rendered.map(|(l, _)| l).map_err(|e| (job.path.clone(), e))).is_err() {
                return;
            }
            let before = self.rest.last.take().filter(|(_, j, _)| j.path == job.path).map(|(_, j, _)| j.settings);
            self.rest.ahead = beside(before.as_ref(), &job.settings);
            self.rest.last = Some((seq, job.clone(), Instant::now()));
            self.behind(Latest { seq, job, short }, slot);
        }
    }

    /// One band of work at rest, then the GPU let finish it, so a job taken next waits behind that band alone: the full
    /// scan under way first, its last band asking the last render again; else the next notch's scan ahead.
    fn at_rest(&mut self, slot: &Arc<Slot>) {
        let Ok(mut engine) = self.engine.lock() else { return };
        if engine.scanning() {
            let more = engine.scan_band().unwrap_or_else(|e| {
                eprintln!("oni-studio: a full scan's band: {e}");
                engine.leave_scan();
                true
            });
            drop(engine);
            let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
            let mut held = slot.job.lock().expect("slot");
            if let (false, None, Some((seq, job, _))) = (more, held.as_ref(), self.rest.last.as_ref()) {
                *held = Some((*seq, job.clone()));
            }
            return;
        }
        let open = self.open.first().filter(|(path, ..)| self.rest.last.as_ref().is_some_and(|(_, j, _)| j.path == *path));
        let (Some((.., negative)), Some(next)) = (open, self.rest.ahead.first()) else { return self.rest.ahead.clear() };
        let band = engine.preload_band(negative, next);
        drop(engine);
        if !matches!(band, Ok(Some(true))) {
            self.rest.ahead.remove(0);
        }
        let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::{ConversionMode, VirtualStock};

    fn knob(id: &str) -> &'static oni_params::Slider {
        oni_params::all().iter().find(|p| p.id == id).and_then(|p| p.slider()).expect("a slider")
    }

    #[test]
    fn the_notches_ahead_are_the_hands_way_first_then_every_notched_sliders() {
        let s = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("kodak-portra-800"));
        let halation = knob("film.halation");
        let lowered = halation.knob.set(&s, 0.10);
        let ahead = beside(Some(&s), &lowered);
        assert_eq!(ahead.len(), oni_engine::render::AHEAD);
        // Down first, then up, on the slider the hand moved.
        assert_eq!([halation.knob.get(&ahead[0]), halation.knob.get(&ahead[1])], [0.0, 0.31]);
        // Every notch ahead moves one slider alone from where the hand left the photo.
        for n in &ahead {
            let moved = oni_params::all().iter().filter_map(|p| p.slider()).filter(|k| k.knob.get(n) != k.knob.get(&lowered)).count();
            assert_eq!(moved, 1);
        }
        // Twin: a scan takes no notch, so nothing is made ahead of it.
        assert!(beside(None, &PipelineSettings::rest(ConversionMode::Negative, true)).is_empty());
    }
}
