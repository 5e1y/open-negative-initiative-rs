//! The steps: walking them, picking frames, the window, and the draft each saves.

use super::*;

impl Ctl {
    // MARK: - The steps

    /// The gallery's PREPARE ROLL: the roll prepared as the film type its tabs hold.
    pub(in crate::app) fn prepare_staged(self: &Rc<Self>) {
        let film = self.state.borrow().prepare.film;
        self.prepare_as(film);
    }

    /// The roll set to `film`, its stock kept where that film takes it, else the film's generic one written on the roll in
    /// its place, its card showing it; then the roll prepared.
    pub(in crate::app) fn prepare_as(self: &Rc<Self>, film: ConversionMode) {
        let stock = {
            let r = &mut self.state.borrow_mut().prepare;
            r.set_film(film);
            r.fell_back = None;
            r.stock.clone()
        };
        if let Some(stock) = stock.filter(|s| prepared_on(s, film) != s) {
            let generic = prepared_on(&stock, film).to_string();
            {
                let r = &mut self.state.borrow_mut().prepare;
                r.stock = Some(generic.clone());
                r.fell_back = Some((stock, generic.clone(), film));
            }
            self.set_roll_stock(&generic);
        }
        self.prepare_roll();
    }

    /// Once the roll lands in the editor, a stock its type did not take told with the one laid instead, the notice's key
    /// opening the Roll tab on the blocks naming the roll's type and stock.
    pub(super) fn tell_fell_back(&self) {
        let Some((from, to, film)) = self.state.borrow_mut().prepare.fell_back.take() else { return };
        let name = |id: &str| oni_i18n::named(oni_settings::film::film_stock(Some(id)).map_or(id, |k| crate::stocks::shown_name(&k)));
        let (from, to) = (name(&from), name(&to));
        let said = match film {
            ConversionMode::Negative => oni_i18n::tr!("{from} isn't a colour negative: the roll uses {to}.", from = from, to = to),
            ConversionMode::Positive => oni_i18n::tr!("{from} isn't a slide film: the roll uses {to}.", from = from, to = to),
            ConversionMode::Monochrome => oni_i18n::tr!("{from} isn't a black and white film: the roll uses {to}.", from = from, to = to),
            ConversionMode::Digital => oni_i18n::tr!("{from} has no film for digital photos: the roll uses {to}.", from = from, to = to),
        };
        self.told(tr("Film Stock"), &said);
        self.state.borrow_mut().org.told_opens = Some(crate::app::gestures::Opens::RollSettings);
        if let Some(w) = self.window() {
            w.global::<crate::Told>().set_action(tr("Open Roll Settings").into());
        }
    }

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
