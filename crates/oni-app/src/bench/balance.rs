//! `ONI_BENCH=balance`: the open photo's Auto White Balance choices pressed ten times at a hand's pace, each timed
//! through the chain to the screen, then every press undone.

use super::*;

/// Between two presses: each render lands and shows before the next.
const GAP: Duration = Duration::from_millis(400);
const CHOICES: [i32; 10] = [1, 2, 4, 3, 0, 1, 2, 4, 3, 0];

pub(super) fn presses(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let done = RefCell::new(Some(done));
    let (started, pressed) = (Instant::now(), Cell::new(None::<usize>));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, GAP, move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let finish = |text: String| {
            timer.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        match pressed.get() {
            None if ctl.state.borrow().renders() < 1 || !healed(&ctl) => {
                if started.elapsed() > LOADING {
                    finish("balance: no frame rendered".into());
                }
            }
            None => {
                frame_clock(&ctl);
                chain::record();
                pressed.set(Some(0));
            }
            Some(k) if k < CHOICES.len() => {
                w.global::<crate::PanelState>().invoke_auto_balance_picked(CHOICES[k]);
                pressed.set(Some(k + 1));
            }
            Some(_) => {
                let report = chain::report();
                for _ in CHOICES {
                    ctl.act(crate::Act::Undo);
                }
                finish(format!("balance: {} presses\n{report}", CHOICES.len()));
            }
        }
    });
}
