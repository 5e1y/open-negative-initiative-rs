//! A slide roll: one measuring window for the roll, its gains at rest on the decode's white, never a roll reference
//! (owner's call); its windows from the densest its scan still resolves to the backlight.

use super::*;
use super::trace::Drawn;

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
            let paths: Vec<String> = picked.iter().map(|f| f.path.clone()).collect();
            let film = ConversionMode::Positive;
            let asked = roll_measure::Asked { frames: paths.clone(), film, window, mask, stock: None, modes, open: open.zip(Some(live)) };
            let job: Job = Box::new(move || {
                let landed = |l: roll_measure::Landed| {
                    let drawn = l.tile.and_then(|t| Drawn::of(t, screen).zip(negative::of(t)));
                    let shown = match l.roll {
                        roll_measure::SoFar::Slides(roll, true) => roll.drawn(),
                        _ => None,
                    };
                    let landed = trace::Landed { name: oni_library::paths::name(l.path), frame: drawn, roll: shown };
                    with_shell(move |c| c.measure_progressed(session, landed));
                };
                let laying = |done, total| with_shell(move |c| c.autos_progressed(session, done, total));
                let roll_measure::Ended { written, blank, stopped } = roll_measure::measure(asked, &stop, landed, &laying);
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
    use super::super::trace::BINS;
    use oni_engine::prepare::slides::SlideRoll;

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
