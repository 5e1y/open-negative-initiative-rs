//! Settings (⌘,), the app's sheet as far as the studio reads it: the language, how the filters show, the RAW's decode
//! and the automatic modes; each choice the app's own preference, laid at once.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use oni_engine::preferences::{self as keys, Preferences};
use oni_core::auto::Modes;
use oni_core::balance::Auto;
use oni_i18n::{Language, tr};
use serde_json::Value;
use std::sync::atomic::Ordering;

pub type Pick = fn(&mut Studio, usize, &mut Context<Studio>);

impl Studio {
    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = !self.settings_open;
        cx.notify();
    }

    /// Settings and the export's sheet closed, as Escape closes them.
    pub fn close_sheets(&mut self, cx: &mut Context<Self>) {
        (self.settings_open, self.export_sheet.open) = (false, false);
        if self.shelf.editor.is_some() {
            self.close_presets_editor(cx);
        }
        self.close_log(cx);
        cx.notify();
    }

    /// Every sheet over the window, those open drawn.
    pub fn sheets(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let laid = [self.settings_sheet(cx), self.export_sheet_view(cx), self.papers_view(cx), self.presets_editor_view(window, cx), self.log_view(cx)];
        laid.into_iter().flatten().collect()
    }

    /// The sheet over the window while it is open.
    pub fn settings_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let prefs = Preferences::load(&self.support);
        let spoken = oni_app::language::chosen(&prefs).and_then(|l| Language::ALL.iter().position(|x| *x == l)).map_or(0, |i| i + 1);
        let modes = Modes::current();
        let balance = modes.balance.and_then(|a| Auto::ALL.iter().position(|x| *x == a)).map_or(0, |i| i + 1);
        let whole = oni_engine::render::FULL_DECODE.load(Ordering::Relaxed);
        let languages = [tr("Automatic").to_string(), "English".into(), "Français".into(), "Español".into()];
        let filters = [tr("Temperature and Tint").to_string(), tr("C, M and Y").to_string()];
        let balances = [tr("Off"), tr("Original"), tr("Neutral"), tr("Soft"), tr("Warm"), tr("Cold")].map(str::to_string);
        let sections = [
            section(tr("Language"), segments("language", &languages, spoken, Studio::pick_language, cx), tr("Automatic follows the system's language when the app speaks it, English otherwise.")),
            section(tr("Sharing"), self.sharing(cx), ""),
            section(tr("Viewing"), self.viewing(cx), ""),
            section(
                tr("Colour Filtration"),
                segments("filtration", &filters, usize::from(self.prefs.enlarger), Studio::pick_filtration, cx),
                tr("How the Colour block shows each photo's filters: as Temperature and Tint, or as an enlarger's cyan, magenta and yellow in CC, \
                    a stop thirty CC, the least at none. Either writes the same values: switching moves no photo."),
            ),
            section(
                tr("RAW Files"),
                switch("whole", tr("Decode RAW files at full resolution"), whole, Studio::flip_whole, cx),
                tr("Off, a RAW is read at half its size, 3 to 5 times faster, and every zoom shows it. On, it is read whole, for the finest grain \
                    past 50%. Details, De-dust and every export always read the whole RAW. Takes effect on the next photo opened."),
            ),
            section(
                tr("Auto White Point"),
                switch("white", tr("Auto White Point after Prepare"), modes.white, Studio::flip_white, cx),
                tr("Sets each photo's White point on its own lights when you prepare a roll, as Lighting's Auto does. It stays on the White point \
                    slider, and a photo's Reset and Compare's before return to it."),
            ),
            section(
                tr("Auto White Balance"),
                segments("balance", &balances, balance, Studio::pick_balance, cx),
                tr("Each colour photo opens on this balance, read on its own light, unless you set its balance yourself; a photo's Reset and \
                    Compare's before return to it. Off leaves every balance to you."),
            ),
            section(tr("Credits"), credits(), ""),
        ];
        let close = div()
            .id("settings-close")
            .h(px(28.0))
            .px(px(theme::SPACE_MD))
            .flex()
            .items_center()
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .child(tr("Close").to_string())
            .on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx)));
        let head = div().flex().items_center().justify_between().child(div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Settings").to_string())).child(close);
        let card = div()
            .id("settings-card")
            .w(px(560.0))
            .max_h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_MD))
            .p(px(theme::SPACE_MD))
            .rounded(theme::radius_card())
            .bg(c(theme::PANEL))
            .border_1()
            .border_color(c(theme::SEPARATOR))
            .on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation())
            .child(head)
            .children(sections);
        let veil = div()
            .id("settings-veil")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(theme::SPACE_MD))
            .bg(c(theme::VEIL))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _e, _w, cx| this.toggle_settings(cx)))
            .child(card);
        Some(veil.into_any_element())
    }

    /// A choice made by its section's name, for a scripted step.
    pub fn setting(&mut self, name: &str, i: usize, cx: &mut Context<Self>) {
        let pick: Pick = match name {
            "language" => Studio::pick_language,
            "filtration" => Studio::pick_filtration,
            "whole" => Studio::flip_whole,
            "white" => Studio::flip_white,
            "balance" => Studio::pick_balance,
            "keep-zoom" => Studio::flip_keep_zoom,
            "whole-roll" => Studio::flip_whole_roll,
            "gamut" => Studio::flip_stripes,
            "invite" => Studio::flip_invite,
            _ => return,
        };
        pick(self, i, cx);
    }

    fn pick_language(&mut self, i: usize, cx: &mut Context<Self>) {
        let language = i.checked_sub(1).and_then(|i| Language::ALL.get(i).copied());
        self.remember(keys::LANGUAGE, language.map_or(Value::Null, |l| l.key().into()));
        oni_i18n::set(oni_app::language::resolved(language));
        self.menus_laid = None;
        cx.notify();
    }

    fn pick_filtration(&mut self, i: usize, cx: &mut Context<Self>) {
        self.prefs.enlarger = i == 1;
        self.remember(keys::FILTRATION_CMY, self.prefs.enlarger.into());
        cx.notify();
    }

    fn flip_whole(&mut self, _: usize, cx: &mut Context<Self>) {
        let whole = !oni_engine::render::FULL_DECODE.load(Ordering::Relaxed);
        oni_engine::render::FULL_DECODE.store(whole, Ordering::Relaxed);
        self.remember(keys::FULL_DECODE, whole.into());
        cx.notify();
    }

    /// Sharing's one choice, the export's invitation.
    fn sharing(&self, cx: &Context<Self>) -> AnyElement {
        let shown = Preferences::load(&self.support).export_invite();
        let said = tr("A quiet line under an export's notice: post your photos on Instagram with {}.").replace("{}", oni_app::app::help::MADE_WITH);
        let note = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(said);
        let switch = switch("invite", tr("Invite me to share my exports"), shown, Studio::flip_invite, cx);
        div().flex().flex_col().gap(px(theme::SPACE_XS)).child(switch).child(note).into_any_element()
    }

    /// Viewing's choices, each said under its switch.
    fn viewing(&self, cx: &Context<Self>) -> AnyElement {
        let said = |t: &str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(t.to_string());
        let whole = Preferences::load(&self.support).whole_roll_after_prepare();
        div()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_XS))
            .child(switch("keep-zoom", tr("Keep the zoom from one photo to the next"), oni_engine::viewport::KEEP_ZOOM.load(Ordering::Relaxed), Studio::flip_keep_zoom, cx))
            .child(said(tr("Off, each photo opens fitted to the canvas. On, it opens at the zoom of the last one, centred, to compare grain across a roll.")))
            .child(switch("whole-roll", tr("After Prepare, open the whole roll"), whole, Studio::flip_whole_roll, cx))
            .child(said(tr("Off, a prepared roll opens on its first frame alone. On, it opens with every frame together, each edit reaching them all.")))
            .child(switch("gamut", tr("Show what this screen cannot show"), crate::stripes::on(), Studio::flip_stripes, cx))
            .child(said(tr("Stripes over the colours this screen cannot show.")))
            .into_any_element()
    }

    fn flip_keep_zoom(&mut self, _: usize, cx: &mut Context<Self>) {
        let keep = !oni_engine::viewport::KEEP_ZOOM.load(Ordering::Relaxed);
        oni_engine::viewport::KEEP_ZOOM.store(keep, Ordering::Relaxed);
        self.remember(keys::KEEP_ZOOM, keep.into());
        cx.notify();
    }

    fn flip_whole_roll(&mut self, _: usize, cx: &mut Context<Self>) {
        self.remember(keys::WHOLE_ROLL_AFTER_PREPARE, (!Preferences::load(&self.support).whole_roll_after_prepare()).into());
        cx.notify();
    }

    fn flip_white(&mut self, _: usize, cx: &mut Context<Self>) {
        self.remember(keys::AUTO_WHITE_POINT, (!Modes::current().white).into());
        self.modes_read(cx);
    }

    fn pick_balance(&mut self, i: usize, cx: &mut Context<Self>) {
        let auto = i.checked_sub(1).and_then(|i| Auto::ALL.get(i));
        self.remember(keys::AUTO_BALANCE, auto.and_then(|a| serde_json::to_value(a).ok()).unwrap_or_else(|| keys::BALANCE_OFF.into()));
        self.modes_read(cx);
    }

    /// Settings' automatic modes made the ones every rest lays, the panel's rests shown on them.
    fn modes_read(&mut self, cx: &mut Context<Self>) {
        Preferences::load(&self.support).auto_modes().make_current();
        cx.notify();
    }

    fn remember(&self, key: &str, value: Value) {
        let _ = Preferences::load(&self.support).set(key, value);
    }
}

/// About's credits, as the app's: what each borrowed work gives, then a key to each one's page.
fn credits() -> AnyElement {
    let note = |t: &str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(t.to_string());
    let names = ["spektrafilm", "vkdt", "Cube++", "Heifer"];
    let keys = names.iter().zip(oni_app::app::settings_sheet::CREDITS).enumerate().map(|(i, (name, url))| {
        let key = div().id(SharedString::from(format!("credit-{i}"))).h(px(24.0)).px(px(theme::SPACE_SM)).flex().items_center();
        let key = key.rounded(theme::radius_badge()).bg(c(theme::KEYCAP)).text_size(px(theme::LABEL_SIZE)).cursor_pointer().child(tr(name).to_string());
        key.on_click(move |_e, _w, _cx| oni_engine::system::open_url(url))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_XS))
        .child(note(tr("The virtual films and the papers are made from each film's and paper's data sheet, which ONI develops and prints its own way after \
            spektrafilm's model by Andrea Volpato, and from the spectra of Wenzel Jakob and Johannes Hanika's spectral upsampling, under the BSD 2-clause \
            licence, shipped unchanged with its licence.")))
        .child(note(tr("Auto White Balance reads the light with Fast Fourier Color Constancy, after Jonathan T. Barron and Yun-Ta Tsai, its model learned on \
            the Cube++ dataset by Egor Ershov and his co-authors, under the Creative Commons Attribution 4.0 licence.")))
        .child(note(tr("HEIC and HEIF photos are read by Heifer, by the Heifer contributors, under the MIT licence.")))
        .child(div().flex().flex_wrap().gap(px(theme::SPACE_XS)).children(keys))
        .into_any_element()
}

/// A section: its heading, its control and what the choice does.
pub fn section(title: &str, control: AnyElement, said: &str) -> AnyElement {
    let said = (!said.is_empty()).then(|| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(said.to_string()));
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_XS))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .child(control)
        .children(said)
        .into_any_element()
}

/// Segments, the one `on` lit; a press picks its index.
pub fn segments(id: &'static str, labels: &[String], on: usize, pick: Pick, cx: &Context<Studio>) -> AnyElement {
    let keys = labels.iter().enumerate().map(|(i, label)| {
        div()
            .id(SharedString::from(format!("{id}-{i}")))
            .flex_1()
            .h(px(28.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::radius_badge())
            .when(i == on, |d| d.bg(c(theme::KEYCAP)))
            .text_size(px(theme::LABEL_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c(if i == on { theme::TEXT } else { theme::TEXT_SECONDARY }))
            .cursor_pointer()
            .child(label.clone())
            .on_click(cx.listener(move |this, _e, _w, cx| pick(this, i, cx)))
    });
    div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(keys).into_any_element()
}

/// A switch beside its label, lit while on; a press flips it.
pub fn switch(id: &'static str, label: &str, on: bool, flip: Pick, cx: &Context<Studio>) -> AnyElement {
    let knob = div().size(px(14.0)).rounded_full().bg(c(theme::SELECTED));
    let track = div()
        .w(px(32.0))
        .h(px(18.0))
        .p(px(2.0))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .rounded_full()
        .bg(c(if on { theme::ACCENT } else { theme::TRACK }))
        .child(knob);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .child(label.to_string())
        .child(track)
        .on_click(cx.listener(move |this, _e, _w, cx| flip(this, 0, cx)))
        .into_any_element()
}
