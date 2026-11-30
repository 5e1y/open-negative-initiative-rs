//! A digital roll: no film to measure, every photo of the roll made digital as one step, each on its
//! film's own reference.

use super::*;

impl Ctl {
    /// A roll prepared as Digital: read for the automatic modes and laid once every read and draft write queued before it
    /// is done, as those may still rewrite a frame's sidecar; Stop until then leaves every frame as it was.
    pub(super) fn prepare_digital(self: &Rc<Self>) {
        let modes = self.automatic_modes();
        let (session, paths, open, live, modes, stop) = {
            let mut s = self.state.borrow_mut();
            let open = s.open_path().map(str::to_string);
            let live = s.store.settings().clone();
            let r = &mut s.prepare;
            if r.sources.is_empty() || r.progress.is_some() {
                return;
            }
            r.stop.store(false, Ordering::Relaxed);
            r.progress = Some((0, r.sources.len()));
            (r.session, r.sources.iter().map(|f| f.path.clone()).collect::<Vec<String>>(), open, live, modes, r.stop.clone())
        };
        let base = digital_base(self.state.borrow().prepare.stock.as_deref());
        self.state.borrow().prepare.post(Box::new(move || {
            let frames = paths
                .iter()
                .filter(|_| modes.any())
                .map(|path| {
                    let before = if Some(path) == open.as_ref() {
                        live.clone()
                    } else {
                        sidecar::read(Path::new(path), mosaic(path)).map(|l| l.settings).unwrap_or_default()
                    };
                    (path.clone(), oni_core::store::roll::digital(&before, base))
                })
                .collect();
            let found = autos::read_roll(frames, modes, &stop, &|done, total| with_shell(move |c| c.autos_progressed(session, done, total)));
            with_shell(move |c| c.land_digital(session, &found, base));
        }));
        self.publish_prepare();
        self.publish_bar();
    }

    /// Every file of the roll as it came made digital with what the modes `found` on it, on the roll's `base` film where
    /// it chose none, the passes a grouping only proposed each on its own; then the roll landed as a measure lands.
    fn land_digital(self: &Rc<Self>, session: u64, found: &HashMap<String, oni_core::auto::Found>, base: oni_settings::VirtualStock) {
        let (paths, stopped) = {
            let r = &self.state.borrow().prepare;
            (r.sources.iter().map(|f| f.path.clone()).collect::<Vec<String>>(), r.stop.load(Ordering::Relaxed))
        };
        if self.prepare_ended(session).is_none() {
            return;
        }
        if stopped {
            self.publish_prepare();
            self.publish_bar();
            return;
        }
        let failure = {
            let mut s = self.state.borrow_mut();
            s.store.make_digital(&paths, found, base);
            s.store.failure.take()
        };
        self.land_prepared(&paths, &paths, paths.clone(), failure, |_| {});
    }
}
