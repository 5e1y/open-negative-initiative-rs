//! Report a Bug or Give Feedback: a message and, unless the hand takes it off, the diagnostic log sealed
//! to the maintainers' key on this computer, posted to the site off this thread; a failure stays on the sheet.

use crate::ds::text_field::{Edited, Field};
use crate::ds::theme::{self, px};
use crate::ds::{self, Height, Tone};
use crate::studio::Studio;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, SharedString};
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
        let field = cx.new(|cx| Field::lines("", SharedString::from(tr("Report a Bug or Give Feedback")), 6, window, cx));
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
        let message: String = field.read(cx).text().chars().take(report::MESSAGE_LIMIT).collect();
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
        let mut card = ds::sheet().w(px(theme::NOTICE_WIDTH)).id("report-card").child(ds::title(title));
        let commit_word = if r.sent { tr("Done") } else if r.sending { tr("Sending…") } else { tr("Send") };
        let can = r.sent || (!r.sending && !field.read(cx).text().is_empty());
        let commit = ds::key_as("report-send", commit_word, Tone::Accent, Height::Regular).when(!can, |k| k.opacity(theme::DISABLED));
        let commit = commit.when(can, |k| k.on_click(cx.listener(|this, _e, _w, cx| if this.report.sent { this.close_report(cx) } else { this.send_report(cx) })));
        let mut foot = div().flex().items_center().gap(px(theme::SPACE_SM));
        if r.sent {
            card = card.child(ds::note(tr("Your message is on its way to the people who make ONI. It shows with the others on GitHub, where you can follow it."), false));
        } else {
            let log = ds::switch("report-log", tr("Encrypted diagnostic log, readable by ONI's maintainers only"), !r.without_log);
            let log = log.on_click(cx.listener(|this, _e, _w, cx| {
                this.report.without_log = !this.report.without_log;
                cx.notify();
            }));
            let cancel = ds::key("report-cancel", tr("Cancel")).on_click(cx.listener(|this, _e, _w, cx| this.close_report(cx)));
            let community = ds::key_as("report-community", tr("See Community Feedbacks"), Tone::Bare, Height::Regular).on_click(|_e, _w, _cx| system::open_url(report::ISSUES));
            foot = foot.child(cancel).child(community);
            card = card
                .child(ds::note(tr("Your message and the app's version become a public issue on GitHub, so leave out anything personal. The log is encrypted on this computer before it leaves."), false))
                .child(field)
                .child(log)
                .children(r.failure.clone().map(|f| ds::note(f, true)));
        }
        let card = card.child(foot.child(div().flex_1()).child(commit)).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(crate::ds::veil("report-veil", card).into_any_element())
    }
}
