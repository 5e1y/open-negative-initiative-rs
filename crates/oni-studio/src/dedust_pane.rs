//! De-dust's pane, as the app lays it: Automatic, the Sensitivity with DETECT and REMOVE, then Dust & Scratches, the
//! brush and the patches laid.

use crate::ds::{self, Height, Tone};
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{Context, Div, FontWeight, ParentElement, StatefulInteractiveElement, Styled, div, px};
use oni_i18n::tr;
use oni_params::{Mode, Tab};

impl Studio {
    pub fn dedust_pane(&self, cx: &Context<Self>) -> Div {
        let Some(m) = oni_params::mode::riding(Tab::Dedust) else { return div() };
        let auto = section("Automatic").children(self.finder_block(m, cx));
        let dust = section("Dust & Scratches").children(self.brush_row(m, cx)).children(self.laid_list(m, cx));
        div().flex().flex_col().child(auto).child(dust)
    }

    /// The brush's size between `−` and `+`, for a mode that paints.
    pub fn brush_row(&self, m: &'static dyn Mode, cx: &Context<Self>) -> Option<Div> {
        m.brush_sizes()?;
        let size = |glyph: &'static str, by: f64| {
            let key = ds::key_as(format!("brush-{glyph}"), glyph, Tone::Keycap, Height::Small).w(px(theme::KEY_SMALL)).px_0();
            key.on_click(cx.listener(move |this, _e, _w, cx| this.resize_brush(by, cx)))
        };
        let readout = div().text_color(c(theme::TEXT_SECONDARY)).child(format!("{:.0} px", self.prefs.brush));
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE));
        let row = row.child(div().flex_1().text_color(c(theme::TEXT)).child(tr("Brush size"))).child(readout);
        Some(row.child(size("−", -crate::studio::BRUSH_STEP)).child(size("+", crate::studio::BRUSH_STEP)))
    }
}

/// A section of a tool's pane: its title with its help mark, no fold, a rule under it.
fn section(title: &'static str) -> Div {
    let words = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(tr(title));
    let help = crate::helps::note(title).map(|n| ds::help_mark(format!("help-{title}"), n.into()));
    let head = div().flex().items_center().gap(px(theme::SPACE_SM)).min_h(px(theme::MINI_KEY)).child(words).children(help);
    div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head)
}
