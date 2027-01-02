//! The print a photo's settings ask for: its paper, and each amount it stores or rests on by that paper.

use super::PipelineSettings;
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

    /// Colour sauce as the print takes it: the stored one, else its paper's.
    pub fn colour_sauce(&self) -> f32 {
        self.print.colour_sauce.unwrap_or_else(|| self.paper_sauce())
    }

    /// Hue bands as the print takes them: the stored ones, else its paper's.
    pub fn hue_bands(&self) -> f32 {
        self.print.hue_bands.unwrap_or_else(|| self.paper_sauce())
    }

    /// What its paper lays of both colour laws on a colour negative, scanned or virtual; a slide and a black and white take none.
    fn paper_sauce(&self) -> f32 {
        let laid = matches!(self.mode, ConversionMode::Digital | ConversionMode::Negative);
        self.paper().filter(|_| laid).and_then(|p| p.rests()).map_or(0.0, |r| r.sauce)
    }

    /// Black lift and White lift as the print lays them.
    pub fn lifts(&self) -> (f32, f32) {
        (self.print.black_lift, self.print.white_lift)
    }

    /// These settings as a hand picks `paper`: printed on it at its own compression, as a film picked lays its own
    /// effects, its lifts and what a hand set of its colour laws kept; the paper already in use writes nothing.
    pub fn on_paper(&self, paper: Option<PaperStock>) -> PipelineSettings {
        if paper == self.print_paper {
            return self.clone();
        }
        let mut out = PipelineSettings { print_paper: paper, ..self.clone() };
        out.print.colour_compression = None;
        // A law lying at the paper left's own, a reset having stored it, follows the paper as an unset one does.
        let own = self.paper_sauce();
        out.print.colour_sauce = out.print.colour_sauce.filter(|&v| v != own);
        out.print.hue_bands = out.print.hue_bands.filter(|&v| v != own);
        out
    }

    /// Whether the frame shows its pure inversion, the window's shares as they are: one that prints on no paper.
    pub fn shows_inversion(&self) -> bool {
        self.paper().is_none()
    }
}
