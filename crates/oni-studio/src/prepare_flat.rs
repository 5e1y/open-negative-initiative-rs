//! Prepare's Digitised with and Flat-field, as the app's film step lays them: a scanner's light is even, so only a
//! camera's roll takes a mask, one kept chosen, or the photo selected taken as one and left out of the measure.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*, px};
use oni_app::app::prepare::Capture;
use oni_app::app::roll_tab::{self, MaskLine};
use oni_engine::flat_fields;
use oni_i18n::tr;
use oni_settings::ConversionMode;
use oni_settings::frame::FlatField;
use std::path::Path;

/// The captures offered, with their labels.
const CAPTURES: [(Capture, &str); 3] = [(Capture::Scanner, "Scanner"), (Capture::Camera, "DSLR Scan"), (Capture::RgbPasses, "RGB Passes")];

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
}

/// One choice of a row of segments, lit when it is the one held.
pub fn segment(id: SharedString, label: String, on: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::radius_badge())
        .when(on, |d| d.bg(c(theme::KEYCAP)))
        .text_size(px(theme::LABEL_SIZE))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(c(if on { theme::TEXT } else { theme::TEXT_SECONDARY }))
        .cursor_pointer()
        .child(label)
}

pub fn heading(text: &'static str) -> gpui::Div {
    div().pt(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).font_weight(gpui::FontWeight::SEMIBOLD).child(tr(text).to_string())
}

impl Studio {
    /// What the roll was digitised with: a RAW's camera over a light panel, any other file a scanner's.
    pub fn capture(&self) -> Capture {
        let camera = || self.paths.first().is_some_and(|p| oni_decode::decodes_via_mosaic(Path::new(p)));
        self.prepare.digitised.capture.unwrap_or_else(|| if camera() { Capture::Camera } else { Capture::Scanner })
    }

    /// The roll's flat-field: its first photo's, the colour last dialled where it was never moved.
    pub fn flat(&self) -> FlatField {
        self.prepare.digitised.flat.clone().unwrap_or_else(|| {
            let read = self.paths.first().map(Path::new).and_then(|p| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).ok());
            let kept = flat_fields::remembered(&oni_engine::preferences::Preferences::load(&self.support));
            flat_fields::with_remembered(&read.map(|l| l.settings.flat_field).unwrap_or_default(), kept)
        })
    }

    /// The mask the roll is measured through: none while neutral, on a scanner or digital.
    pub fn roll_mask(&self) -> Option<FlatField> {
        let flat = self.flat();
        let offered = self.capture() != Capture::Scanner && self.prepare.film != ConversionMode::Digital;
        (offered && !flat.is_neutral()).then_some(flat)
    }

    fn lay_flat(&mut self, flat: FlatField, cx: &mut Context<Self>) {
        self.prepare.digitised.flat = Some(flat);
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
            drop(tx.send(flat_fields::load(&support, Path::new(&read), |p| oni_app::app::masks::picture(&engine, p))));
        });
        cx.spawn(async move |this, cx| {
            let Ok(taken) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.prepare.digitised.taking = false;
                match taken {
                    Ok(entry) => {
                        let flat = roll_tab::chose(&this.flat(), MaskLine::Custom(entry.id));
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
            segment(SharedString::from(format!("capture-{label}")), tr(label).to_string(), held == capture).flex_1().on_click(cx.listener(move |this, _e, _w, cx| {
                this.prepare.digitised.capture = Some(capture);
                this.read_pass_order(cx);
                cx.notify();
            }))
        });
        let mut out = vec![
            heading("Digitised with").into_any_element(),
            div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(captures).into_any_element(),
        ];
        out.extend(self.passes_section(cx));
        if held == Capture::Scanner {
            return out;
        }
        let flat = self.flat();
        let on = flat.mask != oni_settings::frame::FlatFieldMask::None;
        out.push(heading("Flat-field").into_any_element());
        let toggled = flat.clone();
        let switch = segment("flat-on".into(), tr("Even out the light").to_string(), on)
            .on_click(cx.listener(move |this, _e, _w, cx| this.lay_flat(roll_tab::toggled(&toggled, !on), cx)));
        out.push(div().flex().child(switch.flex_1()).into_any_element());
        if on {
            let entries = flat_fields::entries(&self.support);
            let chosen = roll_tab::chosen(&flat);
            for (i, (line, title)) in roll_tab::mask_options(&flat, &entries).into_iter().enumerate() {
                let (from, lit) = (flat.clone(), line == chosen);
                out.push(
                    segment(SharedString::from(format!("mask-{i}")), title, lit)
                        .justify_start()
                        .px(px(theme::SPACE_SM))
                        .on_click(cx.listener(move |this, _e, _w, cx| this.lay_flat(roll_tab::chose(&from, line.clone()), cx)))
                        .into_any_element(),
                );
            }
            if entries.is_empty() {
                let note = tr("No mask yet: take a frame of the empty light panel, shot on this rig.");
                out.push(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(note.to_string()).into_any_element());
            }
        }
        let label = if self.prepare.digitised.taking { tr("Setting…") } else { tr("Use This Frame as Flat-Field") };
        let take = segment("flat-take".into(), label.to_string(), true).on_click(cx.listener(|this, _e, _w, cx| this.take_mask(cx)));
        out.push(take.into_any_element());
        out
    }
}
