//! Prepare's Digitised with and Flat-field, as the app's film step lays them: a scanner's light is even, so only a
//! camera's roll takes a mask, one kept chosen, or the photo selected taken as one and left out of the measure.

use crate::ds::self;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*};
use crate::theme::px;
use oni_engine::prepare::Capture;
use oni_engine::masks::{self, MaskLine};
use oni_engine::flat_fields;
use oni_i18n::tr;
use oni_settings::ConversionMode;
use oni_settings::frame::FlatField;
use std::path::Path;

/// The captures offered, with their labels.
const CAPTURES: [(Capture, &str); 3] = [(Capture::Scanner, oni_i18n::marked("Scanner")), (Capture::Camera, oni_i18n::marked("DSLR Scan")), (Capture::RgbPasses, oni_i18n::marked("RGB Passes"))];

/// The roll's capture and flat-field, read off its first photo until the hand picks, and the photo taken as its mask.
#[derive(Default)]
pub struct Digitised {
    pub capture: Option<Capture>,
    pub flat: Option<FlatField>,
    pub mask_frame: Option<String>,
    pub taking: bool,
    /// RGB Passes' order and the files skipped before the first triplet, from 0 to 2.
    pub order: Option<oni_settings::frame::PassOrder>,
    pub offset: usize,
    /// Each roll file's capture time once read, which says a triplet whose passes lie further apart than the frames.
    pub captured: std::collections::HashMap<String, Option<oni_settings::Date>>,
    /// The flat-field read off the first photo and the colour last dialled, once a Prepare, never on every frame.
    pub read: std::cell::OnceCell<FlatField>,
    /// The mask whose name is open to type, by its id, in the editor's Flat-Field block.
    pub renaming: Option<(String, gpui::Entity<crate::field::Field>)>,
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

    fn lay_flat(&mut self, flat: FlatField, cx: &mut Context<Self>) {
        self.prepare.digitised.flat = Some(flat);
        self.save_draft(cx);
        cx.notify();
    }

    /// Use This Frame as Flat-Field: the photo selected decoded off this thread as the roll's mask at the whole amount.
    pub fn take_mask(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned() else { return };
        if self.prepare.digitised.taking {
            return;
        }
        let (path, support) = (self.paths[self.index].clone(), self.support.clone());
        self.prepare.digitised.taking = true;
        cx.notify();
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = path.clone();
        let _ = std::thread::Builder::new().name("mask".into()).spawn(move || {
            drop(tx.send(flat_fields::load(&support, Path::new(&read), |p| oni_engine::masks::picture(&engine, p))));
        });
        cx.spawn(async move |this, cx| {
            let Ok(taken) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.prepare.digitised.taking = false;
                match taken {
                    Ok(entry) => {
                        let flat = masks::chose(&this.flat(), MaskLine::Custom(entry.id));
                        this.prepare.digitised.mask_frame = Some(path);
                        this.lay_flat(FlatField { amount: FlatField::default().amount, ..flat }, cx);
                    }
                    Err(failure) => {
                        this.notice = Some(tr(failure.message()).to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// The film step's Digitised with, then a camera roll's Flat-field.
    pub fn digitised_section(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        if self.prepare.film == ConversionMode::Digital {
            return Vec::new();
        }
        let held = self.capture();
        let captures = CAPTURES.iter().map(|&(capture, label)| {
            ds::segment(SharedString::from(format!("capture-{label}")), tr(label), held == capture).flex_1().on_click(cx.listener(move |this, _e, _w, cx| {
                this.prepare.digitised.capture = Some(capture);
                this.read_pass_order(cx);
                this.save_draft(cx);
                cx.notify();
            }))
        });
        let mut out = vec![
            ds::heading(tr("Digitised with")).into_any_element(),
            div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(captures).into_any_element(),
        ];
        out.extend(self.passes_section(cx));
        if held == Capture::Scanner {
            return out;
        }
        let flat = self.flat();
        let on = flat.mask != oni_settings::frame::FlatFieldMask::None;
        out.push(ds::heading(tr("Flat-field")).into_any_element());
        let toggled = flat.clone();
        let switch = ds::segment("flat-on", tr("Even out the light"), on)
            .on_click(cx.listener(move |this, _e, _w, cx| this.lay_flat(masks::toggled(&toggled, !on), cx)));
        out.push(div().flex().child(switch.flex_1()).into_any_element());
        if on {
            let entries = flat_fields::entries(&self.support);
            let chosen = masks::chosen(&flat);
            for (i, (line, title)) in masks::mask_options(&flat, &entries).into_iter().enumerate() {
                let (from, lit) = (flat.clone(), line == chosen);
                out.push(
                    ds::segment(SharedString::from(format!("mask-{i}")), title, lit)
                        .justify_start()
                        .px(px(theme::SPACE_SM))
                        .on_click(cx.listener(move |this, _e, _w, cx| this.lay_flat(masks::chose(&from, line.clone()), cx)))
                        .into_any_element(),
                );
            }
            if entries.is_empty() {
                let note = tr("No mask yet: take a frame of the empty light panel, shot on this rig.");
                out.push(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(note.to_string()).into_any_element());
            }
        }
        let label = if self.prepare.digitised.taking { tr("Setting…") } else { tr("Use This Frame as Flat-Field") };
        let take = ds::segment("flat-take", label.to_string(), true).on_click(cx.listener(|this, _e, _w, cx| this.take_mask(cx)));
        out.push(take.into_any_element());
        out
    }
}
