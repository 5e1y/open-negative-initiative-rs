//! `ONI_BENCH=pass`: photos opened by a double click in the gallery while its thumbnails are drawn, each stepped by
//! Exposure's key a notch at a time, the last left open; each opening's and notch's time to the screen, the thumbnails
//! drawn meanwhile, and the process's footprint during the pass, at its last thumbnail and once the editor has rested.
//! Run it on fresh `ONI_SUPPORT` and `ONI_CACHES`, so the pass draws every tile.

use super::flows::{click_at, tile};
use super::*;

/// The places of the photos opened, far apart so none is decoded ahead of its opening.
const OPENED: [usize; 4] = [10, 18, 26, 34];
/// The notches stepped on each photo, then as many back, so the test copy's sidecar reads as it did.
const STEPS: usize = 6;
/// The breath between two notches, a hand's key.
const BREATH: Duration = Duration::from_millis(150);
/// Thumbnails drawn before the first opening, so it lands in the pass, its kernels compiled.
const WARM: usize = 3;
/// The whole bench's length past which a photo that never opens, or a pass that never ends, ends it.
const STUCK: Duration = Duration::from_secs(180);
/// The editor's rest on the last photo past the pass's last thumbnail, before the last footprint.
const RESTED: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
enum Step {
    Loading,
    Warming,
    Gallery { photo: usize },
    Picked { photo: usize },
    Opening { photo: usize, at: Instant },
    Stepping { photo: usize, step: usize, at: Instant },
    Back { photo: usize, since: Instant },
    /// The last photo open while the pass draws its last tiles.
    Draining,
    Resting { since: Instant, last: u64 },
}

pub(super) fn pass(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let step = Cell::new(Step::Loading);
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    let opened = RefCell::new(Vec::<f64>::new());
    let (footprints, summary) = (RefCell::new(Vec::<u64>::new()), RefCell::new(String::new()));
    let mb = |b: u64| b as f64 / 1_048_576.0;
    let (from, landed) = (Cell::new(0usize), Cell::new(0usize));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let (app, lib) = (w.global::<crate::App>(), w.global::<crate::Library>());
        let centre = |t: &crate::Tile| slint::LogicalPosition::new(lib.get_grid_x() + t.x + t.width / 2.0, lib.get_grid_y() + t.y - lib.get_scroll() + t.height / 2.0);
        let finish = |text: String| {
            held.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        let in_view = |photo: usize| tile(&w, OPENED[photo]).filter(|_| app.get_gallery() && lib.get_grid_x() > 0.0);
        let footprint = crate::watchdog::footprint().unwrap_or(0);
        if !matches!(step.get(), Step::Loading | Step::Resting { .. }) {
            footprints.borrow_mut().push(footprint);
        }
        match step.get() {
            Step::Loading => {
                if ctl.state.borrow().renders() >= 1 && ctl.state.borrow().placed().is_some() {
                    maximise(&w);
                    ctl.act(crate::Act::ToggleMode);
                    step.set(Step::Warming);
                } else if started.elapsed() > LOADING {
                    finish("pass: no frame rendered".into());
                }
            }
            Step::Warming => {
                if ctl.state.borrow().thumbnails_landed() < WARM {
                    return;
                }
                if ctl.state.borrow().loaded() >= ctl.state.borrow().photos() {
                    return finish("pass: every thumbnail was drawn before the first opening; run it on fresh support and caches".into());
                }
                from.set(ctl.state.borrow().notches().count());
                landed.set(ctl.state.borrow().thumbnails_landed());
                step.set(Step::Gallery { photo: 0 });
            }
            Step::Draining if started.elapsed() > STUCK => {
                let s = ctl.state.borrow();
                let text = format!("pass: the pass never ended: {} of {} settled", s.loaded(), s.photos());
                drop(s);
                finish(text);
            }
            Step::Gallery { photo } | Step::Picked { photo } if started.elapsed() > STUCK => {
                let t = tile(&w, OPENED[photo]).map(|t| format!("at {:.0}, {:.0}, lit {}", t.x, t.y, t.selected)).unwrap_or("unlaid".into());
                finish(format!("pass: photo {photo} never opened: its tile {t}, the gallery {}, scrolled {:.0}", app.get_gallery(), lib.get_scroll()));
            }
            Step::Gallery { photo } => {
                let Some(t) = in_view(photo) else { return };
                // The tile brought whole into the grid's view first, as a hand scrolls to it.
                let top = t.y - lib.get_scroll();
                if top < 0.0 || top + t.height > lib.get_grid_height() {
                    return lib.invoke_scrolled(top - (lib.get_grid_height() - t.height) / 2.0);
                }
                click_at(&w, centre(&t));
                step.set(Step::Picked { photo });
            }
            Step::Picked { photo } => {
                // The second click of a double click once the first one lit its tile.
                let Some(t) = tile(&w, OPENED[photo]).filter(|t| t.selected) else { return };
                click_at(&w, centre(&t));
                step.set(Step::Opening { photo, at: Instant::now() });
            }
            Step::Opening { photo, at } => {
                let name = tile(&w, OPENED[photo]).map(|t| t.caption.to_string()).unwrap_or_default();
                let s = ctl.state.borrow();
                if !app.get_gallery() && s.open_path().is_some_and(|p| p.contains(&name)) && s.rendered() > 0 {
                    opened.borrow_mut().push(at.elapsed().as_secs_f64() * 1000.0);
                    step.set(Step::Stepping { photo, step: 0, at: Instant::now() });
                } else if at.elapsed() > Duration::from_secs(60) {
                    drop(s);
                    finish(format!("pass: {name} did not open"));
                }
            }
            Step::Stepping { photo, step: n, at } => {
                if at.elapsed() < BREATH {
                    return;
                }
                if n == 2 * STEPS && photo + 1 == OPENED.len() {
                    let s = ctl.state.borrow();
                    let mut times = opened.borrow().clone();
                    times.sort_by(f64::total_cmp);
                    let drawn = s.thumbnails_landed() - landed.get();
                    let all = format!("{} of {}", s.loaded(), s.photos());
                    let opens = times.iter().map(|t| format!("{t:.0}")).collect::<Vec<_>>().join(", ");
                    let notches = s.notches().summary(from.get(), "notches stepped by Exposure's key");
                    *summary.borrow_mut() =
                        format!("pass: {} photos opened while {drawn} thumbnails were drawn ({all} settled); each opening to its picture, ms: {opens}\n{notches}", OPENED.len());
                    drop(s);
                    return step.set(Step::Draining);
                }
                if n == 2 * STEPS {
                    ctl.act(crate::Act::ToggleMode);
                    return step.set(Step::Back { photo, since: Instant::now() });
                }
                w.global::<Store>().invoke_step(Field::Exposure.index(), if n < STEPS { 1 } else { -1 });
                step.set(Step::Stepping { photo, step: n + 1, at: Instant::now() });
            }
            Step::Back { photo, since } => {
                if since.elapsed() >= Duration::from_millis(600) && app.get_gallery() {
                    step.set(Step::Gallery { photo: photo + 1 });
                }
            }
            Step::Draining => {
                if ctl.state.borrow().loaded() >= ctl.state.borrow().photos() {
                    step.set(Step::Resting { since: Instant::now(), last: footprint });
                }
            }
            Step::Resting { since, last } => {
                if since.elapsed() < RESTED {
                    return;
                }
                let mut during = footprints.borrow().clone();
                during.sort_unstable();
                let (median, peak) = (during.get(during.len() / 2).copied().unwrap_or(0), during.last().copied().unwrap_or(0));
                let memory = format!(
                    "pass: footprint during the pass {:.0} MB at the median, {:.0} MB at the peak; at its last thumbnail {:.0} MB; {} s later, the editor resting on a photo, {:.0} MB",
                    mb(median), mb(peak), mb(last), RESTED.as_secs(), mb(footprint)
                );
                let text = format!("{}\n{memory}", summary.borrow());
                finish(text);
            }
        }
    });
}
