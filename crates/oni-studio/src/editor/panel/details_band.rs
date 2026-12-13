//! The Details tab's band over the panel, in the histogram's place: the photo's full resolution about the view's centre
//! at 150 % or 200 %, so a radius is judged in the file's own pixels, its ratio's badge switching one for the other.

use crate::editor::canvas::Band;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Bounds, Context, div, point, prelude::*, size};
use crate::ds::theme::px;
use oni_engine::loupe;

pub struct DetailsBand {
    pub ratio: f64,
    /// The loupe's picture and the photo it was read on.
    pub shown: Option<(String, Band)>,
}

impl Default for DetailsBand {
    fn default() -> Self {
        DetailsBand { ratio: loupe::REST, shown: None }
    }
}

impl Studio {
    /// The loupe the renders lay while Details shows one photo and no hand moves a value: a drag renders the canvas alone.
    pub fn loupe_wanted(&self) -> Option<((f64, f64), f64)> {
        if self.editor.tab != oni_params::Tab::Details || self.editor.panel.drag.is_some() || self.together() {
            return None;
        }
        let scale = f64::from(self.size.get().1);
        let drawable = (f64::from(theme::PANEL_WIDTH) * scale, f64::from(crate::editor::histogram::HEIGHT) * scale);
        Some((drawable, self.editor.panel.details.ratio))
    }

    /// What a render's landing hands the panel before the canvas shows it: the loupe's band, the levels' count, and
    /// whether the open photo's file names its colour profile.
    pub fn landing(&mut self, l: &mut crate::editor::canvas::Landed, cx: &mut Context<Self>) {
        if let Some(band) = l.loupe.take() {
            self.editor.panel.details.shown = Some((l.path.clone(), band));
        }
        if let Some(h) = l.levels.take() {
            self.levels_counted(h, cx);
        }
        if l.path == self.path() && self.prefs.undeclared != l.undeclared {
            self.prefs.undeclared = l.undeclared;
        }
        cx.notify();
    }

    /// The loupe's picture while it shows the photo open alone: another photo's never stands in until this one's lands.
    pub fn loupe_shown(&self) -> Option<&Band> {
        self.editor.panel.details.shown.as_ref().filter(|(of, _)| of == self.path() && !self.together()).map(|(_, band)| band)
    }

    /// The band: the loupe's picture centred, its ratio's badge at its top right; photos open together leave it
    /// empty, its badge greyed, as it reads one photo's pixels.
    pub fn details_band(&self, cx: &Context<Self>) -> AnyElement {
        let alone = !self.together();
        let shown = self.loupe_shown().cloned();
        let picture = gpui::canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let Some((buffer, (w, h), m)) = shown.clone() else { return };
                let s = window.scale_factor();
                // The photo lies on the screen's own pixels.
                let laid = size(gpui::px(w as f32 * m as f32 / s), gpui::px(h as f32 * m as f32 / s));
                let at = point(bounds.center().x - laid.width / 2.0, bounds.center().y - laid.height / 2.0);
                buffer.paint(window, Bounds { origin: at, size: laid });
            },
        );
        let badge = div().id("loupe-ratio").absolute().top(px(theme::SPACE_SM)).right(px(theme::SPACE_SM)).px(px(theme::SPACE_SM)).h(px(22.0));
        let badge = badge.flex().items_center().rounded(theme::radius_badge()).bg(c(crate::ds::marks::OVERLAY)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::WHITE));
        let ratio = oni_params::readout::number(self.editor.panel.details.ratio * 100.0, 0, false, oni_params::Unit::Percent);
        let badge = badge.child(ratio).child(crate::ds::geom::probe("loupe-ratio".to_string()));
        let badge = if alone {
            badge.cursor_pointer().on_click(cx.listener(|this, _e, _w, cx| {
                this.editor.panel.details.ratio = loupe::toggled(this.editor.panel.details.ratio);
                this.offer();
                cx.notify();
            }))
        } else {
            use crate::ds::tip::Told;
            badge.opacity(theme::DISABLED).told(oni_i18n::tr("Select one photo to see it at full resolution"))
        };
        let band = div().relative().h(px(crate::editor::histogram::HEIGHT)).flex_none().overflow_hidden().bg(c(theme::CANVAS));
        band.child(picture.size_full()).child(badge).child(crate::ds::geom::probe("loupe-band".to_string())).into_any_element()
    }
}
