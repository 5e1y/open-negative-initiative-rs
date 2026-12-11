//! One gesture on the disk at a time: a move, a rename or a rewrite of many photos runs off the interface thread, and
//! another waits for it, said so, as it would act on paths the first one moves.

use crate::studio::Studio;
use oni_i18n::tr;

impl Studio {
    /// The gesture on the disk under way: a move or a rename, a reading whose writes follow, the roll's rewrites,
    /// Prepare or an export; the edit under way recorded first.
    pub fn disk_gesture(&mut self) -> Option<String> {
        self.store.settle_under_way();
        let writing = self.editor.reading.is_some() || self.store.deferring();
        self.disk_busy
            .clone()
            .or_else(|| writing.then(|| tr("Writing…").to_string()))
            .or_else(|| self.prepare.progress.is_some().then(|| tr("Prepare the Roll").to_string()))
            .or_else(|| self.export.running.is_some().then(|| tr("Export").to_string()))
    }

    /// Whether a gesture on the disk runs, said so for the hand asking another.
    pub fn busy_said(&mut self) -> bool {
        let Some(running) = self.disk_gesture() else { return false };
        self.notice = Some(oni_i18n::tr!("“{gesture}” is still under way: try again once it is done.", gesture = running));
        true
    }

    /// Whether a gesture's photos are being written, said so for a photo asked meanwhile: opened before the writes reach
    /// it, it would show and keep what they replace.
    pub fn writes_said(&mut self) -> bool {
        self.store.deferring() && self.busy_said()
    }
}
