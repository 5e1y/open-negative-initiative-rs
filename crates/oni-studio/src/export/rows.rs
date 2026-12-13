//! The export column's rows that read the file to be written: the JPEG quality's slider, the file's width and height,
//! and the notes saying what a space is for and where the photos were edited.

use crate::ds::{self, Told};
use crate::export::sheet::QUALITY_TRACK;
use crate::export::profiles::trouble;
use crate::ds::rail::{self, Rail};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, SharedString, div, prelude::*};
use crate::ds::theme::px;
use oni_colour::Space;
use oni_export::resize::Resize;
use oni_i18n::tr;

/// A width or height's box, as wide as five digits.
const SIZE_BOX: f32 = 64.0;
/// The room the space's notes keep, two lines for its purpose and three for where the photos were edited, so a tab or
/// a preset changes words and never moves what follows.
const PURPOSE_ROOM: f32 = 36.0;
const EDITED_ROOM: f32 = 54.0;

/// What each space is for, the four built-in ones in their tabs' order then a profile.
fn purposes() -> [&'static str; 5] {
    [
        tr("Web and social networks: what every screen and app reads."),
        tr("Recent phones, tablets and Apple screens: richer reds and greens."),
        tr("Print labs and photo printers: richer cyans and greens."),
        tr("Home printing through the printer's own profile: holds nearly every colour. TIFF 16-bit only."),
        tr("An ICC profile for a paper or a lab's printer."),
    ]
}

impl Studio {
    /// The quality's row: its label and readout, `−`, the rail, `+`.
    pub(crate) fn quality_row(&self, cx: &Context<Self>) -> AnyElement {
        let (readout, at) = self.quality_shown();
        let key = |up: bool| {
            let by = if up { 1.0 } else { -1.0 };
            rail::nudge(QUALITY_TRACK, up).on_click(cx.listener(move |this, _e, _w, cx| this.quality_step(by, cx)))
        };
        let track = rail::rail(QUALITY_TRACK, Rail { at: oni_params::Shown::Same(at), rest: Vec::new(), levels: Vec::new(), ground: None });
        let track = track.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.press_track(QUALITY_TRACK, e, cx)));
        let value = rail::value(QUALITY_TRACK, readout.into());
        rail::row(QUALITY_TRACK, SharedString::from(tr("Quality")), value, key(false), track, key(true)).into_any_element()
    }

    /// The file's width × height, and the key laying Full Resolution again once either is typed.
    pub(crate) fn size_row(&self, resize: Resize, cx: &Context<Self>) -> Div {
        let fields = self.export.sheet.fields.as_ref();
        let field = |i: usize| div().w(px(SIZE_BOX)).flex_none().children(fields.map(|f| f[i].clone()));
        let times = div().text_size(px(theme::BODY_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child("×");
        let boxes = div().h(px(theme::WELL)).px(px(theme::SPACE_MD)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        let boxes = boxes.flex().items_center().gap(px(theme::SPACE_XS)).child(field(0)).child(times).child(field(1));
        let full = (resize != Resize::Full).then(|| {
            let key = ds::mini("full-size", Some("history"), None, true).told(tr("Full Resolution"));
            key.on_click(cx.listener(|this, _e, _w, cx| this.full_size(0, cx)))
        });
        div().flex().items_center().gap(px(theme::SPACE_SM)).child(boxes).children(full)
    }

    /// What stops the profile, the profile still to choose, or what the space is for; then the space the photos were
    /// edited in.
    pub(crate) fn space_notes(&self, space: &Space) -> Div {
        let pending = self.export.sheet.profiles.pending && !matches!(space, Space::Profile(_));
        let trouble = match space {
            Space::Profile(chosen) => trouble(chosen, self.export.sheet.profiles.installed()),
            _ => None,
        };
        let purpose = match (trouble, Space::BUILT_IN.iter().position(|s| s == space)) {
            (Some(trouble), _) => trouble.to_string(),
            _ if pending => oni_i18n::tr!("Until a profile is chosen, the picture stays in {space}.", space = space.title()),
            (None, Some(i)) => purposes()[i].to_string(),
            (None, None) => purposes()[4].to_string(),
        };
        let edited = self.export.sheet.edited_in.as_ref().map(|edited_in| {
            let (title, batch) = (edited_in.title(), self.export_targets().len() > 1);
            match (edited_in == space, batch) {
                (true, false) => oni_i18n::tr!("This photo was edited in {edited}, the space the export writes.", edited = title),
                (true, true) => oni_i18n::tr!("These photos were edited in {edited}, the space the export writes.", edited = title),
                (false, false) => oni_i18n::tr!(
                    "This photo was edited in {edited}. The canvas and this preview now show it in the space the export writes.",
                    edited = title
                ),
                (false, true) => oni_i18n::tr!(
                    "These photos were edited in {edited}. The canvas and these previews now show them in the space the export writes.",
                    edited = title
                ),
            }
        });
        let purpose = ds::note(purpose, false).min_h(px(PURPOSE_ROOM));
        let edited = edited.map(|e| ds::note(e, false).min_h(px(EDITED_ROOM)));
        div().flex().flex_col().gap(px(theme::SPACE_MD)).child(purpose).children(edited)
    }
}
