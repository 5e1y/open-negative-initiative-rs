//! A digital roll: no film to measure, every photo of the roll made digital as one step, each on its
//! film's own reference.

use super::*;
use crate::app::gestures::Aloft;

impl Ctl {
    /// A roll prepared as Digital: every photo written digital on the roll's base film at once, none decoded nor read, each
    /// one's automatic modes read as it opens; laid once every draft write queued before it is done.
    pub(super) fn prepare_digital(self: &Rc<Self>) {
        if self.busy_said(tr("Prepare the Roll")) {
            return;
        }
        let (session, base, paths, aloft) = {
            let mut s = self.state.borrow_mut();
            let r = &mut s.prepare;
            if r.sources.is_empty() || r.progress.is_some() {
                return;
            }
            r.progress = Some((0, r.sources.len()));
            let (session, base) = (r.session, digital_base(r.stock.as_deref()));
            let paths: Vec<String> = r.sources.iter().map(|f| f.path.clone()).collect();
            (session, base, paths, s.org.after_disk.take_off())
        };
        let laps = crate::timing::Laps::new(format!("prepare landing, digital, {} photos", paths.len()));
        self.state.borrow().prepare.post(Box::new(move || with_shell(move |c| c.land_digital(aloft, session, base, paths, laps))));
        self.publish_prepare();
        self.publish_bar();
    }

    /// Every file of the roll as it came, where it lies, made digital on the roll's `base` film where it chose none, the
    /// passes a grouping only proposed each on its own, its sidecars written off this thread; then the roll landed as a
    /// measure lands.
    fn land_digital(self: &Rc<Self>, aloft: Aloft, session: u64, base: oni_settings::VirtualStock, paths: Vec<String>, mut laps: crate::timing::Laps) {
        let paths = self.moved_since(aloft).paths(paths);
        if self.landing_held() {
            return self.after_disk(move |c| c.land_digital(aloft, session, base, paths, laps));
        }
        self.touched_down(aloft);
        laps.lap("the drafts queued before it written");
        if self.state.borrow().prepare.session != session {
            return;
        }
        let lay = paths.clone();
        self.land_off(session, paths.clone(), laps, |_| {}, move |store| store.make_digital(&lay, base), move |c, _, failure, reread, laps| {
            if c.prepare_ended(session).is_none() {
                return c.landed_with(&paths, reread);
            }
            c.land_prepared(&paths, (&paths, reread), paths.clone(), failure, |_| {}, laps);
        });
    }
}
