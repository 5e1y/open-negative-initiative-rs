//! The centre's card, the gallery's grid or the editor's photo on the canvas's grey, and the status line under it: the
//! medals that rate what it shows, then what it says of it. The editor's card carries its band of keys and its Presets tab.

use crate::ds::icons::icon;
use crate::ds::{self, Told, mini};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::{tr, trn};
use oni_settings::Medal;

const PODIUM: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];

/// The card's ground: the canvas's grey, rounded on the column's ground.
pub fn card() -> Div {
    let card = div().relative().flex_1().min_h_0().bg(c(theme::CANVAS)).rounded(theme::radius_card()).overflow_hidden();
    card.child(ds::geom::anchor("card"))
}

/// What a space is for, in a few words beside its name; a profile's own name already says it.
fn hint(space: &oni_colour::Space) -> &'static str {
    let hints = [tr("web & social"), tr("phones & screens"), tr("print"), tr("wide print"), tr("paper")];
    hints[oni_colour::Space::BUILT_IN.iter().position(|s| s == space).unwrap_or(4)]
}

/// Small words of the status line.
fn small(words: impl Into<SharedString>, ink: u32) -> Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(ink)).whitespace_nowrap().child(words.into())
}

impl Studio {
    /// The gallery's heading: the ONI Trash, the project shown, or the folder of the photo at hand.
    pub fn gallery_title(&self) -> String {
        if self.gallery.trash_open {
            return tr("ONI Trash").to_string();
        }
        if let Some(p) = self.projects.showing.and_then(|id| self.projects.file.projects.iter().find(|p| p.id == id)) {
            return p.name.clone();
        }
        let folder = self.paths.get(self.index).and_then(|p| std::path::Path::new(p).parent().map(|f| f.to_string_lossy().into_owned()));
        folder.map(|f| oni_library::paths::name(&f)).unwrap_or_default()
    }

    /// The status line: Rating's medals, then what the card shows, or the thumbnails under way.
    pub fn status_line(&self, cx: &Context<Self>) -> Div {
        let line = div().h(px(theme::STATUS_HEIGHT + 2.0 * theme::SPACE_SM)).flex_none().flex().items_center().pl(px(theme::SPACE_LG)).pr(px(theme::SPACE_LG));
        let line = line.gap(px(theme::SPACE_LG)).overflow_hidden().when(!self.targets().is_empty(), |d| d.child(self.medal_keys(cx)));
        let shown = self.shown();
        let drawn = shown.iter().filter(|&&i| self.gallery.tiles.made(&self.paths[i])).count();
        if !self.editing && drawn < shown.len() {
            let readout = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XXS)).rounded(theme::radius_track()).bg(c(theme::CANVAS));
            let readout = readout.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT)).child(format!("{drawn}/{}", shown.len()));
            let busy = div().flex_1().flex().items_center().gap(px(theme::SPACE_SM)).child(small(tr("Creating thumbnails"), theme::TEXT_SECONDARY)).child(readout);
            return line.child(busy.child(div().flex_1().child(ds::progress(drawn as f32 / shown.len().max(1) as f32))));
        }
        if let Some((done, total)) = self.migrating.line {
            let words = oni_i18n::tr!("Bringing settings up to date: {done} of {total} folders", done = done, total = total);
            let busy = div().flex_1().flex().items_center().gap(px(theme::SPACE_SM)).child(small(words, theme::TEXT_SECONDARY));
            return line.child(busy.child(div().flex_1().child(ds::progress(if total > 0 { done as f32 / total as f32 } else { -1.0 }))));
        }
        let hint = self.status_hint().map(|h| div().ml_auto().flex_none().child(small(h, theme::TEXT_SECONDARY)));
        line.child(small(self.status_words(cx), theme::TEXT_SECONDARY)).children(hint)
    }

    /// Once a roll prepared opens on one frame alone, how to show every frame together; in the gallery, while the
    /// development pauses, that it does.
    pub fn status_hint(&self) -> Option<String> {
        if !self.editing {
            let paused = oni_engine::welcome::paused(oni_library::wrapped::day());
            return paused.then(|| tr("Development and new features are paused from Dec 15 to Jan 15.").into());
        }
        let alone = self.editing && !self.together() && self.prepare.landed.as_deref() == Some(self.path());
        let chord = format!("{}A", oni_engine::platform::keys(oni_engine::platform::Platform::THIS).command);
        alone.then(|| tr("Select All ({}) to edit the whole roll").replacen("{}", &chord, 1))
    }

    /// The open photo's name, place and size; in the gallery the photos shown or the count selected.
    fn status_words(&self, cx: &Context<Self>) -> String {
        if self.editing {
            let stem = std::path::Path::new(self.path()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (number, count) = self.place(self.index);
            let mut words = format!("{stem} · {}", oni_i18n::tr!("Frame {number} of {count}", number = number, count = count));
            if let Some((w, h)) = self.canvas.read(cx).shown.as_ref().map(|s| s.full) {
                words += &format!(" · {w:.0} × {h:.0}");
            }
            if self.store.kept() {
                words = format!("{words} · {}", tr("Settings saved"));
            }
            return words;
        }
        match self.selected.len() {
            0 => trn("{n} photo", "{n} photos", self.shown().len() as u64),
            n => trn("{n} selected", oni_i18n::marked("{n} selected"), n as u64),
        }
    }

    /// Rating: three medals that rate the open photo or the selection, the one it wears lit.
    fn medal_keys(&self, cx: &Context<Self>) -> Div {
        let targets = self.targets();
        let worn: Vec<Medal> = targets.iter().map(|p| self.gallery.medals.get(p).copied().unwrap_or_default()).collect();
        let current = worn.first().copied().filter(|m| worn.iter().all(|w| w == m));
        let keys = PODIUM.into_iter().enumerate().map(|(i, medal)| {
            let lit = current == Some(medal);
            let name = SharedString::from(format!("medal-{}", i + 1));
            let disc = crate::gallery::medals::disc(i + 1, 20.0, lit, Some(name.clone()));
            let key = div().id(name.clone()).group(name).size(px(theme::MINI_KEY)).flex().items_center().justify_center();
            let key = key.when(!targets.is_empty(), |d| d.cursor_pointer()).child(disc).child(crate::ds::geom::probe(format!("medal-{}", i + 1)));
            key.on_click(cx.listener(move |this, _e, _w, cx| {
                let off = this.targets().len() == 1 && lit;
                this.lay_medal(if off { Medal::None } else { medal }, cx);
            }))
        });
        div().flex().items_center().gap(px(theme::SPACE_XS)).flex_none().child(small(tr("Rating"), theme::TEXT_SECONDARY)).children(keys)
    }

    /// The band over the photo: the library's toggle at its left, the zoom and the panel's toggle at its right.
    pub fn canvas_band(&self, cx: &Context<Self>) -> Div {
        let band = div().absolute().top_0().left_0().right_0().h(px(theme::CARD_PAD)).px(px(theme::SPACE_SM)).flex().items_center();
        let keys = oni_engine::platform::keys(oni_engine::platform::Platform::THIS);
        let told = |words: &str, chord: String| words.replacen("{}", &chord, 1);
        let library_tip = if self.editor.library_hidden { tr("Show the Library ({})") } else { tr("Hide the Library ({})") };
        let panel_tip = if self.editor.panel.hidden { tr("Show the Panel ({})") } else { tr("Hide the Panel ({})") };
        let library = mini("library-toggle", Some("menu-left"), None, true).told(told(library_tip, format!("{}[", keys.option_command))).on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.library_hidden = !this.editor.library_hidden;
            cx.notify();
        }));
        // A zoom past the preview's own pixels says so: its grain and sharpness are not the file's.
        let (enlarged, can_out, can_in) = self.zoom_reach(cx);
        let zoom = self.zoom_shown(cx).unwrap_or_default();
        let zoom = if enlarged { oni_i18n::tr!("{zoom} · preview", zoom = zoom) } else { zoom };
        let zoom = div().id("zoom-readout").child(small(zoom, theme::TEXT));
        let zoom = zoom.when(enlarged, |d| d.told(tr("Enlarged from its preview: the grain and sharpness are not the file’s own")));
        let out = mini("zoom-out", Some("minus"), None, can_out).told(told(tr("Zoom Out ({})"), format!("{}−", keys.command)));
        let out = out.when(can_out, |d| d.on_click(cx.listener(|this, _e, _w, cx| this.zoom_step(-1, cx))));
        let into = mini("zoom-in", Some("plus"), None, can_in).told(told(tr("Zoom In ({})"), format!("{}+", keys.command)));
        let into = into.when(can_in, |d| d.on_click(cx.listener(|this, _e, _w, cx| this.zoom_step(1, cx))));
        let panel = mini("panel-toggle", Some("menu-right"), None, true).told(told(panel_tip, format!("{}]", keys.option_command))).on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.panel.hidden = !this.editor.panel.hidden;
            cx.notify();
        }));
        let right = div().flex().items_center().gap(px(theme::SPACE_SM)).child(zoom).child(out).child(into);
        let chip = self.renderer.proof.lock().ok().map(|p| p.space.clone()).map(|space| {
            let chip = div().id("profile-chip").flex().items_center().gap(px(theme::SPACE_XS)).cursor_pointer().child(small(space.title(), theme::TEXT).text_size(px(theme::LABEL_SIZE)));
            let chip = chip.child(small(format!("· {}", hint(&space)), theme::TEXT_SECONDARY).text_size(px(theme::LABEL_SIZE))).child(icon("chevron-down", 10.0, theme::TEXT_SECONDARY));
            let chip = chip.relative().child(crate::ds::geom::probe(crate::export::profiles::CHIP)).told(tr("Colour space, shared by the canvas and the export"));
            let chip = chip.on_click(cx.listener(|this, _e, window, cx| this.toggle_space_chip(window, cx)));
            div().absolute().inset_0().flex().items_center().justify_center().child(chip)
        });
        let band = band.children(chip).children(self.space_chooser(cx)).child(library).child(div().flex_1()).child(right);
        band.child(div().w(px(theme::SPACE_MD))).child(panel)
    }

    /// Presets: the tab on the card's foot, the deck of presets over the foot while it stands open.
    pub fn presets_tab(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let open = self.shelf.deck;
        let tab = div().id("presets-tab").absolute().bottom_0().left(px(theme::SPACE_LG)).w(px(96.0)).h(px(theme::MINI_KEY)).flex().items_center().justify_center();
        let tab = tab.rounded_t(theme::radius_card()).border_t_1().border_l_1().border_r_1().border_color(c(if open { theme::TEXT } else { theme::TEXT_SECONDARY }));
        let tab = tab.cursor_pointer().text_size(px(theme::CAPTION_SIZE)).text_color(c(if open { theme::TEXT } else { theme::TEXT_SECONDARY })).child(tr("Presets"));
        let tab = tab.child(crate::ds::geom::probe("presets-tab")).on_click(cx.listener(|this, _e, _w, cx| {
            this.shelf.deck = !this.shelf.deck;
            cx.notify();
        }));
        let deck = open.then(|| self.shelf_strip(cx)).flatten().map(|strip| {
            let deck = div().absolute().left_0().right_0().bottom(px(theme::MINI_KEY)).bg(c(theme::PANEL)).font_weight(FontWeight::NORMAL);
            deck.child(strip).into_any_element()
        });
        deck.into_iter().chain([tab.into_any_element()]).collect()
    }
}
