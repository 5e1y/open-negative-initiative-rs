//! The print a photo's settings ask for: its paper, and each amount it stores or rests on by its mode and that paper.

use super::PipelineSettings;
use crate::tone::Print;
use crate::{ConversionMode, PaperStock};

impl PipelineSettings {
    /// The paper the render prints on: the one the frame names, where a file defines it (owner's call: a paper is a
    /// choice laid over the inversion, never a default).
    pub fn paper(&self) -> Option<PaperStock> {
        self.print_paper.filter(|p| p.is_known())
    }

    /// The colour compression the print takes: the stored one, or its paper's rest, none without a paper.
    pub fn colour_compression(&self) -> f32 {
        self.print.colour_compression.unwrap_or_else(|| self.paper().and_then(|p| p.rests()).map_or(0.0, |r| r.compression))
    }

    /// Colour sauce as the print takes it: the stored one, or whole on a digital photo, on a scanned colour negative its
    /// paper's rest, whole with no paper; none elsewhere.
    pub fn colour_sauce(&self) -> f32 {
        self.print.colour_sauce.unwrap_or_else(|| match self.mode {
            ConversionMode::Digital => 1.0,
            ConversionMode::Negative => self.paper().and_then(|p| p.rests()).map_or(1.0, |r| r.sauce),
            _ => 0.0,
        })
    }

    /// Hue bands as the print takes them: the stored ones, or whole on a digital photo and a scanned colour negative, none
    /// elsewhere.
    pub fn hue_bands(&self) -> f32 {
        self.print.hue_bands.unwrap_or(if matches!(self.mode, ConversionMode::Digital | ConversionMode::Negative) { 1.0 } else { 0.0 })
    }

    /// Hyper-Tone as the print takes it: the stored one, or its rest on a scanned colour negative, none elsewhere.
    pub fn hyper_tone(&self) -> f32 {
        self.print.hyper_tone.unwrap_or(if self.mode == ConversionMode::Negative { Print::HYPER_TONE_REST } else { 0.0 })
    }

    /// Black lift and White lift as the print lays them.
    pub fn lifts(&self) -> (f32, f32) {
        (self.print.black_lift, self.print.white_lift)
    }

    /// These settings as a hand picks `paper`: printed on it at its own compression and Colour sauce, as a film picked lays
    /// its own effects, its lifts kept; the paper already in use writes nothing.
    pub fn on_paper(&self, paper: Option<PaperStock>) -> PipelineSettings {
        if paper == self.print_paper {
            return self.clone();
        }
        let mut out = PipelineSettings { print_paper: paper, ..self.clone() };
        (out.print.colour_compression, out.print.colour_sauce) = (None, None);
        out
    }

    /// Whether the frame shows its pure inversion, the window's shares as they are: one that prints on no paper.
    pub fn shows_inversion(&self) -> bool {
        self.paper().is_none()
    }
}
