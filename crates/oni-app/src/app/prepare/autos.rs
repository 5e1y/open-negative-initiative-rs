//! The automatic modes Settings lays once the roll is measured: each photo read for them on the Prepare's own thread,
//! counted as it goes, and laid in the Prepare's step, so one undo takes both back.

use super::*;
use oni_core::auto::{Found, Modes};

/// Every frame `written` read for the modes and laid on what the Prepare wrote, until Stop is pressed.
pub(super) fn laid_on(written: &mut Written, modes: Modes, stop: &AtomicBool, session: u64) {
    let found = found_on(written.iter().map(|(path, _, now)| (path.clone(), now.clone())).collect(), modes, stop, session);
    for (path, _, now) in written.iter_mut() {
        if let Some(f) = found.get(path) {
            *now = f.laid(now);
        }
    }
}

/// What the modes find on each of `frames`, read on the settings given; none with the modes off or no reader. The next
/// frame's measuring copy is decoded while this one is read, as a decode costs about what a reading does.
pub(super) fn found_on(frames: Vec<(String, PipelineSettings)>, modes: Modes, stop: &AtomicBool, session: u64) -> HashMap<String, Found> {
    let mut out = HashMap::new();
    let Some(m) = crate::measuring::measurer().filter(|_| modes.any() && !frames.is_empty()) else { return out };
    let (total, started) = (frames.len(), Instant::now());
    with_shell(move |c| c.autos_progressed(session, 0, total));
    std::thread::scope(|scope| {
        for (i, (path, s)) in frames.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let ahead = frames.get(i + 1).map(|(next, s)| scope.spawn(move || m.prepare(next, s)));
            out.insert(path.clone(), Found::read(path, s, modes, m));
            if let Some(ahead) = ahead {
                let _ = ahead.join();
            }
            with_shell(move |c| c.autos_progressed(session, i + 1, total));
        }
    });
    crate::timing::line(&format!("automatic modes: {} of {total} photos read in {:.1} s", out.len(), started.elapsed().as_secs_f64()));
    out
}

impl Ctl {
    fn autos_progressed(&self, session: u64, done: usize, total: usize) {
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
