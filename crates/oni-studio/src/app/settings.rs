//! Settings (⌘,), the app's sheet of pages: its title beside DONE over a rule, then the rail of pages and the one shown, each
//! choice the app's own preference, laid at once.

use crate::ds::self;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder};
use crate::ds::theme::px;
use oni_engine::preferences::{self as keys, Preferences};
use oni_core::auto::Modes;
use oni_core::balance::Auto;
use oni_i18n::{Language, tr, trc};
use serde_json::Value;
use std::sync::atomic::Ordering;

/// The Settings sheet: open or not, and the page it shows, kept while the app runs so it opens where it was left.
#[derive(Default)]
pub struct Sheet {
    pub open: bool,
    pub page: usize,
    /// The preferences read as the sheet opens and written through while it stands, so no frame reads the disk.
    prefs: Option<Preferences>,
}

pub type Pick = fn(&mut Studio, usize, &mut Context<Studio>);

/// The sheet's pages on its rail, the app's order; the Colour block's key for the default balance opens Automatic Modes.
const PAGES: [&str; 5] = [
    oni_i18n::marked("General"),
    oni_i18n::marked("Editor"),
    oni_i18n::marked("Automatic Modes"),
    oni_i18n::marked("Connected Apps"),
    oni_i18n::marked("About"),
];
pub const AUTOMATIC_MODES: usize = 2;
/// The sheet's card and its rail of pages, the app's; the card stands at its tallest page's height whichever is shown.
const WIDTH: f32 = 640.0;
const RAIL: f32 = 160.0;

impl Studio {
    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_sheet.open = !self.settings_sheet.open;
        cx.notify();
    }

    /// Settings and the export's sheet closed, as Escape closes them.
    pub fn close_sheets(&mut self, cx: &mut Context<Self>) {
        // A menu over the export closes alone; under none, the export's own sheet closes before the export.
        if self.popup.take().is_none() && self.export.sheet.open {
            self.export_escape(cx);
        }
        self.settings_sheet.open = false;
        if self.kit.picking {
            self.kit_done(cx);
        }
        if self.shelf.editor.is_some() {
            self.close_presets_editor(cx);
        }
        if self.report_open() {
            self.close_report(cx);
        }
        if self.stock_sheet_open() {
            self.close_stocks(cx);
        }
        if self.editor.copying.rows.is_some() {
            self.close_copy(cx);
        }
        cx.notify();
    }

    /// Every sheet over the window, those open drawn.
    pub fn sheets(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if !self.settings_sheet.open {
            self.settings_sheet.prefs = None;
        }
        let laid = [self.settings_sheet(cx), self.papers_view(cx), self.presets_editor_view(window, cx)];
        let laid = laid.into_iter().chain([self.report_view(cx), self.converting_view(cx), self.kit_sheet(cx), self.stock_sheet(cx), self.naming_view(cx), self.copy_view(cx)]);
        let laid = laid.chain([self.migration_sheet(cx), self.unsaved_sheet(cx), self.ask_view(window, cx)]);
        laid.flatten().collect()
    }

    /// The sheet over the window while it is open.
    pub fn settings_sheet(&mut self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.settings_sheet.open {
            return None;
        }
        let prefs = self.preferences();
        let (spoken, invite, whole_roll) = (oni_engine::language::chosen(prefs), prefs.export_invite(), prefs.whole_roll_after_prepare());
        let spoken = spoken.and_then(|l| Language::ALL.iter().position(|x| *x == l)).map_or(0, |i| i + 1);
        let modes = Modes::current();
        let balance = modes.balance.and_then(|a| Auto::ALL.iter().position(|x| *x == a)).map_or(0, |i| i + 1);
        let whole = oni_engine::render::FULL_DECODE.load(Ordering::Relaxed);
        let languages = [tr("Automatic").to_string(), "English".into(), "Français".into(), "Español".into()];
        let filters = [tr("Temperature and Tint").to_string(), tr("C, M and Y").to_string()];
        let balances = [tr("Off"), tr("Original"), tr("Neutral"), tr("Soft"), tr("Warm"), tr("Cold")].map(str::to_string);
        let looks = [trc("appearance", "Light"), trc("appearance", "Dark"), trc("appearance", "System")].map(str::to_string);
        let look = oni_engine::appearance::Appearance::ALL.iter().position(|a| *a == crate::app::appearance::chosen()).unwrap_or(1);
        let general = vec![
            part(tr("Language"), segments("language", &languages, spoken, Studio::pick_language, cx),
                tr("Automatic follows the system's language when the app speaks it, English otherwise.")).into_any_element(),
            part(tr("Appearance"), segments("appearance", &looks, look, Studio::pick_appearance, cx), "").into_any_element(),
            part(tr("Sound"), switch("clicks", tr("Key clicks"), !crate::app::clicks::muted(), Studio::flip_clicks, cx),
                tr("A click as each key is pressed and released.")).into_any_element(),
            part(tr("Sharing"), sharing(invite, cx), "").into_any_element(),
        ];
        let editor = || vec![
            part(tr("Viewing"), viewing(whole_roll, cx), "").into_any_element(),
            part(tr("Colour Filtration"), segments("filtration", &filters, usize::from(self.prefs.enlarger), Studio::pick_filtration, cx),
                tr("How the Colour block shows each photo's filters: as Temperature and Tint, or as an enlarger's cyan, magenta and yellow in CC, \
                    a stop thirty CC, the least at none. Either writes the same values: switching moves no photo.")).into_any_element(),
            part(tr("RAW Files"), switch("whole", tr("Decode RAW files at full resolution"), whole, Studio::flip_whole, cx),
                tr("Off, a RAW is read at half its size, 3 to 5 times faster, and every zoom shows it. On, it is read whole, for the finest grain \
                    past 50%. Details, De-dust and every export always read the whole RAW. Takes effect on the next photo opened.")).into_any_element(),
        ];
        let automatic = || vec![
            part(tr("Auto White Point"), switch("white", tr("Auto White Point after Prepare"), modes.white, Studio::flip_white, cx),
                tr("Sets each photo's White point on its own lights when you prepare a roll, as Lighting's Auto does. It stays on the White point \
                    slider, and a photo's Reset and Compare's before return to it.")).into_any_element(),
            part(tr("Auto White Balance"), segments("balance", &balances, balance, Studio::pick_balance, cx),
                tr("Each colour photo opens on this balance, read on its own light, unless you set its balance yourself; a photo's Reset and \
                    Compare's before return to it. Off leaves every balance to you.")).into_any_element(),
        ];
        let about = vec![
            part(tr("Open Negative Initiative"), about(cx), "").into_any_element(),
            part(tr("Credits"), credits(), "").into_any_element(),
            part(tr("Help"), help(cx), "").into_any_element(),
        ];
        let pages = [general, editor(), automatic(), vec![part(tr("The Lens DB"), self.lens_db(cx), "").into_any_element()], about];
        let chosen = self.settings_sheet.page.min(PAGES.len() - 1);
        let done = ds::cap("settings-done", None, tr("Done"), theme::ACCENT, true).on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx)));
        let head = div().flex().items_center().justify_between().px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Settings"))).child(done);
        let rows = PAGES.iter().enumerate().map(|(i, name)| {
            let row = crate::library::column::row(SharedString::from(format!("settings-page-{i}")), 0, i == self.settings_sheet.page).child(tr(name).to_string());
            row.child(crate::ds::geom::probe(format!("settings-page-{i}"))).on_click(cx.listener(move |this, _e, _w, cx| {
                this.settings_sheet.page = i;
                cx.notify();
            }))
        });
        let rail = div().w(px(RAIL + theme::SPACE_LG + theme::SPACE_MD)).flex_none().flex().flex_col().p(px(theme::SPACE_LG)).pr(px(theme::SPACE_MD)).children(rows);
        // Every page in one cell, the one chosen laid last and the others unseen, so the card keeps the tallest's height.
        let pages = pages.into_iter().enumerate().map(|(i, parts)| (i, laid_page(parts, i == chosen)));
        let (unseen, seen): (Vec<_>, Vec<_>) = pages.partition(|(i, _)| *i != chosen);
        let cell = div().grid().grid_cols(1).grid_rows(1).children(unseen.into_iter().chain(seen).map(|(_, page)| page));
        let shown = ds::scroller::scrolled_on("settings-page", div().p(px(theme::SPACE_LG)).pl(px(theme::SPACE_MD)).child(cell)).flex_1().min_w_0();
        let body = div().flex_1().min_h_0().flex().child(rail.border_r_1().border_color(c(theme::SEPARATOR))).child(shown);
        let card = div()
            .id("settings-card")
            .w(px(WIDTH))
            .max_h_full()
            .flex()
            .flex_col()
            .rounded(theme::radius_card())
            .bg(c(theme::PANEL))
            .border_1()
            .border_color(c(theme::SEPARATOR))
            .on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation())
            .child(head)
            .child(body);
        Some(ds::veil("settings-veil", card).into_any_element())
    }

    /// A choice made by its section's name, for a scripted step.
    pub fn setting(&mut self, name: &str, i: usize, cx: &mut Context<Self>) {
        let pick: Pick = match name {
            "appearance" => Studio::pick_appearance,
            "language" => Studio::pick_language,
            "filtration" => Studio::pick_filtration,
            "whole" => Studio::flip_whole,
            "white" => Studio::flip_white,
            "balance" => Studio::pick_balance,
            "keep-zoom" => Studio::flip_keep_zoom,
            "whole-roll" => Studio::flip_whole_roll,
            "gamut" => Studio::flip_stripes,
            "invite" => Studio::flip_invite,
            "clicks" => Studio::flip_clicks,
            _ => return,
        };
        pick(self, i, cx);
    }

    fn pick_language(&mut self, i: usize, cx: &mut Context<Self>) {
        let language = i.checked_sub(1).and_then(|i| Language::ALL.get(i).copied());
        self.remember(keys::LANGUAGE, language.map_or(Value::Null, |l| l.key().into()));
        oni_i18n::set(oni_engine::language::resolved(language));
        self.menus_laid = None;
        cx.notify();
    }

    fn pick_filtration(&mut self, i: usize, cx: &mut Context<Self>) {
        self.prefs.enlarger = i == 1;
        self.remember(keys::FILTRATION_CMY, self.prefs.enlarger.into());
        cx.notify();
    }

    fn flip_clicks(&mut self, _: usize, cx: &mut Context<Self>) {
        self.toggle_sound(cx);
    }

    fn flip_whole(&mut self, _: usize, cx: &mut Context<Self>) {
        let whole = !oni_engine::render::FULL_DECODE.load(Ordering::Relaxed);
        oni_engine::render::FULL_DECODE.store(whole, Ordering::Relaxed);
        self.remember(keys::FULL_DECODE, whole.into());
        cx.notify();
    }

    fn flip_keep_zoom(&mut self, _: usize, cx: &mut Context<Self>) {
        let keep = !oni_engine::viewport::KEEP_ZOOM.load(Ordering::Relaxed);
        oni_engine::viewport::KEEP_ZOOM.store(keep, Ordering::Relaxed);
        self.remember(keys::KEEP_ZOOM, keep.into());
        cx.notify();
    }

    fn flip_whole_roll(&mut self, _: usize, cx: &mut Context<Self>) {
        let whole = self.preferences().whole_roll_after_prepare();
        self.remember(keys::WHOLE_ROLL_AFTER_PREPARE, (!whole).into());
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
        self.preferences().auto_modes().make_current();
        cx.notify();
    }

    fn remember(&mut self, key: &str, value: Value) {
        let _ = self.preferences().set(key, value);
    }

    /// The Sharing switch as the sheet shows it, read from the preferences it holds; none while it is closed.
    pub fn sharing_shown(&self) -> Option<bool> {
        self.settings_sheet.prefs.as_ref().map(Preferences::export_invite)
    }

    /// The preferences Settings holds, read from the disk when it holds none: every choice it shows is written through
    /// them, wherever the hand makes it, so the sheet never shows one the disk no longer holds.
    pub(crate) fn preferences(&mut self) -> &mut Preferences {
        self.settings_sheet.prefs.get_or_insert_with(|| Preferences::load(&self.support))
    }
}

/// A page's sections, a rule between two; unseen, it still holds its height in the cell the pages share.
fn laid_page(parts: Vec<AnyElement>, seen: bool) -> gpui::Div {
    let parts = parts.into_iter().enumerate().map(|(i, part)| {
        div().when(i > 0, |d| d.mt(px(theme::SPACE_MD)).pt(px(theme::SPACE_MD)).border_t_1()).border_color(c(theme::SEPARATOR)).child(part)
    });
    div().row_start(1).col_start(1).min_w_0().flex().flex_col().when(!seen, |d| d.invisible()).children(parts)
}

/// Sharing's one choice, the export's invitation.
fn sharing(shown: bool, cx: &Context<Studio>) -> AnyElement {
    let said = tr("A quiet line under an export's notice: post your photos on Instagram with {}.").replace("{}", oni_engine::welcome::MADE_WITH);
    let switch = switch("invite", tr("Invite me to share my exports"), shown, Studio::flip_invite, cx);
    div().flex().flex_col().gap(px(theme::SPACE_XS)).child(switch).child(ds::note(said, false)).into_any_element()
}

/// Viewing's choices, each said under its switch.
fn viewing(whole_roll: bool, cx: &Context<Studio>) -> AnyElement {
    let said = |t: &str| ds::note(t.to_string(), false);
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_XS))
        .child(switch("keep-zoom", tr("Keep the zoom from one photo to the next"), oni_engine::viewport::KEEP_ZOOM.load(Ordering::Relaxed), Studio::flip_keep_zoom, cx))
        .child(said(tr("Off, each photo opens fitted to the canvas. On, it opens at the zoom of the last one, centred, to compare grain across a roll.")))
        .child(switch("whole-roll", tr("After Prepare, open the whole roll"), whole_roll, Studio::flip_whole_roll, cx))
        .child(said(tr("Off, a prepared roll opens on its first frame alone. On, it opens with every frame together, each edit reaching them all.")))
        .child(switch("gamut", tr("Show what this screen cannot show"), crate::editor::stripes::on(), Studio::flip_stripes, cx))
        .child(said(tr("Stripes over the colours this screen cannot show.")))
        .into_any_element()
}

/// The version the app reports of itself on its glass, then the keys that look for a newer one and replay its notes,
/// each closing Settings first so two sheets never stack.
fn about(cx: &Context<Studio>) -> AnyElement {
    let version = ds::readout(oni_i18n::tr!("Version {n}", n = oni_engine::updates::version()));
    let check = ds::key("settings-updates", tr("Check for Updates")).on_click(cx.listener(|this, _e, window, cx| {
        this.settings_sheet.open = false;
        this.check_for_updates(true, window, cx);
    }));
    let news = ds::key("settings-whats-new", tr("What's New")).on_click(cx.listener(|this, _e, _w, cx| {
        this.settings_sheet.open = false;
        this.whats_new_again(cx);
    }));
    let keys = div().flex().flex_wrap().gap(px(theme::SPACE_SM)).child(check).child(news);
    div().flex().flex_col().items_start().gap(px(theme::SPACE_SM)).child(version).child(keys).into_any_element()
}

/// About's credits: what each borrowed work gives, then a key to each one's page.
fn credits() -> AnyElement {
    let note = |t: &str| ds::note(t.to_string(), false);
    let names = ["spektrafilm", "vkdt", "Cube++", "Heifer"];
    let keys = names.iter().zip(oni_engine::sheets::CREDITS).enumerate().map(|(i, (name, url))| {
        ds::key(format!("credit-{i}"), tr(name).to_string()).on_click(move |_e, _w, _cx| oni_engine::system::open_url(url))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_SM))
        .child(note(tr("The virtual films and the papers are made from each film's and paper's data sheet, which ONI develops and prints its own way after \
            spektrafilm's model by Andrea Volpato, and from the spectra of Wenzel Jakob and Johannes Hanika's spectral upsampling, under the BSD 2-clause \
            licence, shipped unchanged with its licence.")))
        .child(note(tr("Auto White Balance reads the light with Fast Fourier Color Constancy, after Jonathan T. Barron and Yun-Ta Tsai, its model learned on \
            the Cube++ dataset by Egor Ershov and his co-authors, under the Creative Commons Attribution 4.0 licence.")))
        .child(note(tr("HEIC and HEIF photos are read by Heifer, by the Heifer contributors, under the MIT licence.")))
        .child(div().flex().flex_wrap().gap(px(theme::SPACE_SM)).children(keys))
        .into_any_element()
}

/// A section of a page: its title at a section's size, its control, then what it does.
fn part(title: &str, control: impl IntoElement, said: &str) -> gpui::Div {
    let title = div().text_size(px(theme::TITLE_SIZE)).line_height(px(theme::TITLE_LINE)).font_weight(gpui::FontWeight::SEMIBOLD).child(title.to_string());
    let said = (!said.is_empty()).then(|| ds::note(said.to_string(), false));
    div().flex().flex_col().gap(px(theme::SPACE_SM)).child(title).child(control).children(said)
}

/// Help's keys, each closing the sheet for its own: the welcome, a report, the diagnostic log.
fn help(cx: &Context<Studio>) -> AnyElement {
    let welcome = ds::key("settings-welcome", tr("Welcome")).on_click(cx.listener(|this, _e, _w, cx| {
        this.settings_sheet.open = false;
        this.open_welcome(true, cx);
    }));
    let report = ds::key("settings-report", tr("Report a Problem…")).on_click(cx.listener(|this, _e, window, cx| {
        this.settings_sheet.open = false;
        this.open_report(window, cx);
    }));
    let log = ds::key("settings-log", tr("Diagnostic Log")).on_click(cx.listener(|this, _e, _w, cx| {
        this.settings_sheet.open = false;
        this.show_log(cx);
    }));
    div().flex().flex_wrap().gap(px(theme::SPACE_SM)).child(welcome).child(report).child(log).into_any_element()
}

/// Segments, the one `on` lit; a press picks its index.
pub fn segments(id: &'static str, labels: &[String], on: usize, pick: Pick, cx: &Context<Studio>) -> AnyElement {
    let keys = labels.iter().enumerate().map(|(i, label)| {
        ds::segment(format!("{id}-{i}"), label.clone(), i == on).flex_1().on_click(cx.listener(move |this, _e, _w, cx| pick(this, i, cx)))
    });
    ds::segmented().children(keys).into_any_element()
}

/// A switch beside its label; a press flips it.
pub fn switch(id: &'static str, label: &str, on: bool, flip: Pick, cx: &Context<Studio>) -> AnyElement {
    ds::switch(id, label.to_string(), on).on_click(cx.listener(move |this, _e, _w, cx| flip(this, 0, cx))).into_any_element()
}
