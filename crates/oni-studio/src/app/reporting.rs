//! Report a Bug or Give Feedback: a message and, unless the hand takes it off, the diagnostic log sealed
//! to the maintainers' key on this computer, posted to the site off this thread; a failure stays on the sheet.

use crate::ds;
use crate::ds::text_field::{Edited, Field};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, AppContext, Context, Div, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, SharedString};
use gpui::{StatefulInteractiveElement, Styled, Window, div};
use oni_engine::{report, system, timing, web};
use oni_i18n::tr;

#[derive(Default)]
pub struct Report {
    message: Option<Entity<Field>>,
    without_log: bool,
    sending: bool,
    sent: bool,
    failure: Option<String>,
    /// Counts the sheet's openings: an answer for one closed since lands on none opened after it.
    round: u64,
}

impl Studio {
    pub fn open_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The sheet's title names the message, so the well shows no words of its own.
        let field = cx.new(|cx| Field::lines("", SharedString::default(), 6, window, cx).limited(report::MESSAGE_LIMIT));
        window.focus(&field.focus_handle(cx), cx);
        // The field's edits followed while it lives, so Send takes a press as soon as a word is typed.
        cx.subscribe(&field, |_, _, _: &Edited, cx| cx.notify()).detach();
        self.report = Report { message: Some(field), round: self.report.round + 1, ..Default::default() };
        cx.notify();
    }

    /// The sheet closed, the window's keys back on the photos once the field goes.
    pub fn close_report(&mut self, cx: &mut Context<Self>) {
        self.report = Report { round: self.report.round, ..Default::default() };
        let focus = self.focus.clone();
        App::defer(cx, move |cx| {
            let main = cx.windows().into_iter().find_map(|w| w.downcast::<Studio>());
            let _ = main.map(|w| w.update(cx, |_, window, cx| window.focus(&focus, cx)));
        });
        cx.notify();
    }

    fn send_report(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &self.report.message else { return };
        let message = field.read(cx).text().to_string();
        if message.trim().is_empty() || self.report.sending {
            return;
        }
        (self.report.sending, self.report.failure) = (true, None);
        let log = (!self.report.without_log).then(|| timing::log_path(&self.support));
        let sent = cx.background_executor().spawn(async move {
            let sealed = log.and_then(|log| {
                timing::flush();
                report::sealed_log(&log)
            });
            let code = web::post_json(report::ENDPOINT, report::body(&message, web::version(), sealed.as_deref()))?;
            if (200..300).contains(&code) { Ok(()) } else { Err(report::failure(code)) }
        });
        let round = self.report.round;
        cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _ = this.update(cx, |this, cx| {
                if this.report.round != round || !this.report_open() {
                    return;
                }
                this.report.sending = false;
                match sent {
                    Ok(()) => this.report.sent = true,
                    Err(e) => this.report.failure = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Whether the report's sheet is open.
    pub fn report_open(&self) -> bool {
        self.report.message.is_some()
    }

    /// The message typed in the report's sheet, while it is open.
    pub fn report_message(&self, cx: &gpui::App) -> Option<String> {
        self.report.message.as_ref().map(|f| f.read(cx).text().to_string())
    }

    /// The sheet while it is open: the message and the log's switch, or the thanks once sent.
    pub fn report_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let field = self.report.message.clone()?;
        let r = &self.report;
        let title = if r.sent { tr("Thank You") } else { tr("Report a Bug or Give Feedback") };
        // A notice's gauge and a sheet's margins, so a long title wraps as it does on every sheet asking a message.
        let card = ds::sheet().relative().w(px(theme::NOTICE_WIDTH)).p(px(theme::SPACE_LG)).gap(px(theme::SPACE_MD)).id("report-card");
        let mut card = card.child(crate::ds::geom::probe("report-card")).child(ds::title(title));
        if r.sent {
            card = card.child(ds::note(tr("Your message is on its way to the people who make ONI. It shows with the others on GitHub, where you can follow it."), false));
        } else {
            let log = ds::switch("report-log", tr("Encrypted diagnostic log, readable by ONI's maintainers only"), !r.without_log);
            let log = log.on_click(cx.listener(|this, _e, _w, cx| {
                this.report.without_log = !this.report.without_log;
                cx.notify();
            }));
            let public = tr("Your message and the app's version become a public issue on GitHub, so leave out anything personal. The log is encrypted on this computer before it leaves.");
            card = card
                .child(ds::note(public, false))
                .child(field.clone())
                .child(log)
                .children(r.failure.clone().map(|f| ds::note(f, true)));
        }
        let card = card.child(self.report_foot(&field, cx)).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(crate::ds::veil("report-veil", card).into_any_element())
    }

    /// Cancel at the left and Send at the right, keycaps, the community's flat key between; too narrow for the three on
    /// one line, that key takes a line above, and Send one of its own under the rest once Cancel and Send overrun.
    fn report_foot(&self, field: &Entity<Field>, cx: &Context<Self>) -> Div {
        let r = &self.report;
        let word = if r.sent { tr("Done") } else if r.sending { tr("Sending…") } else { tr("Send") };
        let can = r.sent || (!r.sending && !field.read(cx).text().is_empty());
        let commit = ds::cap("report-send", None, word, theme::ACCENT, can);
        let commit = commit.when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| if this.report.sent { this.close_report(cx) } else { this.send_report(cx) })));
        let cancel = (!r.sent).then(|| ds::cap("report-cancel", None, tr("Cancel"), theme::PANEL, true).on_click(cx.listener(|this, _e, _w, cx| this.close_report(cx))));
        let community = (!r.sent).then(|| {
            let key = ds::key("report-community", tr("See Community Feedbacks"));
            key.on_click(|_e, _w, _cx| system::open_url(report::ISSUES))
        });
        // The keys laid unseen at their own widths, as the foot would hold them on one line and with its ends alone; each
        // row as wide as its keys, never stretched to the other's.
        let row = || div().flex().items_center().gap(px(theme::SPACE_SM));
        let ends = |id: &str| row().child(ds::geom::anchor(id)).children((!r.sent).then(|| ds::cap("report-cancel-ruler", None, tr("Cancel"), theme::PANEL, false)));
        let whole = ends(WHOLE).children((!r.sent).then(|| ds::key("report-community-ruler", tr("See Community Feedbacks"))));
        let whole = whole.child(div()).child(ds::cap("report-send-ruler", None, word, theme::ACCENT, false));
        let ends = ends(ENDS).child(div()).child(ds::cap("report-send-ruler-end", None, word, theme::ACCENT, false));
        let rulers = div().absolute().invisible().flex().flex_col().items_start().child(whole).child(ends);
        let width = |id: &str| ds::geom::get(id).map(|b| f32::from(b.size.width));
        let (apart, stacked) = folds(width(FOOT), width(WHOLE), width(ENDS));
        let foot = div().relative().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::geom::anchor(FOOT)).child(rulers);
        let (above, beside) = if apart { (community, None) } else { (None, community) };
        let line = row().children(cancel).children(beside).child(div().flex_1());
        match stacked {
            true => foot.children(above.map(|k| row().child(k))).child(line).child(commit.w_full()),
            false => foot.children(above.map(|k| row().child(k))).child(line.child(commit)),
        }
    }
}

/// The report's foot and its keys laid unseen: on one line, and Cancel and Send alone.
const FOOT: &str = "report-foot";
const WHOLE: &str = "report-foot-whole";
const ENDS: &str = "report-foot-ends";

/// Whether the foot, `room` wide, lays its added key on a line of its own, its keys on one line `whole` wide, and its
/// commit on one of its own, Cancel and the commit `ends` wide; unmeasured, it lays one line.
fn folds(room: Option<f32>, whole: Option<f32>, ends: Option<f32>) -> (bool, bool) {
    let over = |keys: Option<f32>| matches!((room, keys), (Some(room), Some(keys)) if room < keys);
    (over(whole), over(ends))
}

#[cfg(test)]
mod tests {
    use super::folds;

    #[test]
    fn the_foot_folds_its_added_key_then_its_commit_as_its_room_narrows() {
        assert_eq!(folds(Some(400.0), Some(380.0), Some(200.0)), (false, false), "room for the three on one line");
        assert_eq!(folds(Some(360.0), Some(380.0), Some(200.0)), (true, false), "the community's key takes a line above");
        assert_eq!(folds(Some(180.0), Some(380.0), Some(200.0)), (true, true), "and Send one of its own under the rest");
        // Twin: a foot read as wide as its keys would never fold.
        assert_ne!(folds(Some(360.0), Some(380.0), Some(200.0)), (false, false));
        assert_eq!(folds(None, Some(380.0), Some(200.0)), (false, false), "unmeasured, one line");
    }
}
