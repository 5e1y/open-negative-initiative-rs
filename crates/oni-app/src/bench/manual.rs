//! `ONI_BENCH=manual`: the Lighting card's Learn more opens the manual's window beside the main one, and its page
//! loads there alone, as the site lays it for the app.

use super::*;
use std::sync::{Arc, Mutex};

/// How long the site may take to answer before the bench says it never showed.
const WAIT: Duration = Duration::from_secs(30);

pub(super) fn manual(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let Some(w) = ctl.window() else { return done("manual: no window".into()) };
    let started = Instant::now();
    // What the card's Learn more calls, on the mark its table names.
    w.global::<crate::Tip>().invoke_learn("panel/color_tab.slint".into(), "Lighting".into());
    let (timer, done) = (Rc::new(Timer::default()), RefCell::new(Some(done)));
    let read: Arc<Mutex<Option<String>>> = Arc::default();
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        let page = read.lock().ok().and_then(|r| r.clone());
        let report = match page {
            Some(page) if page.contains("complete") => format!("manual: the window shows {page} after {} ms", started.elapsed().as_millis()),
            _ if started.elapsed() > WAIT => format!("manual: no page within {} s ({page:?})", WAIT.as_secs()),
            _ => {
                let into = read.clone();
                crate::manual::read_page(move |page| {
                    if let Ok(mut r) = into.lock() {
                        *r = Some(page);
                    }
                });
                return;
            }
        };
        held.stop();
        if let Some(done) = done.borrow_mut().take() {
            done(report);
        }
    });
}
