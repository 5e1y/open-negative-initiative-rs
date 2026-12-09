//! Auto White Point as Settings lays it on a roll: each photo read off the interface thread, counted as it goes, and laid
//! in the step that wrote the roll, so one undo takes both back; the balance is read as each photo opens.

use super::*;
use oni_core::auto::Modes;

impl Ctl {
    /// The automatic modes Settings sets: the White point a step writing a roll reads, the balance each photo opens on.
    pub(in crate::app) fn automatic_modes(&self) -> Modes {
        self.state.borrow().preferences.auto_modes()
    }

    pub(super) fn autos_progressed(&self, session: u64, done: usize, total: usize) {
        {
            let r = &mut self.state.borrow_mut().prepare;
            if r.session != session {
                return;
            }
            r.laying = Some((done, total));
        }
        self.publish_prepare();
    }
}
