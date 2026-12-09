//! The modes on the canvas: one armed from its key, or as a photo waiting on it opens; a press on the photo reads it
//! off the interface thread, and what it lays lands on the photo's roll with the open photo's balance read on it.

use crate::eyes::{self, Reader};
use crate::studio::Studio;
use gpui::Context;
use oni_core::auto::Modes;
use oni_i18n::tr;
use oni_params::{Eyes, Laying, Mode};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;

impl Studio {
    /// The mode the open photo waits on, armed as it opens.
    pub fn arm_awaited(&mut self) {
        let s = self.settings();
        self.armed = oni_params::mode::all().iter().find(|m| m.awaited(s)).map(|m| m.id());
    }

    /// Its key: armed, the next press on the photo reads; pressed again, it lets go.
    pub fn arm(&mut self, m: &'static dyn Mode, cx: &mut Context<Self>) {
        self.armed = if self.armed == Some(m.id()) { None } else { Some(m.id()) };
        cx.notify();
    }

    /// Escape while a mode is armed lets it go; whether one was.
    pub fn disarm(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.armed.take().is_some();
        if was {
            cx.notify();
        }
        was
    }

    /// A press at `framed` on the photo, in fractions of the frame shown, the scan of `scan` pixels under it.
    pub fn mode_pressed(&mut self, framed: (f64, f64), scan: (f64, f64), cx: &mut Context<Self>) {
        let Some(m) = self.armed.take().and_then(oni_params::mode::get) else { return };
        if !(0.0..=1.0).contains(&framed.0) || !(0.0..=1.0).contains(&framed.1) {
            self.armed = Some(m.id());
            return;
        }
        let unit = self.settings().placing(scan).on_scan(Point::new(framed.0, framed.1));
        let prefs = self.prefs;
        self.settle(m, m.step(), move |path, s| m.read(&Reader, path, s, unit, prefs).and_then(|p| m.lay(&p, s)), cx);
    }

    /// Its pass key: the photo goes on without it.
    pub fn pass(&mut self, m: &'static dyn Mode, cx: &mut Context<Self>) {
        self.armed = None;
        self.settle(m, m.pass_step(), move |_, s| m.passed(s), cx);
    }

    /// `make`'s laying found off the interface thread with the open photo's balance read on it, then laid as one step
    /// named `step` on the photo still open.
    fn settle(
        &mut self,
        m: &'static dyn Mode,
        step: &'static str,
        make: impl FnOnce(&str, &PipelineSettings) -> Option<Laying> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.reading = Some(m.id());
        cx.notify();
        let (path, s) = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("mode".into())
            .spawn(move || {
                let laid = make(&path, &s).map(|laying| {
                    let Laying::Roll(reference) = &laying;
                    let based = oni_core::balance::rebased(reference, &s);
                    let outcome = Reader.kept_balance(&path, &based).or_else(|| Reader.balance(&path, &based));
                    (laying, outcome)
                });
                let _ = tx.send((path, laid));
            })
            .expect("mode thread");
        cx.spawn(async move |this, cx| {
            let Ok((path, laid)) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.reading = None;
                match laid {
                    Some((laying, outcome)) if this.path() == path => {
                        this.lay(laying, outcome, step);
                        this.write_at_rest(cx);
                    }
                    Some(_) => {}
                    None => this.notice = Some(eyes::said(tr(m.missed()))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A laying on the photo's roll, the open photo on the balance read for it, one step.
    fn lay(&mut self, laying: Laying, outcome: Option<oni_core::balance::Outcome>, step: &'static str) {
        let Laying::Roll(reference) = laying;
        let open = self.path().to_string();
        let default = Modes::current().balance;
        let followed = move |p: &str, s: PipelineSettings| {
            if p == open { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s }
        };
        self.store.lay_base(&reference, tr(step), followed);
        self.offer();
    }
}
