//! Prepare's Digitised with and Flat-field: a scanner's light is even, so only a camera's roll takes a mask, one kept
//! chosen, or the one photo selected taken as one and left out of the measure.

use crate::ds::theme::{self, px};
use crate::ds::{self, tip::Told};
use crate::editor::panel::flat_field::Onto;
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, div, prelude::*};
use oni_engine::flat_fields;
use oni_engine::masks::{self, MaskLine};
use oni_engine::prepare::Capture;
use oni_i18n::tr;
use oni_settings::ConversionMode;
use oni_settings::frame::FlatField;
use std::path::{Path, PathBuf};

/// The captures offered, with their labels.
const CAPTURES: [(Capture, &str); 3] = [(Capture::Scanner, oni_i18n::marked("Scanner")), (Capture::Camera, oni_i18n::marked("DSLR Scan")), (Capture::RgbPasses, oni_i18n::marked("RGB Passes"))];

/// The roll's capture and flat-field, read off its first photo until the hand picks, and the photo taken as its mask.
#[derive(Default)]
pub struct Digitised {
    pub capture: Option<Capture>,
    pub flat: Option<FlatField>,
    pub mask_frame: Option<String>,
    /// A picture on its way to being a mask: taken from a photo, or loaded from a file.
    pub taking: bool,
    pub loading: bool,
    /// RGB Passes' order and the files skipped before the first triplet, from 0 to 2.
    pub order: Option<oni_settings::frame::PassOrder>,
    pub offset: usize,
    /// Each roll file's capture time once read, which says a triplet whose passes lie further apart than the frames.
    pub captured: std::collections::HashMap<String, Option<oni_settings::Date>>,
    /// The flat-field read off the first photo and the colour last dialled, once a Prepare, never on every frame.
    pub read: std::cell::OnceCell<FlatField>,
    /// The mask whose name is open to type, by its id, in the editor's Flat-Field block.
    pub renaming: Option<(String, gpui::Entity<crate::ds::text_field::Field>)>,
    /// Amount and Colour shown under the roll's mask, and under the open photo's.
    pub options: bool,
    pub photo_options: bool,
    /// The roll's flat-field slider a hand drags.
    pub sliding: Option<&'static str>,
}

impl Studio {
    /// What the roll was digitised with: a RAW's camera over a light panel, any other file a scanner's.
    pub fn capture(&self) -> Capture {
        let camera = || self.paths.first().is_some_and(|p| oni_decode::decodes_via_mosaic(Path::new(p)));
        self.prepare.digitised.capture.unwrap_or_else(|| if camera() { Capture::Camera } else { Capture::Scanner })
    }

    /// The roll's flat-field: its first photo's, the colour last dialled where it was never moved.
    pub fn flat(&self) -> FlatField {
        let read = || {
            let read = self.paths.first().map(Path::new).and_then(|p| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).ok());
            let kept = flat_fields::remembered(&oni_engine::preferences::Preferences::load(&self.support));
            flat_fields::with_remembered(&read.map(|l| l.settings.flat_field).unwrap_or_default(), kept)
        };
        self.prepare.digitised.flat.clone().unwrap_or_else(|| self.prepare.digitised.read.get_or_init(read).clone())
    }

    /// The mask the roll is measured through: none while neutral, on a scanner or digital.
    pub fn roll_mask(&self) -> Option<FlatField> {
        let flat = self.flat();
        let offered = self.capture() != Capture::Scanner && self.prepare.film != ConversionMode::Digital;
        (offered && !flat.is_neutral()).then_some(flat)
    }

    pub(crate) fn lay_flat(&mut self, flat: FlatField, cx: &mut Context<Self>) {
        self.prepare.digitised.flat = Some(flat);
        self.save_draft(cx);
        cx.notify();
    }

    /// The one photo selected, which Use This Frame as Flat-Field takes; none while the selection holds more or none.
    pub fn flat_pick(&self) -> Option<String> {
        let mut picked = self.selected.iter();
        match (picked.next(), picked.next()) {
            (Some(&i), None) => self.paths.get(i).cloned(),
            _ => None,
        }
    }

    /// Use This Frame as Flat-Field: the one photo selected decoded off this thread as the roll's mask at the whole
    /// amount, then left out of the measure.
    pub fn take_mask(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.flat_pick() {
            self.read_mask(PathBuf::from(&path), Onto::Roll(Some(path)), cx);
        }
    }

    /// The film step's Digitised with, then a camera roll's Flat-field, each a section.
    pub fn digitised_section(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        if self.prepare.film == ConversionMode::Digital {
            return Vec::new();
        }
        let held = self.capture();
        let taken = CAPTURES.iter().position(|&(capture, _)| capture == held);
        let tabs = ds::tabs("capture", CAPTURES.map(|(_, label)| tr(label))).selected(taken);
        let tabs = tabs.on_pick(cx.listener(|this, i: &usize, _w, cx| {
            if !this.prepare.busy() {
                this.prepare.digitised.capture = Some(CAPTURES[*i].0);
                this.read_pass_order(cx);
                this.save_draft(cx);
                cx.notify();
            }
        }));
        let digitised = ds::section(oni_i18n::marked("Digitised with")).child(tabs).children(self.passes_section(cx)).children(self.differ_caution());
        let mut out = vec![digitised.into_any_element()];
        if held != Capture::Scanner {
            out.push(self.flat_section(cx));
        }
        out
    }

    /// Flat-field: the switch and the key showing Amount and Colour, the mask, the photo selected taken as one, then
    /// under the key the mask's sliders and Load….
    fn flat_section(&self, cx: &Context<Self>) -> AnyElement {
        let flat = self.flat();
        let on = flat.mask != oni_settings::frame::FlatFieldMask::None;
        let d = &self.prepare.digitised;
        let toggled = flat.clone();
        let switch = ds::switch("flat-on", tr("Even out the light"), on).on_click(cx.listener(move |this, _e, _w, cx| this.lay_flat(masks::toggled(&toggled, !on), cx)));
        let words = if d.options { tr("Hide Amount and Colour") } else { tr("Show Amount and Colour") };
        let options = ds::mini("flat-options", Some("sliders-horizontal"), None, true).told(words).on_click(cx.listener(|this, _e, _w, cx| {
            this.prepare.digitised.options = !this.prepare.digitised.options;
            cx.notify();
        }));
        let row = div().flex().items_center().justify_between().child(switch).child(options);
        let section = ds::section(oni_i18n::marked("Flat-field")).child(row);
        let section = section.when(on, |s| s.child(self.mask_field("flat-mask", &flat, cx)));
        let label = if d.taking { tr("Setting…") } else { tr("Use This Frame as Flat-Field") };
        let can_take = self.flat_pick().is_some() && !d.taking && !d.loading && !self.prepare.busy();
        let take = ds::flat("flat-take", None, label, false, can_take).w_full().when(can_take, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.take_mask(cx))));
        let section = section.child(take);
        if !d.options {
            return section.into_any_element();
        }
        let masked = on && masks::chosen(&flat) != MaskLine::None;
        let sliders = self.roll_flat_sliders(&flat, masked, cx);
        let label = if d.loading { tr("Loading…") } else { tr("Load…") };
        let can_load = !d.taking && !d.loading;
        let load = ds::flat("flat-load", None, label, false, can_load).w_full().when(can_load, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.load_mask(true, cx))));
        section.child(div().flex().flex_col().gap(px(theme::SPACE_XS)).children(sliders)).child(load).into_any_element()
    }
}
