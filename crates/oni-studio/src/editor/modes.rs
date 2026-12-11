//! The modes on the canvas: one armed from its key, or as a photo waiting on it opens; a gesture on the photo is read
//! off the interface thread, and what it lays lands on the photo, or on its roll with the open photo's balance read on it.

use crate::editor::reader::{self, Reader};
use crate::ds::{self, Told};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*};
use oni_core::Command;
use oni_core::auto::Modes;
use oni_i18n::tr;
use oni_params::{Disc, Eyes, Gesture, Hand, Laying, Mode};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;

impl Studio {
    /// Reset: the photo back to its imported state, each automation laying what it keeps for the photo, one step.
    pub fn reset_photo(&mut self, cx: &mut Context<Self>) {
        let next = oni_params::rest::photo(&Reader, self.path(), self.settings());
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// A block's reset key: its sliders shown at their rests, then what its automations keep for the photo, one step.
    pub fn reset_block(&mut self, tab: oni_params::Tab, name: &str, cx: &mut Context<Self>) {
        let next = oni_params::rest::block(tab, name, self.prefs, &Reader, self.path(), self.settings());
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// The armed mode's disc grown or shrunk by `by` pixels.
    pub fn resize_brush(&mut self, by: f64, cx: &mut Context<Self>) {
        if let Some(disc) = self.armed_mode().and_then(|m| m.disc()) {
            self.resize_disc(disc, by, cx);
        }
    }

    /// A disc grown or shrunk by `by` pixels within its sizes, kept for every photo and launch.
    pub fn resize_disc(&mut self, disc: Disc, by: f64, cx: &mut Context<Self>) {
        let (least, most, _) = disc.sizes();
        let radius = disc.radius(&mut self.prefs);
        *radius = (*radius + by).clamp(least, most);
        let key = match disc {
            Disc::Brush => oni_engine::preferences::BRUSH_RADIUS,
            Disc::Picker => oni_measure::roll::BASE_RADIUS_KEY,
        };
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(key, (*radius).into());
        cx.notify();
    }

    /// The mode the tab shown rides, else the one the open photo waits on: armed as a photo opens or a tab shows.
    pub fn arm_for_tab(&mut self) {
        let s = self.settings();
        let awaited = || oni_params::mode::all().iter().copied().find(|m| m.awaited(s));
        self.armed = oni_params::mode::riding(self.tab).or_else(awaited).map(|m| m.id());
        self.stroke.clear();
    }

    /// A block's fold: the photo's where a mode's state decides it, open while the photo waits on that mode; else
    /// the person's.
    pub fn block_folded(&self, block: &str) -> bool {
        let s = self.settings();
        let decided = oni_params::mode::all().iter().find(|m| m.block() == block).and_then(|m| m.folds(s).map(|rest| (*m, rest)));
        match decided {
            Some((m, rest)) => !m.awaited(s) && self.photo_folds.get(block).copied().unwrap_or(rest),
            None => self.folded.contains(block),
        }
    }

    pub fn armed_mode(&self) -> Option<&'static dyn Mode> {
        self.armed.and_then(oni_params::mode::get)
    }

    /// Its key: armed, the hand's next gesture on the photo serves it, a frame's own on its frame; pressed again, it lets go.
    pub fn arm(&mut self, m: &'static dyn Mode, cx: &mut Context<Self>) {
        let arming = m.choices(self.settings()).into_iter().flatten().find(|c| c.arms.is_some());
        if let Some(c) = arming.filter(|_| m.hand() == Hand::Frame) {
            return self.arm_on_frame(m, c.label, cx);
        }
        if m.tab().is_tool() {
            return if self.tab == m.tab() { self.leave_tool(false, cx) } else { self.tab_to(m.tab(), cx) };
        }
        self.armed = if self.armed == Some(m.id()) { None } else { Some(m.id()) };
        self.stroke.clear();
        cx.notify();
    }

    /// Escape: a frame armed from its key gives the tab's own back; a tool is left by its Cancel, what it moved put
    /// back; else a mode armed from its key lets go. Whether Escape found anything here.
    pub fn disarm(&mut self, cx: &mut Context<Self>) -> bool {
        let framed = self.armed_mode().filter(|m| m.hand() == Hand::Frame);
        if framed.is_some_and(|m| oni_params::mode::riding(self.tab).is_none_or(|r| r.id() != m.id())) {
            self.arm_for_tab();
            cx.notify();
            return true;
        }
        if self.tab.is_tool() {
            self.leave_tool(true, cx);
            return true;
        }
        if framed.is_some() {
            return false;
        }
        let was = self.armed.take().is_some();
        self.stroke.clear();
        if was {
            cx.notify();
        }
        was
    }

    /// A gesture of the armed mode, its points in fractions of the frame shown over a scan of `scan` pixels; the points
    /// off the photo are left out.
    pub fn gestured(&mut self, framed: &[(f64, f64)], scan: (f64, f64), cx: &mut Context<Self>) {
        let Some(m) = self.armed_mode() else { return };
        let placing = self.settings().placing(scan);
        let on = |p: &&(f64, f64)| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1);
        let points: Vec<Point> = framed.iter().filter(on).map(|p| placing.on_scan(Point::new(p.0, p.1))).collect();
        if points.is_empty() {
            return;
        }
        if !m.stays() {
            self.armed = None;
        }
        let (gesture, prefs) = (Gesture { points, scan }, self.prefs);
        self.settle(m, m.step(), None, move |path, s| m.read(&Reader, path, s, &gesture, prefs).and_then(|p| m.lay(&p, s)), cx);
    }

    /// Its pass key: the photo goes on without it.
    pub fn pass(&mut self, m: &'static dyn Mode, cx: &mut Context<Self>) {
        self.armed = None;
        self.settle(m, m.pass_step(), Some(true), move |_, s| m.passed(s), cx);
    }

    /// `make`'s laying found off the interface thread, a roll's with the open photo's balance read on it, then laid as
    /// one step named `step` on the photo still open.
    fn settle(
        &mut self,
        m: &'static dyn Mode,
        step: &'static str,
        folds: Option<bool>,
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
                    let outcome = match &laying {
                        Laying::Roll(reference) => {
                            let based = oni_core::balance::rebased(reference, &s);
                            Reader.kept_balance(&path, &based).or_else(|| Reader.balance(&path, &based))
                        }
                        Laying::Photo(_) => None,
                    };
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
                        match folds {
                            Some(folded) => this.photo_folds.insert(m.block(), folded),
                            None => this.photo_folds.remove(m.block()),
                        };
                        this.lay(laying, outcome, step, cx)
                    }
                    Some(_) => {}
                    None => this.notice = Some(reader::said(tr(m.missed()))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A laying on the photo, or on its roll with the open photo on the balance read for it, one step.
    fn lay(&mut self, laying: Laying, outcome: Option<oni_core::balance::Outcome>, step: &'static str, cx: &mut Context<Self>) {
        match laying {
            Laying::Photo(next) => self.command(Command::Write(next), cx),
            Laying::Roll(reference) => {
                let open = self.path().to_string();
                let default = Modes::current().balance;
                let followed = move |p: &str, s: PipelineSettings| {
                    if p == open { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s }
                };
                self.store.lay_base(&reference, tr(step), followed);
                self.offer();
                self.write_at_rest(cx);
            }
        }
    }
}

/// The modes' keys in the panel.
impl Studio {
    /// A mode's key, lit while armed, its pass key beside it while the photo waits on it, and what to do while armed.
    pub fn mode_keys(&self, m: &'static dyn Mode, section: Option<&'static str>, cx: &Context<Self>) -> AnyElement {
        let armed = self.armed == Some(m.id());
        let busy = self.reading == Some(m.id());
        if m.hand() == Hand::Frame {
            // A row of several choices is tabs; a choice alone is a flat button the row's width.
            let rows = m.choices(self.settings()).into_iter().filter(|row| row.first().is_some_and(|c| c.section == section)).map(|row| {
                let id = |c: &oni_params::mode::Choice| format!("choice-{}-{}", m.id(), c.label);
                let press = |label: &'static str| cx.listener(move |this, _e, _w, cx| this.choose_on_frame(m, label, cx));
                if let [one] = row[..] {
                    if let Some(armed_label) = one.arms {
                        let armed = self.armed == Some(m.id());
                        let key = ds::flat(id(&one), None, tr(if armed { armed_label } else { one.label }), armed, true).child(ds::lamp(armed));
                        let key = key.when(!one.tip.is_empty(), |k| k.told(tr(one.tip)));
                        return key.on_click(cx.listener(move |this, _e, _w, cx| this.arm(m, cx))).into_any_element();
                    }
                    let glyph = match one.label {
                        "Rotate" => Some("rotate-90"),
                        "Mirror Horizontally" => Some("mirror"),
                        "Mirror Vertically" => Some("mirror-vertical"),
                        _ => None,
                    };
                    let key = ds::flat(id(&one), glyph, tr(one.label), one.on, true).when(!one.tip.is_empty(), |k| k.told(tr(one.tip)));
                    return key.on_click(press(one.label)).into_any_element();
                }
                let tabs = row.iter().map(|c| ds::segment(id(c), tr(c.label), c.on).on_click(press(c.label)));
                ds::segmented().children(tabs).into_any_element()
            });
            let rows: Vec<AnyElement> = rows.collect();
            let hint = (!m.hint().is_empty() && !rows.is_empty()).then(|| ds::note(tr(m.hint()), false));
            return div().flex().flex_col().gap(px(theme::SPACE_SM)).children(hint).children(rows).into_any_element();
        }
        // The key on the awaited step's face while the photo waits on it, the accent's while armed; its pass key beside.
        let awaited = m.awaited(self.settings());
        let face = if awaited { theme::AWAITED } else if armed { theme::ACCENT } else { theme::KEYCAP };
        let label = if busy { "…" } else { tr(m.label()) };
        let arm = ds::cap(format!("mode-{}", m.id()), None, label, face, true).flex_1().told(tr(m.hint()));
        let arm = arm.on_click(cx.listener(move |this, _e, _w, cx| this.arm(m, cx)));
        let pass = awaited.then(|| {
            let pass = ds::cap(format!("pass-{}", m.id()), None, tr(m.pass_label()), theme::KEYCAP, true);
            pass.on_click(cx.listener(move |this, _e, _w, cx| this.pass(m, cx)))
        });
        let row = ds::plate(std::iter::once(arm).chain(pass));
        let said = m.note().or(armed.then(|| m.hint())).map(|n| ds::note(tr(n), false));
        let col = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(row).children(said).children(self.brush_row(m, cx));
        col.children(self.finder_block(m, cx)).children(self.laid_list(m, cx)).into_any_element()
    }
}
