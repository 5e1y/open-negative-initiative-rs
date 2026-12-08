//! `ONI_BENCH=1`: once the open frame is on the canvas, sixty notches dragged on {on} at a
//! trackpad's pace through the slider's own callbacks, then the notch centiles, without a hand.
//! `ONI_BENCH=resize` resizes the window at a trackpad's pace with no hand on a slider, then reports the
//! interface's frames and the renders asked meanwhile;
//! `ONI_BENCH=settled` waits for every thumbnail first, so the drag has the GPU to itself;
//! `ONI_BENCH=long` then drags slowly for ten seconds and reports the image's cadence;
//! `ONI_BENCH=zoom` double-clicks to 100 %, waits for full resolution, pans, then walks the ladder to fit;
//! `ONI_BENCH=traverse` double-clicks to 100 % and at once pans across the whole frame;
//! `ONI_BENCH=compare` turns Compare on at 100 % (`ONI_AT`), pans by drag and by trackpad, pinches, drags
//! Exposure and the split, each move timed to the photon of both sides;
//! `ONI_BENCH=crop` frames through the Crop tab's keys and the canvas's handles, then undoes it all;
//! `ONI_BENCH=dedust` paints a stroke in De-dust, waits for its patch, then removes it.
//! `ONI_BENCH=autodust` reads the frame for dust, removes what it found, waits for the patches, reads again.
//! `ONI_BENCH=flows` walks the owner's flow in the real window: the gallery, a click that selects in
//! the gallery and the sidebar alike, a double click that opens, an edit, three frames over.
//! `ONI_BENCH=presets` saves a preset, raises the deck under the pointer, previews the card by
//! hovering it and applies it by a click, all through the window's pointer events; run it with
//! `ONI_SUPPORT` on a scratch folder, as it writes a preset.
//! `ONI_BENCH=console` opens the console window and waits for the session's log to show in it.
//! `ONI_BENCH=manual` opens the manual's window from a help card's Learn more and waits for its page.
//! `ONI_BENCH=prepare` prepares the open frame's roll from the gallery: its window by the panel's key, the measure
//! landed, then undone.
//! `ONI_BENCH=grid` opens up to 36 frames together and drags Exposure over them.
//! `ONI_BENCH=folded` pairs a phone over loopback and steps Exposure with the panel shown, then folded, counting
//! each step rendered and drawn.
//! `ONI_BENCH=sweep` zooms between 40 % and 120 % by `ONI_SWEEP` (pinch, wheel, keys), each move timed to its photon.
//! `ONI_BENCH=stocks` lights each stock of the open photo's menu, cold, warm and in a sweep, each light timed to its photon;
//! `ONI_BENCH=papers` the same with the Colour tab's papers.
//! `ONI_BENCH=screens` takes the main screens at the smallest window into `ONI_SHOTS`, in the language spoken.
//! `ONI_BENCH=film-step` takes the gallery on a roll never prepared, its film step in the sidebar, into `ONI_SHOTS`.
//! `ONI_BENCH=digital-roll` prepares the folder's roll as Digital from the gallery and times it, its pictures, every pick.
//! `ONI_BENCH=motion` times the interface's frames over its journeys, laid at once and moving, at the screen's size.
//! `ONI_BENCH=walk` walks the editor by its arrows, slowly, in a burst and held, each walk's line in the log.
//! `ONI_BENCH=pass` opens photos from the gallery while its thumbnails are drawn and steps each, timed to the screen.
//! `ONI_BENCH=wrapped` shows the year on film, holds each scene until it is told and saves every card.
//! `ONI_BENCH=balance` presses the open photo's Auto White Balance choices ten times, each timed to the screen.
//! `ONI_BENCH=tldb` takes every place The Lens DB's mark or name shows, on its simulated service, into `ONI_SHOTS`.
//! `ONI_BENCH=archive` takes the gallery's column unfolded, the Projects tab and the Gold filter into `ONI_SHOTS`.
//! `ONI_BENCH=library` times the gallery's gestures to the window and to the library index, the folder renamed and back.
//! `ONI_BENCH=welcome` walks the welcome on a held clock, each gift wrapped, coming undone and told, into `ONI_SHOTS`.
//! `ONI_BENCH=captures` plays the script `ONI_SCRIPT` names, step by step, its shots into `ONI_SHOTS`: the manual's captures.

use crate::Store;
use crate::app::Ctl;
use crate::fields::Field;
use slint::{ComponentHandle, Model, Timer, TimerMode};
use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};

mod balance;
mod zoom;
mod crop;
mod archive;
mod captures;
mod library;
mod dedust;
mod flows;
mod presets;
mod prepare;
mod console;
mod manual;
mod loupe;
mod folded;
mod scroll;
mod pass;
mod grid;
mod midzoom;
mod sweep;
mod compare;
mod stocks;
mod motion;
mod walk;
mod maximise;
mod answers;
mod screens;
pub mod tldb;
mod wrapped;
mod welcome;
mod traverse;
pub mod chain;
use {zoom::*, traverse::*, crop::*, dedust::*, flows::*, presets::*, prepare::*, console::*, loupe::*, folded::*, grid::*, midzoom::*, sweep::*, compare::*, stocks::*, motion::*,
    walk::*, maximise::*, wrapped::*};

pub const NOTCHES: usize = 60;

/// The interface's frames from now on: each one's start and the time it took to draw.
pub(crate) fn frame_clock(ctl: &Rc<Ctl>) -> Rc<RefCell<Vec<(Instant, Duration)>>> {
    let drawn: Rc<RefCell<Vec<(Instant, Duration)>>> = Rc::default();
    if let Some(w) = ctl.window() {
        let (log, began, drawing) = (drawn.clone(), Cell::new(None::<Instant>), w.as_weak());
        let _ = w.window().set_rendering_notifier(move |state, _| match state {
            slint::RenderingState::BeforeRendering => { began.set(Some(Instant::now())); crate::app::before_frame() }
            slint::RenderingState::AfterRendering => {
                if let Some(t) = began.take() {
                    log.borrow_mut().push((t, t.elapsed()));
                }
                if let Some(w) = drawing.upgrade() {
                    crate::travels::drawn(&w);
                }
            }
            _ => {}
        });
    }
    drawn
}

/// The frames drawn since `since`: how many, their gaps' and draws' medians and worst.
pub(crate) fn frames_since(drawn: &[(Instant, Duration)], since: Instant) -> String {
    let kept: Vec<&(Instant, Duration)> = drawn.iter().filter(|(t, _)| *t >= since).collect();
    let centiles = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let at = |q: f64| v.get(((v.len().max(1) - 1) as f64 * q).round() as usize).copied().unwrap_or(0.0);
        (at(0.5), at(0.99), v.last().copied().unwrap_or(0.0))
    };
    let gaps = centiles(kept.windows(2).map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1000.0).collect());
    let draws = centiles(kept.iter().map(|(_, d)| d.as_secs_f64() * 1000.0).collect());
    format!(
        "interface: {} frames in {:.0} ms; gap p50 {:.1} ms, p99 {:.1} ms, worst {:.1} ms; drawn in p50 {:.1} ms, p99 {:.1} ms",
        kept.len(),
        since.elapsed().as_secs_f64() * 1000.0,
        gaps.0,
        gaps.1,
        gaps.2,
        draws.0,
        draws.1
    )
}

/// Every dust patch of the open frame made: a bench times the frame healed, never its healing.
pub(crate) fn healed(ctl: &Ctl) -> bool {
    let s = ctl.state.borrow();
    let caches = crate::patches::caches();
    let settings = s.store().settings();
    !s.healing() && settings.corrections.iter().all(|c| c.stroke.is_empty() || crate::patches::made(&caches, settings, c))
}

/// `ONI_BENCH_FIELD` names the dragged parameter by its Slint stem (`density-ceiling`); Exposure else.
pub(crate) fn drag_field() -> Field {
    let named = std::env::var("ONI_BENCH_FIELD").ok();
    named.and_then(|n| Field::ALL.into_iter().find(|f| f.slint_name() == n)).unwrap_or(Field::Exposure)
}
/// Ten seconds at the trackpad's pace, a tenth of a point a notch: one way, so no turn hands the
/// same value twice, and inside the range.
const LONG: usize = 1200;
const LONG_STEP: f32 = 0.1;
/// A trackpad reports at 120 Hz.
const PACE: Duration = Duration::from_micros(8_333);
/// Two points a notch on a 300-point track: the drag crosses two fifths of it, inside the range.
const STEP: f32 = 2.0;
const SPAN: f32 = 300.0;
/// The first render waited for, decode included, before the bench gives up.
const LOADING: Duration = Duration::from_secs(600);

/// On the main screen, whose refresh the gaps are judged against.
const ORIGIN: (f32, f32) = (80.0, 80.0);
/// The two window sizes the resize bench alternates between, in logical points.
const SIZES: [(f32, f32); 2] = [(1100.0, 712.0), (900.0, 600.0)];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Drag,
    Resize,
    Settled,
    Long,
    Zoom,
    Traverse,
    Compare,
    AutoDust,
    Crop,
    Dedust,
    Flows,
    Presets,
    Prepare,
    Console,
    Manual,
    Loupe,
    Folded,
    Scroll,
    Grid,
    Midzoom,
    Sweep,
    Stocks,
    Papers,
    Motion,
    Walk,
    Screens,
    FilmStep,
    DigitalRoll,
    Wrapped,
    Balance,
    Tldb,
    Welcome,
    Archive,
    Library,
    Pass,
    Captures,
}

impl Mode {
    fn notches(self) -> usize {
        if self == Mode::Long { LONG } else { NOTCHES }
    }

    /// The drag's travel at `notch`, in points.
    fn travel(self, notch: usize) -> f32 {
        notch as f32 * if self == Mode::Long { LONG_STEP } else { STEP }
    }
}

pub fn requested() -> Option<Mode> {
    match std::env::var("ONI_BENCH").ok()?.as_str() {
        "1" => Some(Mode::Drag),
        "resize" => Some(Mode::Resize),
        "settled" => Some(Mode::Settled),
        "long" => Some(Mode::Long),
        "zoom" => Some(Mode::Zoom),
        "traverse" => Some(Mode::Traverse),
        "compare" => Some(Mode::Compare),
        "crop" => Some(Mode::Crop),
        "dedust" => Some(Mode::Dedust),
        "autodust" => Some(Mode::AutoDust),
        "flows" => Some(Mode::Flows),
        "presets" => Some(Mode::Presets),
        "prepare" => Some(Mode::Prepare),
        "console" => Some(Mode::Console),
        "manual" => Some(Mode::Manual),
        "loupe" => Some(Mode::Loupe),
        "folded" => Some(Mode::Folded),
        "grid" => Some(Mode::Grid),
        "midzoom" => Some(Mode::Midzoom),
        "sweep" => Some(Mode::Sweep),
        "stocks" => Some(Mode::Stocks),
        "papers" => Some(Mode::Papers),
        "motion" => Some(Mode::Motion),
        "walk" => Some(Mode::Walk),
        "screens" => Some(Mode::Screens),
        "film-step" => Some(Mode::FilmStep),
        "digital-roll" => Some(Mode::DigitalRoll),
        "wrapped" => Some(Mode::Wrapped),
        "balance" => Some(Mode::Balance),
        "tldb" => Some(Mode::Tldb),
        "welcome" => Some(Mode::Welcome),
        "scroll" => Some(Mode::Scroll),
        "archive" => Some(Mode::Archive),
        "library" => Some(Mode::Library),
        "pass" => Some(Mode::Pass),
        "captures" => Some(Mode::Captures),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Loading,
    Dragging { notch: usize, from: usize },
    Landing { revision: u64, from: usize },
}

/// Drives the drag on the window's timers; `done` receives the report once the last notch is shown
/// and the drag is undone, so the frame's sidecar reads as it did.
pub fn start(ctl: &Rc<Ctl>, mode: Mode, done: impl FnOnce(String) + 'static) {
    match mode {
        Mode::Sweep => return sweep(ctl, done),
        Mode::Stocks => return lights(ctl, Lights::Stocks, done),
        Mode::Papers => return lights(ctl, Lights::Papers, done),
        Mode::Compare => return compare(ctl, done),
        Mode::Crop => return crop(ctl, done),
        Mode::Dedust => return dedust(ctl, done),
        Mode::AutoDust => return autodust(ctl, done),
        Mode::Flows => return flows(ctl, done),
        Mode::Presets => return deck(ctl, done),
        Mode::Prepare => return prepare(ctl, done),
        Mode::Folded => return folded(ctl, done),
        Mode::Grid => return grid(ctl, done),
        Mode::Walk => return walk(ctl, done),
        Mode::Motion => return motion(ctl, done),
        Mode::Pass => return pass::pass(ctl, done),
        Mode::Zoom => return zoom(ctl, done),
        Mode::Traverse => return traverse(ctl, done),
        Mode::Midzoom => return midzoom(ctl, done),
        Mode::Screens => return screens::screens(ctl, done),
        Mode::FilmStep => return screens::film_step(ctl, done),
        Mode::Archive => return archive::archive(ctl, done),
        Mode::Captures => return captures::captures(ctl, done),
        Mode::Library => return library::library(ctl, done),
        Mode::DigitalRoll => return digital_roll(ctl, done),
        Mode::Wrapped => return wrapped(ctl, done),
        Mode::Balance => return balance::presses(ctl, done),
        Mode::Tldb => return tldb::shots(ctl, done),
        Mode::Welcome => return welcome::shots(ctl, done),
        Mode::Scroll => return scroll::scroll(ctl, done),
        Mode::Console => return console(ctl, done),
        Mode::Manual => return manual::manual(ctl, done),
        Mode::Loupe => return loupe(ctl, done),
        _ => {}
    }
    let timer = Rc::new(Timer::default());
    let drawn: RefCell<Rc<RefCell<Vec<(Instant, Duration)>>>> = RefCell::default();
    let resized_from = Cell::new(None::<(Instant, usize)>);
    let unfilled = Cell::new(0usize);
    let zoomed_at = Cell::new(None::<usize>);
    let dragged_at = Cell::new(None::<Instant>);
    let phase = Cell::new(Phase::Loading);
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    if let Some(w) = ctl.window() {
        w.window().set_position(slint::LogicalPosition::new(ORIGIN.0, ORIGIN.1));
    }
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, PACE, move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let g = w.global::<Store>();
        let field = drag_field().index();
        let finish = |text: String| {
            timer.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        match phase.get() {
            Phase::Loading => {
                let settled = !matches!(mode, Mode::Settled | Mode::Long) || ctl.state.borrow().loaded() >= ctl.state.borrow().photos();
                if ctl.state.borrow().renders() >= 1 && settled && healed(&ctl) {
                    let from = ctl.state.borrow().notches().count();
                    // Zoomed to 100 % first, the case where the picture must cover the canvas.
                    if mode == Mode::Resize && zoomed_at.get().is_none_or(|n| ctl.state.borrow().renders() <= n) {
                        if zoomed_at.get().is_none() {
                            zoomed_at.set(Some(ctl.state.borrow().renders()));
                            w.global::<crate::Canvas>().invoke_double_clicked();
                        }
                        return;
                    }
                    if mode == Mode::Resize {
                        *drawn.borrow_mut() = frame_clock(&ctl);
                        resized_from.set(Some((Instant::now(), ctl.state.borrow().renders())));
                    } else {
                        *drawn.borrow_mut() = frame_clock(&ctl);
                        dragged_at.set(Some(Instant::now()));
                        chain::record();
                        g.invoke_press(field, false);
                    }
                    phase.set(Phase::Dragging { notch: 0, from });
                } else if started.elapsed() > LOADING {
                    finish(format!("bench: no frame rendered in {} s", LOADING.as_secs()));
                }
            }
            Phase::Dragging { notch, from } => {
                let notch = notch + 1;
                if mode != Mode::Resize {
                    g.invoke_drag(field, mode.travel(notch), SPAN, false);
                }
                if mode == Mode::Resize {
                    // The zoomed picture covers the canvas after the last resize, no edge of it inside.
                    let c = w.global::<crate::Canvas>();
                    let (x, y, fw, fh) = (c.get_frame_x(), c.get_frame_y(), c.get_frame_width(), c.get_frame_height());
                    let covers = x <= 0.5 && y <= 0.5 && x + fw >= c.get_width() - 0.5 && y + fh >= c.get_height() - 0.5;
                    unfilled.set(unfilled.get() + usize::from(!covers));
                    let (width, height) = SIZES[notch % SIZES.len()];
                    w.window().set_size(slint::LogicalSize::new(width, height));
                }
                if notch < mode.notches() {
                    phase.set(Phase::Dragging { notch, from });
                } else if let Some((since, renders)) = resized_from.get() {
                    let asked = ctl.state.borrow().renders() - renders;
                    finish(format!("bench, {NOTCHES} resizes with no hand on a slider: {asked} renders meanwhile, {} left an edge of the zoomed picture inside\n{}", unfilled.get(), frames_since(&drawn.borrow().borrow(), since)))
                } else {
                    g.invoke_release(field);
                    phase.set(Phase::Landing { revision: ctl.state.borrow().store().revision(), from });
                }
            }
            Phase::Landing { revision, from } => {
                if ctl.state.borrow().rendered() < revision {
                    return;
                }
                let on = drag_field().slint_name();
                let title = match mode {
                    Mode::Drag => format!("bench, {NOTCHES} notches dragged on {on}"),
                    Mode::Resize => format!("bench, {NOTCHES} notches dragged on {on}, the window resized on each"),
                    Mode::Settled => format!("bench, {NOTCHES} notches dragged on {on}, every thumbnail read"),
                    _ => format!("bench, {LONG} notches dragged on {on} for ten seconds"),
                };
                let notches = ctl.state.borrow().notches().summary(from, &title);
                let mut report = format!("{notches}\n{}\n{}", ctl.state.borrow().notches().cadence(from), ctl.state.borrow().notches().histograms());
                report = format!("{report}\n{}", ctl.state.borrow().notches().publishes());
                if let Some(since) = dragged_at.get() {
                    report = format!("{report}\n{}\n{}", frames_since(&drawn.borrow().borrow(), since), chain::report());
                }
                ctl.act(crate::Act::Undo);
                ctl.flush();
                finish(report);
            }
        }
    });
}
