//! The export's sheet, as the app's card sets an export: a preset, the format, the colour space every picture is proofed
//! in, the size, the JPEG's quality and gain map or the TIFF's compression, the artist and the copyright; Export writes.

use crate::field::{Committed, Field};
use crate::settings::Pick;
use crate::studio::Studio;
use gpui::{Context, Entity, SharedString, Window, prelude::*};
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
    pub(crate) fields: Option<[Entity<Field>; 4]>,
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
            let holders = [tr("Full Resolution"), "", tr("e.g. Jane Doe"), tr("e.g. © 2026 Jane Doe")];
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
        self.export_sheet.profiles.pending = false;
        self.export_saved(s, cx);
    }

    /// Whether the export writes one contact sheet: asked, from the gallery, on two photos or more.
    pub fn on_contact_sheet(&self) -> bool {
        self.export_sheet.contact && !self.editing && self.selected.len() > 1
    }

    pub(crate) fn pick_as(&mut self, i: usize, cx: &mut Context<Self>) {
        self.export_sheet.contact = i == 1;
        cx.notify();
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
}
