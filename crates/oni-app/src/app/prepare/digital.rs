//! A digital roll: no film to measure, every photo of the roll made digital as one step, each on its
//! film's own reference.

use super::*;

impl Ctl {
    /// A roll prepared as Digital: every photo written digital on the roll's base film at once, none decoded nor read, each
    /// one's automatic modes read as it opens; laid once every draft write queued before it is done.
    pub(super) fn prepare_digital(self: &Rc<Self>) {
        if self.busy_said(tr("Prepare the Roll")) {
            return;
        }
        let (session, base) = {
            let mut s = self.state.borrow_mut();
            let r = &mut s.prepare;
            if r.sources.is_empty() || r.progress.is_some() {
                return;
            }
            r.progress = Some((0, r.sources.len()));
            (r.session, digital_base(r.stock.as_deref()))
        };
        let laps = crate::timing::Laps::new(format!("prepare landing, digital, {} photos", self.state.borrow().prepare.sources.len()));
        self.state.borrow().prepare.post(Box::new(move || with_shell(move |c| c.land_digital(session, base, laps))));
        self.publish_prepare();
        self.publish_bar();
    }

    /// Every file of the roll as it came made digital on the roll's `base` film where it chose none, the passes a grouping
    /// only proposed each on its own, its sidecars written off this thread; then the roll landed as a measure lands.
    fn land_digital(self: &Rc<Self>, session: u64, base: oni_settings::VirtualStock, mut laps: crate::timing::Laps) {
        if self.state.borrow().store.deferring() {
            return self.state.borrow_mut().org.after_rewrite.push(Box::new(move |c: &Rc<Ctl>| c.land_digital(session, base, laps)));
        }
        laps.lap("the drafts queued before it written");
        if self.state.borrow().prepare.session != session {
            return;
        }
        let paths: Vec<String> = self.state.borrow().prepare.sources.iter().map(|f| f.path.clone()).collect();
        let lay = paths.clone();
        self.land_off(session, paths.clone(), laps, move |store| store.make_digital(&lay, base), move |c, _, failure, reread, laps| {
            if c.prepare_ended(session).is_none() {
                return c.landed_with(&paths, reread);
            }
            c.land_prepared(&paths, (&paths, reread), paths.clone(), failure, |_| {}, laps);
        });
    }
}
