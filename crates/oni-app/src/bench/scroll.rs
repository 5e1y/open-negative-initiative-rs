//! `ONI_BENCH=scroll`: the gallery scrolled by the wheel for four seconds (`ONI_SCROLL_SECONDS`), an event of 24 points
//! (`ONI_SCROLL_STEP`) every 8 ms, down then up; each frame's interval and the interface thread's longest silence.

use super::*;

const TICK: Duration = Duration::from_millis(8);

fn knob(name: &str, rest: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(rest)
}

pub(super) fn scroll(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let (length, step) = (Duration::from_secs_f32(knob("ONI_SCROLL_SECONDS", 4.0)), knob("ONI_SCROLL_STEP", 24.0));
    let Some(w) = ctl.window() else { return };
    let drawn: Rc<RefCell<Vec<Instant>>> = Rc::default();
    let counted = drawn.clone();
    let _ = w.window().set_rendering_notifier(move |state, _| {
        if matches!(state, slint::RenderingState::AfterRendering) {
            counted.borrow_mut().push(Instant::now());
        }
    });
    let timer = Rc::new(Timer::default());
    let done = RefCell::new(Some(done));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    let launched = Instant::now();
    let began: Cell<Option<Instant>> = Cell::new(None);
    let last = Cell::new(Instant::now());
    let silences: RefCell<Vec<Duration>> = RefCell::default();
    let sized = RefCell::new(false);
    timer.start(TimerMode::Repeated, TICK, move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let now = Instant::now();
        let Some(start) = began.get() else {
            // The folder read and its tiles laid, in the gallery, before the hand moves.
            if !w.global::<crate::App>().get_gallery() {
                ctl.act(crate::Act::ToggleMode);
            }
            if !std::mem::replace(&mut *sized.borrow_mut(), true) {
                maximise(&w);
            }
            let ready = ctl.state.borrow().read_done() && w.window().is_maximized() && launched.elapsed() > Duration::from_secs(8);
            if ready {
                began.set(Some(now));
                drawn.borrow_mut().clear();
                last.set(now);
            }
            return;
        };
        silences.borrow_mut().push(now - last.replace(now));
        let at = now - start;
        if at < length {
            let size = w.window().size().to_logical(w.window().scale_factor());
            let position = slint::LogicalPosition::new(size.width / 2.0, size.height / 2.0);
            let delta_y = if at < length / 2 { -step } else { step };
            w.window().dispatch_event(slint::platform::WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
            return;
        }
        held.stop();
        let frames = drawn.borrow();
        let mut gaps: Vec<f64> = frames.windows(2).map(|p| (p[1] - p[0]).as_secs_f64() * 1000.0).collect();
        gaps.sort_by(f64::total_cmp);
        let at = |q: f64| gaps.get(((gaps.len() as f64 - 1.0) * q).round() as usize).copied().unwrap_or(0.0);
        let over = |ms: f64| gaps.iter().filter(|g| **g > ms).count();
        let silence = silences.borrow().iter().max().copied().unwrap_or_default().as_secs_f64() * 1000.0;
        let report = format!(
            "scroll: {} frames in {:.1} s, interval median {:.1} ms, 95th {:.1}, 99th {:.1}, longest {:.1}; {} over 25 ms, {} over 50 ms; the interface's longest silence {silence:.0} ms",
            frames.len(),
            length.as_secs_f64(),
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0),
            over(25.0),
            over(50.0)
        );
        if let Some(done) = done.borrow_mut().take() {
            done(report);
        }
    });
}
