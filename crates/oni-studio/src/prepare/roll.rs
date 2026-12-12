//! The roll Prepare's choices stand on: the one the selection brings, its choices laid from its first frame then its
//! draft as the selection reaches it, held while its window step stands so no filter or key moves the step elsewhere.

use crate::studio::Studio;
use gpui::Context;
use oni_engine::flat_fields;
use oni_engine::prepare::{Capture, roll_measure};
use oni_settings::{ConversionMode, PipelineSettings};
use std::path::Path;

impl Studio {
    /// Prepare's choices laid anew once the roll the selection brings is another than the one they were laid for; none
    /// while a roll's window step, its measure or its writing stands.
    pub fn prepare_on_roll(&mut self, cx: &mut Context<Self>) {
        let roll = self.roll_folder();
        let p = &self.prepare;
        if p.placing.is_some() || p.busy() || roll.is_empty() || p.on.as_deref() == Some(roll.as_str()) {
            return;
        }
        // The triplets held name the passes of the roll left, which every decode reads before any sidecar.
        oni_library::rgb_passes::release();
        let p = &mut self.prepare;
        (p.stock, p.asked, p.drawn, p.laid, p.draft_id, p.written) = (None, false, None, None, None, None);
        (p.others, p.goes_on, p.fell_back, p.from_editor, p.on) = (None, false, None, false, Some(roll.clone()));
        let d = &mut p.digitised;
        (d.capture, d.flat, d.mask_frame, d.order, d.offset, d.leads) = (None, None, None, None, 0, None);
        let first = self.roll_files().into_iter().next().and_then(|f| {
            let at = Path::new(&f);
            let read = oni_settings::sidecar::read(at, oni_decode::decodes_via_mosaic(at)).ok()?;
            Some((read.settings, roll_measure::prepared(&f)))
        });
        self.lay_roll_choices(first, oni_library::folders::roll(&roll).and_then(|f| f.stock));
        self.read_captures(cx);
        self.resume_draft(cx);
    }

    /// The choices the roll's `first` frame holds as read, a prepared one's capture and window too, that window the one
    /// leaving drops without asking; its folder's `marked` stock over the frame's own.
    pub(super) fn lay_roll_choices(&mut self, first: Option<(PipelineSettings, bool)>, marked: Option<String>) {
        let kept = flat_fields::remembered(&oni_engine::preferences::Preferences::load(&self.support));
        let p = &mut self.prepare;
        let s = first.as_ref().map(|(s, _)| s);
        // A slide once read as its own negative comes back as the positive it is.
        p.film = s.map_or(ConversionMode::Negative, |s| if s.inverted_source { ConversionMode::Positive } else { s.mode });
        p.stock = marked.or_else(|| s.and_then(|s| s.film.as_ref()).and_then(|f| f.stock.clone()));
        p.digitised.flat = Some(flat_fields::with_remembered(&s.map(|s| s.flat_field.clone()).unwrap_or_default(), kept));
        let Some((s, true)) = first else { return };
        p.digitised.capture = Some(match () {
            _ if s.rgb_passes.is_some() => Capture::RgbPasses,
            _ if s.decoded_from_mosaic => Capture::Camera,
            _ => Capture::Scanner,
        });
        let window = s.geometry.measure_window.unwrap_or_else(|| oni_settings::geometry::proposal(s.geometry.crop, false));
        (p.drawn, p.laid) = (Some(window), Some(window));
    }
}
