//! A slide roll: one measuring window for the roll, its gains at rest on the decode's white, never a roll reference
//! (owner's call); its windows from the densest its scan still resolves to the backlight.

use super::*;
use super::trace::{BINS, Drawn};
use oni_settings::blocks::Gains;

/// The share of a slide roll's pixels under its black: the densest its scan still resolves, under it the sensor's noise.
const RESOLVED: f32 = 0.02;

/// A slide roll's screen so far: its slides' readings summed on the window's axis, a positive's.
#[derive(Default)]
pub(in crate::app) struct SlideRoll {
    sum: Vec<[f32; 3]>,
    slides: usize,
}

impl SlideRoll {
    pub fn add(&mut self, counts: &[[f32; 3]]) {
        if self.sum.is_empty() {
            self.sum = vec![[0.0; 3]; BINS];
        }
        let last = counts.len().saturating_sub(1).max(1) as f32;
        for (i, b) in counts.iter().enumerate() {
            let at = ((i as f32 / last * BINS as f32) as usize).min(BINS - 1);
            (0..3).for_each(|c| self.sum[at][c] += b[c]);
        }
        self.slides += 1;
    }

    /// The roll's black on the window's axis: the densest each channel resolves, the least dense of the three laid on
    /// all of them, so the sensor's noise in one channel tints no shadow.
    pub fn black(&self) -> Option<f32> {
        let at = |c: usize| {
            let total: f32 = self.sum.iter().map(|b| b[c]).sum();
            let mut seen = 0.0;
            self.sum.iter().position(|b| {
                seen += b[c];
                seen >= RESOLVED * total
            })
        };
        (0..3).filter_map(at).max().map(|i| (i as f32 + 0.5) / BINS as f32)
    }

    pub fn drawn(&self) -> Option<(Drawn, usize)> {
        (self.slides > 0).then(|| (Drawn::stacked((0..3).map(|c| self.sum.iter().map(|b| b[c]).collect()).collect(), None), self.slides))
    }
}

impl Roll {
    /// The roll's film, its step brought back to the film step where that film walks no other.
    pub(super) fn set_film(&mut self, film: ConversionMode) {
        self.film = film;
        if self.step.skipped(self.film) {
            self.step = Step::Film;
        }
    }
}

impl Ctl {
    /// A slide roll: every ticked slide on the window, its gains at rest; each slide read off this thread for the roll's
    /// screen and its blank frames.
    pub(super) fn prepare_slides(self: &Rc<Self>) {
        let modes = self.automatic_modes();
        let job = {
            let mut s = self.state.borrow_mut();
            let open = s.open_path().map(str::to_string);
            let live = s.store.settings().clone();
            let screen = s.screen;
            let r = &mut s.prepare;
            let picked: Vec<Frame> = r.frames.iter().filter(|f| f.ticked).cloned().collect();
            if picked.is_empty() || r.progress.is_some() {
                return;
            }
            r.stop.store(false, Ordering::Relaxed);
            r.progress = Some((0, picked.len()));
            let (window, mask, stop, session) = (r.window, r.mask(), r.stop.clone(), r.session);
            let aloft = s.org.after_disk.take_off();
            let job: Job = Box::new(move || {
                let paths: Vec<String> = picked.iter().map(|f| f.path.clone()).collect();
                let common = CaptureExposure::common(&paths.iter().map(|p| CaptureExposure::read(Path::new(p))).collect::<Vec<_>>());
                let stops = |path: &str| match (common, CaptureExposure::read(Path::new(path))) {
                    (Some(c), Some(own)) => own.stops() - c.stops(),
                    _ => 0.0,
                };
                let m = crate::measuring::measurer();
                let film = ConversionMode::Positive;
                let side = oni_measure::tiles::roll_tile();
                let mut written: Written = Vec::new();
                let mut blank = Vec::new();
                let mut roll = SlideRoll::default();
                let mut readings = autos::Readings::new();
                for f in &picked {
                    let path = &f.path;
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let before = if Some(path) == open.as_ref() {
                        Some(live.clone())
                    } else {
                        sidecar::read(Path::new(path), mosaic(path)).ok().filter(|l| l.writable).map(|l| l.settings)
                    };
                    let mut drawn = None;
                    let mut read_one = false;
                    if let Some(before) = before {
                        let start = roll::slide(&before, window, mask.as_ref(), stops(path));
                        let seen = uncropped(&start);
                        let read = m.and_then(|m| {
                            m.with(path, &seen, |r, copy| {
                                let kept = modes.white.then(|| oni_measure::lighting_kept::kept(r, copy, &start)).flatten();
                                Some((key::slide_read(r, copy, &seen), oni_measure::tiles::tile(r, copy, &seen, side), kept))
                            })
                        });
                        if let Some((read, tile, kept)) = read {
                            if let Some(kept) = kept {
                                readings.insert(path.clone(), kept);
                            }
                            drawn = tile.as_ref().and_then(|t| Drawn::of(t, screen).zip(negative::of(t)));
                            match read {
                                Some(read) => {
                                    roll.add(&read.rgb);
                                    read_one = true;
                                }
                                None => blank.push(path.clone()),
                            }
                            written.push((path.clone(), before, start));
                        }
                    }
                    let shown = read_one.then(|| roll.drawn()).flatten();
                    let landed = trace::Landed { name: oni_library::paths::name(path), frame: drawn, roll: shown };
                    with_shell(move |c| c.measure_progressed(session, landed));
                }
                // The decode's white at rest, the base each Source Balance rests on; the windows from the roll's black to the
                // backlight there.
                for (_, _, s) in &mut written {
                    let rest = oni_measure::auto_levels::resting(film, s.density_ceiling);
                    let levels = rest.map(|w| oni_core::balance::Suggestion { black: roll.black().unwrap_or(w.black), ..w });
                    *s = oni_core::balance::levelled(&oni_core::balance::Balance { stops: [Gains::BASE; 3], levels }, s);
                    s.measured_gains = None;
                }
                if !stop.load(Ordering::Relaxed) {
                    autos::laid_on(&mut written, modes, &readings, &stop, session);
                }
                let stopped = stop.load(Ordering::Relaxed);
                let written = (!stopped).then_some(written);
                with_shell(move |c| c.land_measure(aloft, session, written, stopped, &paths, &blank));
            });
            job
        };
        self.state.borrow().prepare.post(job);
        self.trace_cleared();
        self.publish_prepare();
        self.publish_bar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_roll_walks_its_film_and_its_window() {
        let p = ConversionMode::Positive;
        assert_eq!(neighbour(Step::Film, 1, p), Step::Window, "a slide's film leads to its window");
        assert_eq!(neighbour(Step::Window, -1, p), Step::Film);
        assert!(!Step::ALL.iter().any(|s| s.skipped(p)));
        assert_ne!(Step::Window.detail(p), Step::Window.detail(ConversionMode::Negative));
        // Twin: a digital roll walks its film step alone.
        assert!(Step::Window.skipped(ConversionMode::Digital));
    }

    #[test]
    fn a_roll_turned_digital_falls_back_on_its_film_step() {
        let mut r = Roll { step: Step::Window, capture: Capture::Camera, ..Roll::default() };
        r.set_film(ConversionMode::Positive);
        assert_eq!(r.step, Step::Window, "a slide roll keeps its window step");
        // Twin: turned digital, it falls back on its film step.
        r.set_film(ConversionMode::Digital);
        assert_eq!(r.step, Step::Film);
        let mut frames = vec![Frame::new("a", ""), Frame::new("b", "")];
        frames[1].ticked = false;
        assert_eq!(measured(&frames).iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a"], "an unticked slide is not measured");
    }

    #[test]
    fn a_slide_roll_sums_its_slides_and_places_no_ends() {
        let mut roll = SlideRoll::default();
        assert!(roll.drawn().is_none(), "dark until a slide lands");
        let counts = |at: usize| (0..1024).map(|i| if i == at { [1.0; 3] } else { [0.0; 3] }).collect::<Vec<_>>();
        roll.add(&counts(100));
        roll.add(&counts(900));
        roll.add(&counts(900));
        let (d, n) = roll.drawn().unwrap();
        assert_eq!((n, d.ends), (3, None), "a slide's windows stay at rest");
        assert!(d.bins[100 * BINS / 1024][0] > 0.0 && d.bins[900 * BINS / 1024][0] == 1.0, "both readings summed, the tallest at the top");
        // Twin: one slide alone shows its own reading only.
        let mut one = SlideRoll::default();
        one.add(&counts(100));
        assert_eq!(one.drawn().unwrap().0.bins[900 * BINS / 1024][0], 0.0);
    }
}
