//! The export's invitation: once photos are written, a card above the notice offers the hashtag, ONI's Instagram, or
//! to hide it for good, which Settings' Sharing brings back.

use gpui::{AnyElement, Context, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::welcome::{INSTAGRAM, MADE_WITH};
use oni_engine::preferences::{self as keys, Preferences};
use oni_i18n::tr;

use crate::ds::{Height, Tone, key_as};
use crate::studio::Studio;
use crate::ds::theme::{self, c};

/// Whether the invitation's tag was copied; the notice keeps which of its notices it stands over.
#[derive(Default)]
pub struct Invite {
    copied: bool,
}

impl Studio {
    /// Photos written: the invitation laid beside the notice now shown, unless Settings hides it.
    pub fn invite(&mut self) {
        if Preferences::load(&self.support).export_invite() {
            self.export.sheet.invite = Invite { copied: false };
            self.notice.invite();
        }
    }

    /// Whether the invitation shows: over the notice it was laid by, for half its stay, until another replaces it.
    pub fn invite_shown(&self) -> bool {
        self.notice.invited()
    }

    pub fn invite_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let invite = &self.export.sheet.invite;
        if !self.invite_shown() {
            return None;
        }
        let line = tr("Post your photos on Instagram with {}, we'd love to see them.").replace("{}", MADE_WITH);
        let copy = key_as("invite-copy", if invite.copied { tr("Copied") } else { tr("Copy") }, Tone::Keycap, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| {
            oni_engine::system::set_text(MADE_WITH);
            this.export.sheet.invite.copied = true;
            cx.notify();
        }));
        let instagram = key_as("invite-instagram", tr("Open Instagram"), Tone::Keycap, Height::Regular).on_click(|_e, _w, _cx| oni_engine::system::open_url(INSTAGRAM));
        let hide = key_as("invite-hide", tr("Don't Show Again"), Tone::Keycap, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.flip_invite(0, cx)));
        // The hashtag first and largest, its line, then its keys at the notice's size.
        let tag = div().font_family(crate::wrapped::view::DISPLAY).font_weight(gpui::FontWeight::BLACK).text_size(px(theme::HEADLINE_SIZE));
        let tag = tag.line_height(px(theme::HEADLINE_LINE)).text_color(c(theme::TEXT)).child(MADE_WITH);
        let keys = div().flex().flex_wrap().gap(px(theme::SPACE_SM)).child(copy).child(instagram).child(hide);
        let column = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(tag).child(crate::ds::note(line, false)).child(keys);
        Some(column.into_any_element())
    }

    /// Settings' Sharing switch and the invitation's Don't Show Again, one preference, written through Settings' own.
    pub fn flip_invite(&mut self, _: usize, cx: &mut Context<Self>) {
        let prefs = self.preferences();
        let shown = prefs.export_invite();
        let _ = prefs.set(keys::EXPORT_INVITE_HIDDEN, shown.into());
        if shown {
            self.notice.uninvite();
        }
        cx.notify();
    }
}
