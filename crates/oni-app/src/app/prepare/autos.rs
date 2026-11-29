//! The automatic modes Settings lays once the roll is measured: each photo read for them on the Prepare's own thread,
//! counted as it goes, and laid in the Prepare's step, so one undo takes both back.

use super::*;
use oni_core::auto::{Found, Modes, Reads};
use oni_measure::key::Measurer;

/// Each frame's reading at rest kept from the roll's measure, by path, which Auto Lighting reads instead of the frame.
pub(super) type Readings = HashMap<String, oni_measure::lighting_kept::Kept>;

/// Every frame `written` read for the modes and laid on what the Prepare wrote, until Stop is pressed; Auto Lighting on
/// the `readings` the measure kept.
pub(super) fn laid_on(written: &mut Written, modes: Modes, readings: &Readings, stop: &AtomicBool, session: u64) {
    let frames = written.iter().map(|(path, _, now)| (path.clone(), now.clone())).collect();
    let found = found_on(frames, modes, Some(readings), stop, session);
    for (path, _, now) in written.iter_mut() {
        if let Some(f) = found.get(path) {
            *now = f.laid(now);
        }
    }
}

/// The modes' readings: the balance on the frame's own copy, Auto Lighting on the reading the roll's measure kept.
struct Carried<'a> {
    m: &'a Measurer,
    readings: &'a Readings,
}

impl Reads for Carried<'_> {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        Reads::balance(self.m, path, s)
    }

    fn lighting(&self, path: &str, s: &PipelineSettings) -> Option<(f32, f32)> {
        let kept = self.readings.get(path)?;
        self.m.bare(|r| oni_measure::lighting_kept::auto(r, kept, s))
    }
}

/// What the modes find on each of `frames`, read on the settings given; none with the modes off or no reader. Auto
/// Lighting reads the `readings` kept where there are, the frame's copy elsewhere; a frame whose copy is read has the
/// next one's decoded meanwhile, as a decode costs about what a reading does.
pub(super) fn found_on(frames: Vec<(String, PipelineSettings)>, modes: Modes, readings: Option<&Readings>, stop: &AtomicBool, session: u64) -> HashMap<String, Found> {
    let mut out = HashMap::new();
    let Some(m) = crate::measuring::measurer().filter(|_| modes.any() && !frames.is_empty()) else { return out };
    let carried = readings.map(|readings| Carried { m, readings });
    let reads: &dyn Reads = match &carried {
        Some(c) => c,
        None => m,
    };
    let copies = modes.balance.is_some() || readings.is_none();
    let (total, started) = (frames.len(), Instant::now());
    with_shell(move |c| c.autos_progressed(session, 0, total));
    std::thread::scope(|scope| {
        for (i, (path, s)) in frames.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let ahead = frames.get(i + 1).filter(|_| copies).map(|(next, s)| scope.spawn(move || m.prepare(next, s)));
            out.insert(path.clone(), Found::read(path, s, modes, reads));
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
