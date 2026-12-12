//! The export's sheet: a preset, the format, the colour space every picture is proofed in, the size, the JPEG's quality
//! and gain map or the TIFF's compression; Export writes, the menu's, the bar's and ⌘E confirming it while it shows.

use crate::ds::text_field::{Committed, Field};
use crate::app::settings::Pick;
use crate::studio::Studio;
use gpui::{Context, Entity, SharedString, Window, prelude::*};
use oni_params::readout::{Unit, number};
use oni_engine::preferences::Preferences;
use oni_colour::{Proof, Space};
use oni_export::presets::Preset;
use oni_export::resize::Resize;
use oni_export::settings::{Format, PREFERENCE_KEY};
use serde_json::Value;

/// The sheet, open or not, and its typed fields, made once a window holds them.
#[derive(Default)]
pub struct Sheet {
    pub open: bool,
    /// The selection written as one contact sheet rather than a file each.
    pub contact: bool,
    pub(crate) fields: Option<[Entity<Field>; 2]>,
    /// The name a preset is saved or renamed under.
    pub name: Option<Entity<Field>>,
    pub profiles: crate::export::profiles::Profiles,
    pub papers: crate::export::papers::Papers,
    pub invite: crate::export::invite::Invite,
    /// The space the canvas showed as the sheet opened, which the photos were edited in.
    pub edited_in: Option<oni_colour::Space>,
    pub weight: crate::export::weight::Weight,
    /// The name sheet while open: a new preset's, or the saved one's renamed.
    pub naming: Option<Option<usize>>,
    pub line: crate::export::line::Lines,
    /// The contact sheet's logo, drawn at its band's width.
    pub logo: Option<(usize, std::sync::Arc<gpui::RenderImage>)>,
    /// The canvas's colour-space chooser open under its chip, holding the keys while it shows.
    pub chooser: Option<gpui::FocusHandle>,
}

/// What a typed field writes: the file's width or height.
const TYPED: [&str; 2] = ["width", "height"];

/// The JPEG quality's range, and its slider's drag.
const QUALITY: (f64, f64) = (0.3, 1.0);
pub const QUALITY_TRACK: &str = "export.quality";

impl Studio {
    /// The sheet opened on the photos at hand, each written as its own file until Export As lays them on one sheet; or
    /// closed.
    pub fn toggle_export_sheet(&mut self, cx: &mut Context<Self>) {
        if self.export.sheet.open {
            return self.leave_export(cx);
        }
        self.fly_into_export(cx);
        (self.export.sheet.open, self.export.sheet.contact) = (true, false);
        self.export.sheet.edited_in = Some(self.export_kept().space().clone());
        self.read_lines(cx);
        cx.notify();
    }

    /// The menu's Export and ⌘E: on the sheet they confirm it, everywhere else they open it.
    pub fn export_act(&mut self, cx: &mut Context<Self>) {
        match self.export.sheet.open {
            true => self.export(cx),
            false => self.toggle_export_sheet(cx),
        }
    }

    /// Back where the sheet was opened from, its profile list gone with it; an export under way goes on.
    pub fn leave_export(&mut self, cx: &mut Context<Self>) {
        self.fly_out_of_export(cx);
        self.export.sheet.open = false;
        (self.export.sheet.edited_in, self.export.stopped) = (None, None);
        self.close_profiles(cx);
        cx.notify();
    }

    /// Escape on the sheet closes its own sheet first, the papers' or a preset's name, else the sheet itself.
    pub fn export_escape(&mut self, cx: &mut Context<Self>) {
        match () {
            _ if self.export.sheet.papers.shown => self.export.sheet.papers.shown = false,
            _ if self.export.sheet.naming.is_some() => self.close_naming(cx),
            _ => self.leave_export(cx),
        }
        cx.notify();
    }

    pub fn export_kept(&self) -> oni_export::Settings {
        crate::export::kept(&self.support)
    }

    /// What each field shows: the file's pixels at the size kept.
    fn export_texts(&self, cx: &Context<Self>) -> [String; 2] {
        let (width, height) = oni_engine::export::size_texts(self.export_full(cx), self.export_kept().resize);
        [width, height]
    }

    /// The JPEG quality's readout and where its knob stands.
    pub fn quality_shown(&self) -> (String, f32) {
        let q = self.export_kept().jpeg_quality;
        (number(q * 100.0, 0, false, Unit::Percent), ((q - QUALITY.0) / (QUALITY.1 - QUALITY.0)) as f32)
    }

    /// The quality's knob moved to `at` of its rail, in whole percents.
    pub fn quality_slide(&mut self, at: f32, cx: &mut Context<Self>) {
        let q = QUALITY.0 + f64::from(at.clamp(0.0, 1.0)) * (QUALITY.1 - QUALITY.0);
        self.quality_set((q * 100.0).round() / 100.0, cx);
    }

    /// `−` and `+`: a percent either way.
    pub fn quality_step(&mut self, by: f64, cx: &mut Context<Self>) {
        let q = ((self.export_kept().jpeg_quality * 100.0).round() + by) / 100.0;
        self.quality_set(q, cx);
    }

    fn quality_set(&mut self, q: f64, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        if (s.jpeg_quality - q.clamp(QUALITY.0, QUALITY.1)).abs() > f64::EPSILON {
            s.jpeg_quality = q.clamp(QUALITY.0, QUALITY.1);
            self.export_saved(s, cx);
        }
    }

    /// The fields made while the sheet is open, each laid on what the preferences hold unless a hand types in it.
    pub fn lay_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.export.sheet.open {
            return;
        }
        if self.export.sheet.fields.is_none() {
            self.export.sheet.fields = Some(std::array::from_fn(|i| {
                let made = cx.new(|cx| Field::new("", SharedString::default(), window, cx));
                made.update(cx, |f, _| f.look = crate::ds::text_field::lines::Look::Bare);
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.export_typed(i, text, cx)).detach();
                made
            }));
        }
        self.weigh_export(cx);
        self.lay_line(window, cx);
        self.lay_sheet_logo();
        self.lay_preset_name(window, cx);
        self.list_profiles(cx);
        self.lay_paper_filter(window, cx);
        let texts = self.export_texts(cx);
        for (f, text) in self.export.sheet.fields.iter().flatten().zip(texts) {
            f.update(cx, |f, cx| f.hold(&text, window, cx));
        }
    }

    /// A typed field committed: the width or the height, whose edge the ceiling then rides.
    fn export_typed(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        let (mut s, t) = (self.export_kept(), text.trim());
        let Some(full) = self.export_full(cx) else { return };
        let (w, h) = oni_engine::export::size_texts(Some(full), s.resize);
        let typed = if TYPED[i] == "width" { (t, h.as_str()) } else { (w.as_str(), t) };
        let Some(resize) = oni_engine::export::typed_size(typed.0, typed.1, (&w, &h), full) else { return };
        s.resize = resize;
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
    pub(crate) fn pick_preset(&mut self, i: usize, cx: &mut Context<Self>) {
        let s = match Preset::ALL.get(i) {
            Some(p) => p.applied(&self.export_kept()),
            None => match self.kept_presets().into_iter().nth(i - Preset::ALL.len()) {
                Some(k) => k.settings,
                None => return,
            },
        };
        self.export_saved(s, cx);
    }

    pub(crate) fn pick_format(&mut self, i: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.set_format(Format::ALL[i]);
        self.export_saved(s, cx);
    }

    /// A built-in space, or Custom on a profile.
    pub(crate) fn pick_space(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(space) = Space::BUILT_IN.get(i) else { return self.pick_custom(cx) };
        let mut s = self.export_kept();
        s.set_space(space.clone());
        self.export.sheet.profiles.pending = false;
        self.export_saved(s, cx);
    }

    /// Whether the export writes one contact sheet: asked, on two photos or more.
    pub fn on_contact_sheet(&self) -> bool {
        self.export.sheet.contact && self.export_targets().len() > 1
    }

    pub(crate) fn pick_as(&mut self, i: usize, cx: &mut Context<Self>) {
        self.export.sheet.contact = i == 1;
        cx.notify();
    }

    /// Full Resolution laid again.
    pub(crate) fn full_size(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.resize = Resize::Full;
        self.export_saved(s, cx);
    }

    pub(crate) fn flip_hdr(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.hdr = !s.hdr;
        self.export_saved(s, cx);
    }

    pub(crate) fn flip_zip(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut s = self.export_kept();
        s.compress_tiff = !s.compress_tiff;
        self.export_saved(s, cx);
    }

    /// A choice made by its section's name, or a field typed, for a scripted step.
    pub fn export_setting(&mut self, name: &str, value: &str, cx: &mut Context<Self>) {
        if name == "load" {
            return self.load_profiles(&[std::path::PathBuf::from(value)], cx);
        }
        if name == "answer" {
            return crate::export::folder::answer(Some(value).filter(|v| *v != "none").map(std::path::PathBuf::from));
        }
        if let Some(i) = TYPED.iter().position(|t| *t == name) {
            return self.export_typed(i, value, cx);
        }
        if let Some(i) = crate::export::line::LINE.iter().position(|t| *t == name) {
            return self.line_typed(i, value, cx);
        }
        // The line a field typed next writes, as a chevron's press picks it.
        if name == "line" {
            self.export.sheet.line.picking = value.trim().parse().unwrap_or(0);
            return cx.notify();
        }
        // A script's long edge, which the gallery's selection takes before any photo's pixels are known.
        if name == "size" {
            let mut s = self.export_kept();
            s.resize = value.trim().parse::<i64>().ok().filter(|n| *n > 0).map_or(Resize::Full, Resize::LongestEdge);
            return self.export_saved(s, cx);
        }
        if name == "quality" {
            return self.quality_set(value.trim().trim_end_matches('%').parse::<f64>().unwrap_or(85.0) / 100.0, cx);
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
            "save-preset" | "rename-preset" => {
                let lit = self.kept_presets().iter().position(|k| k.settings == self.export_kept());
                self.export.sheet.naming = Some(if name == "save-preset" { None } else { lit });
                return self.preset_named(cx);
            }
            "remove-preset" => {
                let lit = self.kept_presets().iter().position(|k| k.settings == self.export_kept());
                return lit.into_iter().for_each(|i| self.remove_export_preset(i, cx));
            }
            "paper-filter" => {
                let f = self.export.sheet.papers.filter.clone();
                return f.into_iter().for_each(|f| f.update(cx, |f, cx| f.typed(value, cx)));
            }
            "preset-name" => {
                let f = self.export.sheet.name.clone();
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
}
