//! Report a Bug or Give Feedback, as the app's: a message and, unless the hand takes it off, the diagnostic log sealed
//! to the maintainers' key on this computer, posted to the site off this thread; a failure stays on the sheet.

use crate::ds::{self, Height, Tone};
use crate::field::Field;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, AppContext, Context, Entity, Focusable, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use oni_engine::{report, system, timing, web};
use oni_i18n::tr;

#[derive(Default)]
pub struct Report {
    message: Option<Entity<Field>>,
    without_log: bool,
    sending: bool,
    sent: bool,
    failure: Option<String>,
}

impl Studio {
    pub fn open_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| Field::lines("", SharedString::from(tr("Report a Bug or Give Feedback")), 6, window, cx));
        window.focus(&field.focus_handle(cx), cx);
        self.report = Report { message: Some(field), ..Default::default() };
        cx.notify();
    }

    pub fn close_report(&mut self, cx: &mut Context<Self>) {
        self.report = Report::default();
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
        cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _ = this.update(cx, |this, cx| {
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

    /// The sheet while it is open: the message and the log's switch, or the thanks once sent.
    /// Whether the report's sheet is open.
    pub fn report_open(&self) -> bool {
        self.report.message.is_some()
    }

    /// The message typed in the report's sheet, while it is open.
    pub fn report_message(&self, cx: &gpui::App) -> Option<String> {
        self.report.message.as_ref().map(|f| f.read(cx).text().to_string())
    }

    pub fn report_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let field = self.report.message.clone()?;
        let r = &self.report;
        let title = if r.sent { tr("Thank You") } else { tr("Report a Bug or Give Feedback") };
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(title);
        let mut card = ds::sheet().id("report-card").child(head);
        if r.sent {
            let done = ds::key_as("report-done", tr("Done"), Tone::Lit, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.close_report(cx)));
            card = card
                .child(ds::caption(tr("Your message is on its way to the people who make ONI. It shows with the others on GitHub, where you can follow it.")))
                .child(div().flex().justify_end().child(done));
        } else {
            let log = ds::switch("report-log", tr("Encrypted diagnostic log, readable by ONI's maintainers only"), !r.without_log);
            let log = log.on_click(cx.listener(|this, _e, _w, cx| {
                this.report.without_log = !this.report.without_log;
                cx.notify();
            }));
            let community = ds::key_as("report-community", tr("See Community Feedbacks"), Tone::Bare, Height::Regular).on_click(|_e, _w, _cx| system::open_url(report::ISSUES));
            let cancel = ds::key("report-cancel", tr("Cancel")).on_click(cx.listener(|this, _e, _w, cx| this.close_report(cx)));
            let send = if r.sending { ds::key("report-send", tr("Sending…")) } else { ds::key_as("report-send", tr("Send"), Tone::Lit, Height::Regular) };
            let send = send.on_click(cx.listener(|this, _e, _w, cx| this.send_report(cx)));
            let foot = div().flex().items_center().gap(px(theme::SPACE_SM)).child(community).child(div().flex_1()).child(cancel).child(send);
            card = card
                .child(ds::caption(tr("Your message and the app's version become a public issue on GitHub, so leave out anything personal. The log is encrypted on this computer before it leaves.")))
                .child(field)
                .child(log)
                .children(r.failure.clone().map(|f| ds::note(f, true)))
                .child(foot);
        }
        let card = card.on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let veil = div().id("report-veil").absolute().inset_0().flex().items_center().justify_center().p(px(theme::SPACE_MD)).bg(c(theme::VEIL));
        Some(veil.child(card).into_any_element())
    }
}

