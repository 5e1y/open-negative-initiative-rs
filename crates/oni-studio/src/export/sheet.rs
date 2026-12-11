//! The export's sheet: a preset, the format, the colour space every picture is proofed
//! in, the size, the JPEG's quality and gain map or the TIFF's compression, the artist and the copyright; Export writes.

use crate::ds::text_field::{Committed, Field};
use crate::app::settings::Pick;
use crate::studio::Studio;
use gpui::{Context, Entity, SharedString, Window, prelude::*};
use oni_engine::export_card::{ARTIST, COPYRIGHT};
use oni_params::readout::{Unit, number};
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
    pub(crate) fields: Option<[Entity<Field>; 4]>,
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
    pub line: crate::export::line::LineCard,
    /// The canvas's colour-space chooser open under its chip, holding the keys while it shows.
    pub chooser: Option<gpui::FocusHandle>,
}

/// What a typed field writes: the file's width or height, the artist, the copyright.
const TYPED: [&str; 4] = ["width", "height", "artist", "copyright"];

/// The JPEG quality's range, and its slider's drag.
const QUALITY: (f64, f64) = (0.3, 1.0);
pub const QUALITY_TRACK: &str = "export.quality";

impl Studio {
    pub fn toggle_export_sheet(&mut self, cx: &mut Context<Self>) {
        self.export.sheet.open = !self.export.sheet.open;
        self.export.sheet.edited_in = self.export.sheet.open.then(|| self.export_kept().space().clone());
        self.read_line();
        cx.notify();
    }

    pub fn export_kept(&self) -> oni_export::Settings {
        crate::export::kept(&self.support)
    }

    /// What each field shows: the file's pixels at the size kept, then the artist and copyright the preferences hold.
    fn export_texts(&self, cx: &Context<Self>) -> [String; 4] {
        let (s, prefs) = (self.export_kept(), Preferences::load(&self.support));
        let (width, height) = oni_engine::export::size_texts(self.export_full(cx), s.resize);
        [width, height, prefs.string(ARTIST).unwrap_or_default().into(), prefs.string(COPYRIGHT).unwrap_or_default().into()]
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
            let holders = ["", "", tr("e.g. Jane Doe"), tr("e.g. © 2026 Jane Doe")];
            self.export.sheet.fields = Some(std::array::from_fn(|i| {
                let made = cx.new(|cx| Field::new("", SharedString::from(holders[i].to_string()), window, cx));
                let look = if i < 2 { crate::ds::text_field::lines::Look::Bare } else { crate::ds::text_field::lines::Look::Well };
                made.update(cx, |f, _| f.look = look);
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.export_typed(i, text, cx)).detach();
                made
            }));
        }
        self.weigh_export(cx);
        self.lay_line(window, cx);
        self.lay_preset_name(window, cx);
        self.list_profiles(cx);
        self.lay_paper_filter(window, cx);
        let texts = self.export_texts(cx);
        for (f, text) in self.export.sheet.fields.iter().flatten().zip(texts) {
            f.update(cx, |f, cx| f.hold(&text, window, cx));
        }
    }

    /// A typed field committed: the width or the height, whose edge the ceiling then rides, or the artist and
    /// copyright the files carry.
    fn export_typed(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        let (mut s, t) = (self.export_kept(), text.trim());
        match TYPED[i] {
            edge @ ("width" | "height") => {
                let Some(full) = self.export_full(cx) else { return };
                let (w, h) = oni_engine::export::size_texts(Some(full), s.resize);
                let typed = if edge == "width" { (t, h.as_str()) } else { (w.as_str(), t) };
                match oni_engine::export::typed_size(typed.0, typed.1, (&w, &h), full) {
                    Some(resize) => s.resize = resize,
                    None => return,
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

    /// Whether the export writes one contact sheet: asked, from the gallery, on two photos or more.
    pub fn on_contact_sheet(&self) -> bool {
        self.export.sheet.contact && !self.editing && self.selected.len() > 1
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
        if let Some(i) = TYPED.iter().position(|t| *t == name) {
            return self.export_typed(i, value, cx);
        }
        if let Some(i) = crate::export::line::LINE.iter().position(|t| *t == name) {
            return self.line_typed(i, value, cx);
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
