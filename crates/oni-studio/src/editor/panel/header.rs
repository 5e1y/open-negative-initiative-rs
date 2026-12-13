//! The panel's head: its panes' tabs, the first naming where a digital photo came from, and the History's key beside
//! them; a canvas tool's name and its two ways out in their place, the name over the keys where one line is too narrow.

use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, geom};
use crate::studio::Studio;
use gpui::{AnyElement, App, Context, FontWeight, IntoElement, div, prelude::*};
use oni_i18n::{marked, tr};
use oni_params::Tab;

/// The History's key, a glyph on no face.
const HISTORY: f32 = 32.0;

impl Studio {
    /// Roll, Colour and Details with the History's key beside them; a canvas tool's title and DONE in their place.
    pub(super) fn tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).border_b_1().border_color(c(theme::SEPARATOR));
        let (glyph, help) = match self.editor.history.shown {
            true => ("archive-open", marked("Hide the History")),
            false => ("archive", marked("Show the History")),
        };
        let history = div().id("history").size(px(HISTORY)).flex_none().flex().items_center().justify_center().rounded(theme::radius_badge()).cursor_pointer();
        let history = history.hover(|s| s.bg(c(theme::HAND))).child(icon(glyph, theme::ICON, theme::TEXT_SECONDARY)).child(geom::probe("history"));
        let history = history.told(tr(help)).on_click(cx.listener(|this, _e, _w, cx| this.toggle_history(cx)));
        if self.editor.tab.is_tool() {
            return row.child(self.mode_head(cx)).child(history);
        }
        const TABS: [Tab; 3] = [Tab::Roll, Tab::Colour, Tab::Details];
        let photos = self.store.lives();
        let tabs = TABS.into_iter().map(|tab| {
            let label = oni_params::shown::shared(photos.iter().map(|s| tab.label_on(s))).unwrap_or(tab.name());
            let item = ds::segment(format!("tab-{}", tab.name()), tr(label), self.editor.tab == tab);
            item.on_click(cx.listener(move |this, _e, _w, cx| this.tab_to(tab, cx)))
        });
        let taken = TABS.iter().position(|t| *t == self.editor.tab);
        let tabs = self.keyed(ds::segmented().flex_1().children(tabs), "panel-tabs", vec![true; 3], taken, |this, i, _w, cx| this.tab_to(TABS[i], cx), cx);
        row.child(tabs).child(history)
    }

    /// The tool's name and its help, Cancel and DONE at their right, or under it sharing their line where the three
    /// overrun the head.
    fn mode_head(&self, cx: &Context<Self>) -> AnyElement {
        let crop = self.editor.tab == Tab::Crop;
        let (id, leave, puts_back) = match crop {
            true => ("crop", marked("Leave Crop"), marked("Puts back the crop this photo had when Crop opened, and leaves.")),
            false => ("dedust", marked("Leave De-dust"), marked("Puts back the corrections this photo had when De-dust opened, and leaves.")),
        };
        let (name, done, cancel) = (tr(self.editor.tab.name()), tr("Done"), tr("Cancel"));
        let note = crop.then(|| crate::help::notes::mark("crop-help", "Crop", Some("crop"))).flatten();
        let stacked = overruns(cx, name, note.is_some(), [cancel, done]);
        let done = ds::cap(format!("{id}-done"), None, done, theme::ACCENT, true).told(tr(leave));
        let done = done.on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(false, cx)));
        let cancel = ds::cap(format!("{id}-cancel"), None, cancel, theme::KEYCAP, true).told(tr(puts_back));
        let cancel = cancel.on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(true, cx)));
        let title = div().flex().items_center().gap(px(theme::SPACE_SM)).min_w_0().child(ds::title(name)).children(note);
        let head = div().flex_1().min_w_0().flex().gap(px(theme::SPACE_SM)).child(geom::probe("mode-head"));
        match stacked {
            true => head.flex_col().child(title).child(ds::button_group([cancel, done])),
            false => head.items_center().child(title.flex_1()).child(cancel).child(done),
        }
        .into_any_element()
    }
}

/// Whether a tool's `name`, its help mark where `noted`, and its two keys overrun one line of the head, the History's
/// key beside them.
fn overruns(cx: &App, name: &str, noted: bool, keys: [&str; 2]) -> bool {
    let room = theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD - HISTORY - theme::SPACE_SM;
    let title = width(cx, name, crate::wrapped::view::DISPLAY, theme::HEADING_SIZE, FontWeight::BLACK);
    let mark = if noted { theme::SPACE_SM + theme::HELP_MARK } else { 0.0 };
    let key = |w: &str| theme::CAP_HEIGHT.max(width(cx, &w.to_uppercase(), theme::FAMILY, theme::CAPTION_SIZE, FontWeight::BOLD).ceil() + 2.0 * theme::CAP_PAD);
    title + mark + keys.iter().map(|k| theme::SPACE_SM + key(k)).sum::<f32>() > room
}

/// The width `words` take set in `family` at `size` and `weight`, their glyphs' advances summed.
fn width(cx: &App, words: &str, family: &'static str, size: f32, weight: FontWeight) -> f32 {
    let system = cx.text_system();
    let font = system.resolve_font(&gpui::Font { weight, ..gpui::font(family) });
    words.chars().filter_map(|ch| system.advance(font, gpui::px(size), ch).ok()).map(|a| f32::from(a.width)).sum()
}
