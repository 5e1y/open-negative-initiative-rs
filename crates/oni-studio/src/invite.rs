//! The export's invitation, as the app's: once photos are written, a quiet line beside the notice offers the hashtag,
//! ONI's Instagram, or to hide it for good, which Settings' Sharing brings back.

use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};
use oni_engine::welcome::{INSTAGRAM, MADE_WITH};
use oni_engine::preferences::{self as keys, Preferences};
use oni_i18n::tr;

use crate::studio::Studio;
use crate::theme::{self, c};

/// The notice the invitation stands beside, gone once another replaces it, and whether its tag was copied.
#[derive(Default)]
pub struct Invite {
    under: Option<String>,
    copied: bool,
}

fn key(id: &'static str, label: &str) -> gpui::Stateful<gpui::Div> {
    let key = div().id(id).h(px(22.0)).px(px(theme::SPACE_SM)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
    let key = key.text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(label.to_string());
    key.child(crate::geom::probe(id))
}

impl Studio {
    /// Photos written: the invitation laid beside the notice now shown, unless Settings hides it.
    pub fn invite(&mut self) {
        if Preferences::load(&self.support).export_invite() {
            self.export_sheet.invite = Invite { under: self.notice.clone(), copied: false };
        }
    }

    pub fn invite_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let invite = &self.export_sheet.invite;
        if invite.under.is_none() || invite.under != self.notice {
            return None;
        }
        let line = tr("Post your photos on Instagram with {}, we'd love to see them.").replace("{}", MADE_WITH);
        let copy = key("invite-copy", if invite.copied { tr("Copied") } else { tr("Copy") }).on_click(cx.listener(|this, _e, _w, cx| {
            oni_engine::system::set_text(MADE_WITH);
            this.export_sheet.invite.copied = true;
            cx.notify();
        }));
        let instagram = key("invite-instagram", tr("Open Instagram")).on_click(|_e, _w, _cx| oni_engine::system::open_url(INSTAGRAM));
        let hide = key("invite-hide", tr("Don't Show Again")).on_click(cx.listener(|this, _e, _w, cx| this.flip_invite(0, cx)));
        let row = div().flex().items_center().gap(px(theme::SPACE_XS)).child(div().text_color(c(theme::TEXT_TERTIARY)).child(line));
        Some(row.child(copy).child(instagram).child(hide).into_any_element())
    }

    /// Settings' Sharing switch and the invitation's Don't Show Again, one preference.
    pub fn flip_invite(&mut self, _: usize, cx: &mut Context<Self>) {
        let shown = Preferences::load(&self.support).export_invite();
        let _ = Preferences::load(&self.support).set(keys::EXPORT_INVITE_HIDDEN, shown.into());
        if shown {
            self.export_sheet.invite.under = None;
        }
        cx.notify();
    }
}
