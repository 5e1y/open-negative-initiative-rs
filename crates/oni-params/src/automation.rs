//! What a parameter does on its own: it reads the photo at a stage of its render through the host's eyes, then lays
//! only what it shows. Each is its own algorithm, and any number may hang on one parameter.

use crate::stage::Stage;
use oni_core::auto::Modes;
use oni_core::balance::{self, Auto, Outcome};
use oni_settings::PipelineSettings;

/// The host's renderer, as an automation reads a photo through it.
pub trait Eyes {
    /// The balance key's reading: the walk to where the frame reads nearest grey (`oni_measure::key`).
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome>;
    /// The balance reading kept for the photo as it reads now, read nothing: what an opening may lay at once.
    fn kept_balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome>;
    /// The White point that lays the photo's lights on white.
    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32>;
    /// The bare film read in a disc of `radius` about `unit` on the scan, decoded and read on `start`.
    fn base(&self, path: &str, start: &PipelineSettings, unit: oni_settings::cg::Point, radius: f64) -> Option<[f32; 3]>;
}

/// What an automation does as a photo opens.
#[derive(Clone, Debug, PartialEq)]
pub enum Opening {
    /// Nothing: the photo opens as it is kept.
    Stays,
    /// The photo opens on these settings, its step left unrecorded.
    Lays(PipelineSettings),
    /// It waits on a reading: `read` makes it, then the opening is asked again.
    Reads,
}

/// What an automation read on a photo.
#[derive(Clone, Debug, PartialEq)]
pub enum Finding {
    /// Nothing read: what it lays needs no reading.
    Nothing,
    Balance(Outcome),
    White(f32),
}

/// An automatic action a parameter carries.
pub trait Automation: Send + Sync {
    /// Stable key, never shown.
    fn id(&self) -> &'static str;
    /// Its key's name, English; the screen translates it.
    fn label(&self) -> &'static str;
    /// The stage of the render it reads.
    fn looks_at(&self) -> Stage;
    /// Whether it acts on this photo.
    fn serves(&self, s: &PipelineSettings) -> bool;
    /// What it reads on the photo at `path`, none where its frame reads nothing.
    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings) -> Option<Finding>;
    /// The photo with what it read laid: only the values it shows.
    fn lay(&self, found: &Finding, s: &PipelineSettings) -> PipelineSettings;
    /// Whether the photo stands on what it laid, so its key shows pressed.
    fn shown(&self, s: &PipelineSettings) -> bool;
    /// What it lays as the photo at `path` opens, on what is kept for it; most lay only on a press.
    fn opening(&self, _eyes: &dyn Eyes, _path: &str, _s: &PipelineSettings) -> Opening {
        Opening::Stays
    }
}

/// Auto White Balance: FFCC's reading of the print's light, laid as one of its choices.
pub struct Balance(pub Auto);

impl Automation for Balance {
    fn id(&self) -> &'static str {
        match self.0 {
            Auto::Original => "balance.original",
            Auto::Neutral => "balance.neutral",
            Auto::Soft => "balance.soft",
            Auto::Warm => "balance.warm",
            Auto::Cold => "balance.cold",
        }
    }

    fn label(&self) -> &'static str {
        match self.0 {
            Auto::Original => "Original",
            Auto::Neutral => "Neutral",
            Auto::Soft => "Soft",
            Auto::Warm => "Warm",
            Auto::Cold => "Cold",
        }
    }

    fn looks_at(&self) -> Stage {
        Stage::Window
    }

    fn serves(&self, s: &PipelineSettings) -> bool {
        balance::automatic(s)
    }

    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings) -> Option<Finding> {
        // Original lays the filters at rest, which no reading moves.
        if self.0 == Auto::Original {
            return Some(Finding::Nothing);
        }
        eyes.balance(path, s).map(Finding::Balance)
    }

    fn lay(&self, found: &Finding, s: &PipelineSettings) -> PipelineSettings {
        match found {
            Finding::Balance(outcome) => balance::pressed(outcome, s, self.0),
            _ if self.0 == Auto::Original => balance::original(s),
            _ => s.clone(),
        }
    }

    fn shown(&self, s: &PipelineSettings) -> bool {
        s.auto_balance_mode() == Some(self.0)
    }

    /// A photo opens on the choice it shows, or Settings' if never balanced, laid on the reading kept for it.
    fn opening(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings) -> Opening {
        let default = Modes::current().balance;
        let kept = eyes.kept_balance(path, s);
        if balance::opening_choice(s, kept.as_ref(), default) != Some(self.0) {
            return Opening::Stays;
        }
        match balance::opened(s, kept.as_ref(), default) {
            Some(next) => Opening::Lays(next),
            None if kept.is_none() && self.0 != Auto::Original => Opening::Reads,
            None => Opening::Stays,
        }
    }
}

/// Auto White Point: the photo's lights laid on white, read before any Lighting move.
pub struct WhitePoint;

impl Automation for WhitePoint {
    fn id(&self) -> &'static str {
        "lighting.auto-white"
    }

    fn label(&self) -> &'static str {
        "Auto"
    }

    fn looks_at(&self) -> Stage {
        Stage::Window
    }

    fn serves(&self, s: &PipelineSettings) -> bool {
        oni_core::auto::whitens(s)
    }

    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings) -> Option<Finding> {
        eyes.white_point(path, s).map(Finding::White)
    }

    fn lay(&self, found: &Finding, s: &PipelineSettings) -> PipelineSettings {
        match found {
            Finding::White(white) => oni_core::auto::whitened(s, *white),
            _ => s.clone(),
        }
    }

    fn shown(&self, _: &PipelineSettings) -> bool {
        false
    }
}
