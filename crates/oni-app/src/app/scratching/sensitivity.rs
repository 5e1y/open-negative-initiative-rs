//! The Sensitivity of Scratches: how faint a line a click may follow. The line is searched once, as faint as any, and
//! the slider alone tells whether it is shown, so it moves with no search.

use super::*;
use crate::track;

/// Where the slider rests, the middle of what a search may ask.
const REST: f32 = 0.5;

impl Scratching {
    pub(in crate::app) fn opened(kept: &Preferences) -> Scratching {
        let sensitivity = kept.value(preferences::SCRATCH_SENSITIVITY).and_then(serde_json::Value::as_f64).map_or(REST, |v| track::clamped(v as f32));
        Scratching { sensitivity, ..Scratching::default() }
    }

    /// The line the last click followed, while it lets through what the slider asks.
    pub(super) fn found(&self) -> Option<&Scratch> {
        let asked = trace::asked(self.sensitivity.into());
        self.followed.as_ref().filter(|(_, light)| *light >= asked).map(|(one, _)| one)
    }
}

impl Ctl {
    pub(super) fn wire_scratch_sensitivity(me: &Rc<Ctl>, s: &crate::Scratches) {
        let p = me.clone();
        s.on_sensitivity_press(move |_| p.scratch_sensitivity_press());
        let p = me.clone();
        s.on_sensitivity_drag(move |t, span, fine| {
            let start = p.state.borrow().scratching.sensitivity_start;
            if let Some(start) = start {
                p.scratch_sensitivity_at(track::clamped(track::asked(start, t, span, fine)));
            }
        });
        let p = me.clone();
        s.on_sensitivity_release(move || {
            if p.state.borrow_mut().scratching.sensitivity_start.take().is_some() {
                p.keep_scratch_sensitivity();
            }
        });
        let p = me.clone();
        s.on_sensitivity_scroll(move |dx, dy, span, fine| {
            let from = p.state.borrow().scratching.sensitivity;
            let Some(at) = p.slider_scrolled(from, dx, dy, span, fine, |c| c.keep_scratch_sensitivity()) else { return false };
            p.scratch_sensitivity_at(at);
            true
        });
        let p = me.clone();
        s.on_sensitivity_step(move |by| {
            // A percent a press, kept as the hand's is.
            let from = p.state.borrow().scratching.sensitivity;
            p.scratch_sensitivity_at(track::clamped(((from * 100.0).round() + by as f32) / 100.0));
            p.keep_scratch_sensitivity();
        });
    }

    /// A press holds the slider from where it stands; a double press rests it.
    fn scratch_sensitivity_press(&self) -> bool {
        let double = {
            let t = &mut self.state.borrow_mut().scratching;
            let double = t.sensitivity_pressed_at.is_some_and(|at| at.elapsed() < system::double_click());
            t.sensitivity_pressed_at = Some(Instant::now());
            t.sensitivity_start = (!double).then_some(t.sensitivity);
            double
        };
        if double {
            self.scratch_sensitivity_at(REST);
            self.keep_scratch_sensitivity();
        }
        double
    }

    fn scratch_sensitivity_at(&self, at: f32) {
        self.state.borrow_mut().scratching.sensitivity = at;
        self.publish_dedust();
    }

    fn keep_scratch_sensitivity(&self) {
        let at = f64::from(self.state.borrow().scratching.sensitivity);
        self.remember(preferences::SCRATCH_SENSITIVITY, at.into());
    }
}
