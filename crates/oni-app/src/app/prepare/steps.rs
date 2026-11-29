//! The steps: walking them, picking frames, the window, and the draft each saves.

use super::*;

impl Ctl {
    // MARK: - The steps

    /// A step of the bar or Back: the film step is the gallery's sidebar, the window the step on screen.
    pub(in crate::app) fn step_to(self: &Rc<Self>, step: Step) {
        let (shown, staged) = {
            let r = &mut self.state.borrow_mut().prepare;
            if r.progress.is_some() || step.skipped(r.film) {
                return;
            }
            r.going_on |= step == Step::Window && r.staged;
            (r.shown, r.staged)
        };
        match step {
            Step::Film if shown => self.back_to_film(),
            Step::Window if staged => self.go_on(),
            _ => {}
        }
    }

    pub(in crate::app) fn roll_advance(self: &Rc<Self>) {
        let (step, film) = {
            let r = &self.state.borrow().prepare;
            (r.step, r.film)
        };
        if walk_ends(step, film) {
            return self.measure_roll();
        }
        self.step_to(neighbour(step, 1, film));
    }

    /// `onCancel`: Stop while measuring, else the roll left.
    pub(in crate::app) fn roll_cancel(self: &Rc<Self>) {
        let measuring = {
            let r = &self.state.borrow().prepare;
            if r.progress.is_some() {
                r.stop.store(true, Ordering::Relaxed);
            }
            r.progress.is_some()
        };
        if !measuring {
            self.leave_roll();
        }
    }

    /// Escape and, on the window step, the arrows; any other key goes on to the menus.
    pub(in crate::app) fn prepare_key(self: &Rc<Self>, text: &str, command: bool, shift: bool, bare: bool) -> bool {
        if text == "\u{1b}" {
            self.roll_cancel();
            return true;
        }
        let (step, measuring) = {
            let r = &self.state.borrow().prepare;
            (r.step, r.progress.is_some())
        };
        if step != Step::Window || measuring || command || !(bare || shift) {
            return false;
        }
        match text {
            "\u{F702}" => self.walk_window(-1),
            "\u{F703}" => self.walk_window(1),
            _ => return false,
        }
        true
    }

    pub(in crate::app) fn walk_window(self: &Rc<Self>, by: i32) {
        {
            let r = &mut self.state.borrow_mut().prepare;
            let last = measured(&r.frames).len().saturating_sub(1) as i32;
            r.at = (r.at as i32 + by).clamp(0, last.max(0)) as usize;
        }
        self.publish_prepare();
    }

    /// A row of the library column clicked while the window step is on screen: the roll keeps the window, a frame
    /// it measures shown under the window; any other row answers nothing until the roll is left.
    pub(in crate::app) fn row_in_roll(self: &Rc<Self>, photo: Option<&str>) -> bool {
        {
            let r = &mut self.state.borrow_mut().prepare;
            if !r.shown {
                return false;
            }
            let at = photo.filter(|_| r.progress.is_none()).and_then(|p| measured(&r.frames).iter().position(|f| f.path == p));
            let Some(at) = at else { return true };
            r.at = at;
        }
        self.publish_prepare();
        true
    }

    pub(in crate::app) fn roll_mask_chosen(self: &Rc<Self>, i: Option<usize>) {
        {
            let mut s = self.state.borrow_mut();
            let options = crate::app::roll_tab::mask_options(&s.prepare.flat, &s.masks);
            let Some((line, _)) = i.and_then(|i| options.get(i)).cloned() else { return };
            s.prepare.flat = crate::app::roll_tab::chose(&s.prepare.flat, line);
        }
        self.publish_prepare();
    }
}
