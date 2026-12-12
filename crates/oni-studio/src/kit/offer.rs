//! The Lens DB while the Kit is not linked: offered with what joining it gives and costs, nothing, said plainly; the
//! browser awaited while a sign-in runs; and Settings' page of it.

use crate::ds::{self, Height, Told, Tone};
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use crate::kit::mark::{mark, pair};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use oni_i18n::{marked, tr};

/// What the alliance gives or promises, each after a check.
pub fn promises() -> [&'static str; 6] {
    [
        marked("Import your Kit from The Lens DB"),
        marked("Track your camera collection"),
        marked("Fill your photos' EXIF with ease"),
        marked("Free: two independent projects, no ads"),
        marked("Your photos never leave your computer"),
        marked("Disconnect at any time in Settings"),
    ]
}

impl Studio {
    /// Signed out: the two projects side by side, what joining gives, then Connect and Create an Account across the
    /// column; Connect asks the browser for the sign-in.
    pub(crate) fn kit_offer(&self, cx: &Context<Self>) -> Div {
        let lead = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_center();
        let lead = lead.child(tr("ONI partners with The Lens DB, an open, community-edited database of more than 12,000 cameras and lenses."));
        let promise = |words: &'static str| {
            let check = div().pt(px(theme::SPACE_XXS)).flex_none().child(icon("check", theme::KIT_BULLET, theme::TEXT_SECONDARY));
            div().flex().gap(px(theme::SPACE_SM)).child(check).child(ds::note(tr(words), false).flex_1().min_w_0())
        };
        let promises = div().flex().flex_col().gap(px(theme::SPACE_XS)).pb(px(theme::SPACE_SM)).children(promises().map(promise));
        let connect = ds::key_as("kit-connect", tr("Connect The Lens DB"), Tone::Accent, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(false, cx)));
        let account = ds::key_as("kit-sign-up", tr("Create an Account"), Tone::Keycap, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(true, cx)));
        let offer = div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::KIT_OFFER_INSET)).py(px(theme::SPACE_MD));
        let offer = offer.child(div().pb(px(theme::SPACE_SM)).child(pair(cx))).child(lead).child(promises).children(self.kit_caution());
        offer.child(connect).child(account)
    }

    /// Signed in in the browser: what to do there, and Cancel.
    pub(crate) fn kit_waiting(&self, cx: &Context<Self>) -> Div {
        let cancel = ds::key_as("kit-cancel-sign-in", tr("Cancel"), Tone::Keycap, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_cancel(cx)));
        let said = tr("Sign in to The Lens DB, then authorize ONI. A new account confirms its e-mail first: open the link on this computer, not on a phone. ONI waits 15 minutes.");
        let waiting = div().flex().flex_col().items_start().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD));
        let waiting = waiting.child(mark("kit-waiting-mark", (theme::TLDB_MARK, theme::LABEL_SIZE), None, cx)).child(ds::title(tr("Finish in Your Browser")));
        waiting.children(self.kit_caution()).child(ds::note(said, false)).child(div().flex().child(cancel))
    }

    /// The Lens DB's gift in the welcome, under its words: Connect while signed out, the browser awaited with Cancel, or
    /// who is connected, with why a sign-in stopped as the Kit says it.
    pub(crate) fn kit_gift(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let says = |words: String| div().font_family(theme::FAMILY).text_size(px(theme::TITLE_SIZE)).text_color(c(theme::brand::INK_SOFT)).child(words);
        let mut gift: Vec<AnyElement> = Vec::new();
        if self.kit.waiting() {
            let cancel = ds::flat("welcome-kit-cancel", None, tr("Cancel"), false, true).on_click(cx.listener(|s, _e, _w, cx| s.kit_cancel(cx)));
            gift.push(says(tr("Finish in Your Browser").to_string()).into_any_element());
            gift.push(div().flex().child(cancel).into_any_element());
        } else if !self.kit.linked() {
            let connect = ds::cap("welcome-kit-connect", None, tr("Connect The Lens DB"), theme::KEYCAP, true).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(false, cx)));
            gift.push(div().flex().child(connect).into_any_element());
        }
        gift.extend(self.kit_caution().map(IntoElement::into_any_element));
        if self.kit.linked() && !self.kit.waiting() {
            let account = self.kit.kept.account.clone().unwrap_or_default();
            gift.push(says(tr("Connected as {}").replace("{}", &account)).into_any_element());
        }
        gift
    }

    /// Why the Kit shown may be behind the service, in the caution's ink wherever the Kit is shown.
    pub(crate) fn kit_caution(&self) -> Option<Div> {
        (!self.kit.note.is_empty()).then(|| ds::note(self.kit.note.clone(), true))
    }

    /// Settings' The Lens DB: its credited mark, who is connected, and the key that changes it; Connect closes Settings
    /// first, as the sign-in goes on in the browser and the Kit's column.
    pub fn lens_db(&self, cx: &Context<Self>) -> AnyElement {
        let kit = &self.kit;
        let (said, key) = if kit.waiting() {
            (tr("Waiting for your browser to finish signing in.").to_string(), None)
        } else if kit.linked() {
            let account = kit.kept.account.clone().unwrap_or_default();
            let said = tr("Connected as {}: your Kit fills the camera and the lens of your exports.").replace("{}", &account);
            let disconnect = ds::key("tldb-disconnect", tr("Disconnect")).told(tr("Signs ONI out of The Lens DB; your Kit stays there"));
            (said, Some(disconnect.on_click(cx.listener(|s, _e, _w, cx| s.kit_disconnect(cx)))))
        } else {
            let connect = ds::key("tldb-connect", tr("Connect The Lens DB")).on_click(cx.listener(|s, _e, _w, cx| {
                s.settings_sheet.open = false;
                s.kit_connect(false, cx);
            }));
            (tr("Not connected: your Kit shows where nothing is picked in the archive.").to_string(), Some(connect))
        };
        let credit = mark("tldb-mark", (theme::TLDB_MARK, theme::LABEL_SIZE), Some(tr("Catalogue provided by")), cx);
        let column = div().flex().flex_col().items_start().gap(px(theme::SPACE_SM)).child(credit);
        column.child(ds::note(said, false)).children(key).into_any_element()
    }
}
