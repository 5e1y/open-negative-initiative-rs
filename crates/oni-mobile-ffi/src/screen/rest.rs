//! The render thread's work while no frame is asked: a digital photo's full scan, its frame then laid again sharp, and
//! the films beside its own scanned ahead, so the next one tried lands at once.

use super::*;

/// How long the hand rests before films are scanned ahead of it: a drag's frames come closer than this.
const REST: Duration = Duration::from_millis(150);

/// The films scanned ahead on each side of the photo's own, about 20 MB each on the GPU.
const BESIDE: usize = 2;

/// What is left to do behind the last frame laid.
#[derive(Default)]
pub(super) struct Rest {
    /// Whether the row of films to try stands on the screen.
    pub(super) tries: Arc<AtomicBool>,
    /// Whether a picture last rendered stood on its preview's scan, its full one still to make.
    pub(super) provisional: bool,
    /// The last frame's job, and since when none was asked.
    pub(super) last: Option<(Job, Instant)>,
    /// The open photo on each film beside its own, the nearest first.
    pub(super) films: Vec<PipelineSettings>,
}

/// `s` on the films beside its own in the row's order, the next then the one before, twice; none on a scan.
fn beside(s: &PipelineSettings) -> Vec<PipelineSettings> {
    let row: Vec<String> = crate::roll::stocks_of(crate::roll::Film::Digital).into_iter().flat_map(|b| b.stocks).map(|k| k.key).collect();
    let Some(at) = crate::roll::stock_of(s).filter(|_| s.mode.is_digital()).and_then(|on| row.iter().position(|k| *k == on)) else {
        return Vec::new();
    };
    let near = (1..=BESIDE).flat_map(|n| [Some(at + n), at.checked_sub(n)]).flatten();
    near.filter_map(|i| row.get(i)).map(|k| s.picking(oni_engine::prepare::digital_base(Some(k)))).collect()
}

impl Painter {
    /// `job`'s frame is laid: what may follow it once the hand rests.
    pub(super) fn rests(&mut self, job: &Job) {
        let tried = self.rest.tries.load(Ordering::Acquire) && !job.coarse && !job.edit;
        self.rest.films = if tried { beside(&job.settings) } else { Vec::new() };
        self.rest.last = Some((job.clone(), Instant::now()));
    }

    /// The next frame to paint, the work at rest going on a band at a time until one is asked.
    pub(super) fn awaited(&mut self) -> Job {
        loop {
            // Off the screen the app takes nothing from the GPU: the frame asked as it comes back wakes this.
            let seen = self.canvas.lock().unwrap_or_else(PoisonError::into_inner).is_some();
            let since = self.rest.last.as_ref().map_or(Duration::ZERO, |(_, at)| at.elapsed());
            let patience = match self.rest.provisional {
                _ if !seen => None,
                true => Some(Duration::ZERO),
                false => (!self.rest.films.is_empty()).then(|| REST.saturating_sub(since)),
            };
            if let Taken::Value(job) = self.asked.take(patience) {
                return job;
            }
            // A panic ends its band, not the screen: this thread is the only one that paints.
            let band = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.at_rest()));
            match band {
                Ok(Some(job)) if !self.asked.waiting() => return job,
                Ok(_) => {}
                Err(_) => self.rest.films.clear(),
            }
        }
    }

    /// One band of the work at rest, then the GPU let finish it, so a frame asked meanwhile waits behind it alone. The
    /// job to lay again once its full scan is made; a finger still down asks its own when it lifts.
    pub(super) fn at_rest(&mut self) -> Option<Job> {
        if self.rest.provisional {
            let more = self.engine.lock().and_then(|mut e| e.scan_band().inspect_err(|_| e.leave_scan()));
            self.rest.provisional = more == Ok(true);
            // Made, or let go by another render of the engine's: the frame asked again reads it, or starts it anew.
            if more == Ok(false) {
                return self.rest.last.as_ref().map(|(j, _)| j).filter(|j| !j.coarse && !j.edit).map(|j| Job { edited: None, ..j.clone() });
            }
        } else if !matches!(self.film_ahead(), Ok(Some(true))) && !self.rest.films.is_empty() {
            self.rest.films.remove(0);
        }
        let _ = oni_graph::ran(&self.device, &self.queue.submit([]));
        None
    }

    /// A band of the nearest film still to scan, as `Engine::preload_band` tells it.
    fn film_ahead(&self) -> Result<Option<bool>, String> {
        let (Some((job, _)), Some(film)) = (&self.rest.last, self.rest.films.first()) else {
            return Ok(None);
        };
        let negative = self.negatives.of(&self.engine, &job.path, Reading::of(&job.settings))?;
        self.engine.lock()?.preload_band(&negative, film)
    }
}

#[uniffi::export]
impl Core {
    /// Whether the row of a digital photo's films is on the screen: those beside the photo's own are then scanned ahead,
    /// each time the hand rests.
    pub fn films_shown(&self, shown: bool) {
        self.screens.tries.store(shown, Ordering::Release);
        if shown {
            self.screens.again(false);
        }
    }
}
