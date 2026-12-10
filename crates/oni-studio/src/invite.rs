//! The export's invitation, as the app's: once photos are written, a quiet line beside the notice offers the hashtag,
//! ONI's Instagram, or to hide it for good, which Settings' Sharing brings back.

use gpui::{AnyElement, Context, div, prelude::*};
use crate::theme::px;
use oni_engine::welcome::{INSTAGRAM, MADE_WITH};
use oni_engine::preferences::{self as keys, Preferences};
use oni_i18n::tr;

use crate::ds::{Height, Tone, key_as};
use crate::studio::Studio;
use crate::theme::{self, c};

/// The notice the invitation stands beside, gone once another replaces it, and whether its tag was copied.
#[derive(Default)]
pub struct Invite {
    under: Option<String>,
    copied: bool,
}

impl Studio {
    /// Photos written: the invitation laid beside the notice now shown, unless Settings hides it.
    pub fn invite(&mut self) {
        if Preferences::load(&self.support).export_invite() {
            self.export_sheet.invite = Invite { under: self.notice.clone(), copied: false };
        }
    }

    /// Whether the invitation shows: beside the notice it was laid by, until another replaces it.
    pub fn invite_shown(&self) -> bool {
        let under = &self.export_sheet.invite.under;
        under.is_some() && *under == self.notice
    }

    pub fn invite_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let invite = &self.export_sheet.invite;
        if !self.invite_shown() {
            return None;
        }
        let line = tr("Post your photos on Instagram with {}, we'd love to see them.").replace("{}", MADE_WITH);
        let copy = key_as("invite-copy", if invite.copied { tr("Copied") } else { tr("Copy") }, Tone::Keycap, Height::Small).on_click(cx.listener(|this, _e, _w, cx| {
            oni_engine::system::set_text(MADE_WITH);
            this.export_sheet.invite.copied = true;
            cx.notify();
        }));
        let instagram = key_as("invite-instagram", tr("Open Instagram"), Tone::Keycap, Height::Small).on_click(|_e, _w, _cx| oni_engine::system::open_url(INSTAGRAM));
        let hide = key_as("invite-hide", tr("Don't Show Again"), Tone::Keycap, Height::Small).on_click(cx.listener(|this, _e, _w, cx| this.flip_invite(0, cx)));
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
