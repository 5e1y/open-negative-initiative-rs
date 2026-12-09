//! The export's sheet, as the app's card sets an export: a preset, the format, the colour space every picture is proofed
//! in, the size, the JPEG's quality and gain map or the TIFF's compression, the artist and the copyright; Export writes.

use crate::ds::self;
use crate::field::{Committed, Field};
use crate::settings::{Pick, segments, switch};
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use oni_engine::export_card::{ARTIST, COPYRIGHT};
use oni_engine::fields::{Unit, number};
use oni_engine::preferences::Preferences;
use oni_colour::{Proof, Space};
use oni_export::presets::Preset;
use oni_export::resize::Resize;
use oni_export::settings::{Format, PREFERENCE_KEY};
use oni_i18n::tr;
use serde_json::Value;

/// The sheet, open or not, and its typed fields, made once a window holds them.
#[derive(Default)]
pub struct Sheet {
    pub open: bool,
    /// The selection written as one contact sheet rather than a file each.
    pub contact: bool,
    fields: Option<[Entity<Field>; 4]>,
    /// The name a preset is saved or renamed under.
    pub name: Option<Entity<Field>>,
    pub profiles: crate::export_profiles::Profiles,
    pub papers: crate::export_papers::Papers,
    pub invite: crate::invite::Invite,
}

/// What a typed field writes: the size, the quality, the artist, the copyright.
const TYPED: [&str; 4] = ["size", "quality", "artist", "copyright"];

/// The JPEG quality's range, as the app's slider bounds it.
const QUALITY: (f64, f64) = (0.3, 1.0);

impl Studio {
    pub fn toggle_export_sheet(&mut self, cx: &mut Context<Self>) {
        self.export_sheet.open = !self.export_sheet.open;
        cx.notify();
    }

    pub fn export_kept(&self) -> oni_export::Settings {
        crate::exporting::kept(&self.support)
    }

    /// What each field shows, read off the preferences.
    fn export_texts(&self) -> [String; 4] {
        let (s, prefs) = (self.export_kept(), Preferences::load(&self.support));
        let size = match s.resize {
            Resize::Full => String::new(),
            Resize::LongestEdge(n) | Resize::ShortestEdge(n) => n.to_string(),
        };
        let quality = number(s.jpeg_quality * 100.0, 0, false, Unit::Percent);
        [size, quality, prefs.string(ARTIST).unwrap_or_default().into(), prefs.string(COPYRIGHT).unwrap_or_default().into()]
    }

    /// The fields made while the sheet is open, each laid on what the preferences hold unless a hand types in it.
    pub fn lay_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.export_sheet.open {
            return;
        }
        if self.export_sheet.fields.is_none() {
            let holders = [tr("Full Resolution"), "", "", ""];
            self.export_sheet.fields = Some(std::array::from_fn(|i| {
                let made = cx.new(|cx| Field::new("", SharedString::from(holders[i].to_string()), window, cx));
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.export_typed(i, text, cx)).detach();
                made
            }));
        }
        self.lay_preset_name(window, cx);
        self.list_profiles(cx);
        self.lay_paper_filter(window, cx);
        let texts = self.export_texts();
        for (f, text) in self.export_sheet.fields.iter().flatten().zip(texts) {
            f.update(cx, |f, cx| f.hold(&text, window, cx));
        }
    }

    /// A typed field committed: the size, the quality in percent, or the artist and copyright the files carry.
    fn export_typed(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        let (mut s, t) = (self.export_kept(), text.trim());
        match TYPED[i] {
            "size" => {
                s.resize = match (t.parse::<i64>().ok().filter(|n| *n > 0), s.resize) {
                    (None, _) => Resize::Full,
                    (Some(n), Resize::ShortestEdge(_)) => Resize::ShortestEdge(n),
                    (Some(n), _) => Resize::LongestEdge(n),
                }
            }
            "quality" => {
                let digits: String = t.chars().filter(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',').collect();
                if let Ok(q) = digits.replace(',', ".").parse::<f64>() {
                    s.jpeg_quality = (q / 100.0).clamp(QUALITY.0, QUALITY.1);
                }
            }
            key => {
                let _ = Preferences::load(&self.support).set(if key == "artist" { ARTIST } else { COPYRIGHT }, Value::from(t));
                return cx.notify();
            }
        }
        self.export_saved(s, cx);
    }

    /// The settings kept as the person's, a new space laid on every picture shown and the canvas rendered in it.
    pub fn export_saved(&mut self, s: oni_export::Settings, cx: &mut Context<Self>) {
        let _ = Preferences::load(&self.support).set(PREFERENCE_KEY, Value::from(s.raw_value()));
        let moved = self.renderer.proof.lock().is_ok_and(|mut p| {
            let moved = p.space != *s.space();
            if moved {
                *p = Proof { colour_only: p.colour_only, ..Proof::new(s.space().clone()) };
            }
            moved
        });
        if moved && self.editing {
            self.offer();
        }
        cx.notify();
    }

    /// A built-in preset laid on the settings, or a saved one's settings written whole.
    fn pick_preset(&mut self, i: usize, cx: &mut Context<Self>) {
        let s = match Preset::ALL.get(i) {
            Some(p) => p.applied(&self.export_kept()),
            None => match self.kept_presets().into_iter().nth(i - Preset::ALL.len()) {
                Some(k) => k.settings,
                None => return,
            },
        };
        self.export_saved(s, cx);
    }

    fn pick_format(&mut self, i: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.set_format(Format::ALL[i]);
        self.export_saved(s, cx);
    }

    /// A built-in space, or Custom on a profile.
    fn pick_space(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(space) = Space::BUILT_IN.get(i) else { return self.pick_custom(cx) };
        let mut s = self.export_kept();
        s.set_space(space.clone());
        self.export_sheet.profiles.pending = false;
        self.export_saved(s, cx);
    }

    /// Whether the export writes one contact sheet: asked, from the gallery, on two photos or more.
    pub fn on_contact_sheet(&self) -> bool {
        self.export_sheet.contact && !self.editing && self.selected.len() > 1
    }

    fn pick_as(&mut self, i: usize, cx: &mut Context<Self>) {
        self.export_sheet.contact = i == 1;
        cx.notify();
    }

    fn flip_hdr(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.hdr = !s.hdr;
        self.export_saved(s, cx);
    }

    fn flip_zip(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.compress_tiff = !s.compress_tiff;
        self.export_saved(s, cx);
    }

    /// A choice made by its section's name, or a field typed, for a scripted step.
    pub fn export_setting(&mut self, name: &str, value: &str, cx: &mut Context<Self>) {
        if name == "load" {
            return self.load_profiles(&[std::path::PathBuf::from(value)], cx);
        }
        if let Some(i) = TYPED.iter().position(|t| *t == name) {
            return self.export_typed(i, value, cx);
        }
        let pick: Pick = match name {
            "as" => Studio::pick_as,
            "preset" => Studio::pick_preset,
            "profile" => Studio::pick_profile,
            "colour-only" => Studio::flip_colour_only,
            "papers" => |s, _, cx| s.open_papers(cx),
            "maker" => Studio::pick_paper_source,
            "install-paper" => Studio::install_paper,
            "uninstall-paper" => Studio::uninstall_paper,
            "save-preset" => Studio::save_export_preset,
            "rename-preset" => Studio::rename_export_preset,
            "remove-preset" => Studio::remove_export_preset,
            "paper-filter" => {
                let f = self.export_sheet.papers.filter.clone();
                return f.into_iter().for_each(|f| f.update(cx, |f, cx| f.typed(value, cx)));
            }
            "preset-name" => {
                let f = self.export_sheet.name.clone();
                return f.into_iter().for_each(|f| f.update(cx, |f, cx| f.typed(value, cx)));
            }
            "format" => Studio::pick_format,
            "space" => Studio::pick_space,
            "hdr" => Studio::flip_hdr,
            "zip" => Studio::flip_zip,
            _ => return,
        };
        pick(self, value.parse().unwrap_or(0), cx);
    }

    /// The sheet over the window while it is open.
    pub fn export_sheet_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let fields = self.export_sheet.fields.as_ref().filter(|_| self.export_sheet.open)?;
        let s = self.export_kept();
        let kept = self.kept_presets();
        let lit = Studio::lit_preset(&kept, &s).unwrap_or(usize::MAX);
        let presets: Vec<String> = Preset::ALL.iter().map(|p| tr(p.raw_value()).to_string()).chain(kept.into_iter().map(|k| k.name)).collect();
        let formats = Format::ALL.map(|f| tr(f.raw_value()).to_string());
        let spaces = [tr("sRGB"), tr("P3"), tr("Adobe RGB"), tr("ProPhoto"), tr("Custom")].map(str::to_string);
        let format = Format::ALL.iter().position(|f| *f == s.format()).unwrap_or(0);
        let custom = matches!(s.space(), Space::Profile(_)) || self.export_sheet.profiles.pending;
        let space = Space::BUILT_IN.iter().position(|x| x == s.space()).unwrap_or(if custom { Space::BUILT_IN.len() } else { usize::MAX });
        let field = |i: usize| fields[i].clone().into_any_element();
        let jpeg = s.format() == Format::Jpeg;
        let size = ds::field(tr("Size"), field(0), "").into_any_element();
        let finish = if jpeg {
            let quality = div().w(px(120.0)).child(fields[1].clone()).into_any_element();
            let hdr = switch("hdr", tr("Brighter on HDR screens"), s.hdr, Studio::flip_hdr, cx);
            let said = tr("A gain map lets HDR screens show the lights up to two stops brighter; other screens see this picture. JPEG only; post it uncropped.");
            [ds::field(tr("Quality"), quality, "").into_any_element(), ds::field(tr("HDR"), hdr, said.to_string()).into_any_element()]
        } else {
            [ds::field(tr("Compression"), switch("zip", tr("ZIP, lossless"), s.compress_tiff, Studio::flip_zip, cx), "").into_any_element(), div().into_any_element()]
        };
        let several = (!self.editing && self.selected.len() > 1).then(|| {
            let ways = [tr("Separate Photos"), tr("Contact Sheet")].map(str::to_string);
            let said = tr("Separate Photos writes a file each; Contact Sheet writes one sheet, five photos a row on black, numbered by their place on the roll.");
            ds::field(tr("Export as"), segments("as", &ways, usize::from(self.export_sheet.contact), Studio::pick_as, cx), said.to_string()).into_any_element()
        });
        let presets_shelf = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(segments("preset", &presets, lit, Studio::pick_preset, cx));
        let presets_shelf = presets_shelf.children(self.kept_row(cx)).into_any_element();
        let sections = [
            ds::field(tr("Presets"), presets_shelf, "").into_any_element(),
            ds::field(tr("Format"), segments("format", &formats, format, Studio::pick_format, cx), "").into_any_element(),
            ds::field(tr("Colour space"), segments("space", &spaces, space, Studio::pick_space, cx), tr("Shared by the canvas and the export.")).into_any_element(),
        ];
        let people = div().flex().gap(px(theme::SPACE_SM)).child(div().flex_1().child(ds::field(tr("Artist"), field(2), ""))).child(div().flex_1().child(ds::field(tr("Copyright"), field(3), "")));
        let key = |id: &'static str, label: &str, lit: bool| {
            let d = div().id(id).h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).font_weight(FontWeight::SEMIBOLD).cursor_pointer();
            d.bg(c(if lit { theme::ACCENT } else { theme::KEYCAP })).child(label.to_string())
        };
        let cancel = key("export-cancel", tr("Cancel"), false).on_click(cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx)));
        let go = key("export-go", tr("Export"), true).on_click(cx.listener(|this, _e, window, cx| {
            this.toggle_export_sheet(cx);
            this.export(window, cx);
        }));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).child(cancel).child(go);
        let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Export").to_string());
        let card = div().id("export-card").w(px(560.0)).max_h_full().overflow_y_scroll().flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_MD));
        let card = card.rounded(theme::radius_card()).bg(c(theme::PANEL)).border_1().border_color(c(theme::SEPARATOR));
        let card = card.on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation()).child(title).children(several).children(sections);
        let card = card.children(self.profile_section(cx)).child(size).children(finish).child(people).child(foot);
        let veil = div().id("export-veil").absolute().inset_0().flex().items_center().justify_center().p(px(theme::SPACE_MD)).bg(c(theme::VEIL));
        Some(veil.on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx))).child(card).into_any_element())
    }
}
