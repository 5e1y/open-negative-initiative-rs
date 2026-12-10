//! What a parameter does on its own: it reads the photo at a stage of its render through the host's eyes, then lays
//! only what it shows. Each is its own algorithm, and any number may hang on one parameter.

use crate::stage::Stage;
use oni_core::auto::{Found, Modes};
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
    /// The White point kept for the photo as it reads now, read nothing.
    fn kept_white(&self, path: &str, s: &PipelineSettings) -> Option<f32>;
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
    /// What a press does, shown under the pointer, English; empty where the label says it.
    fn tip(&self) -> &'static str {
        ""
    }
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
    /// What it lays as its block or the photo rests on `rested`: what it keeps for the photo as `read_on` renders it.
    fn rest(&self, _eyes: &dyn Eyes, _path: &str, _read_on: &PipelineSettings, rested: PipelineSettings) -> PipelineSettings {
        rested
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

    fn tip(&self) -> &'static str {
        match self.0 {
            Auto::Original => oni_i18n::marked("Leaves the frame's light as its decode holds it, with no balance, on the photos selected"),
            Auto::Neutral => oni_i18n::marked("Turns the frame's light all the way to grey, on the photos selected"),
            Auto::Soft => oni_i18n::marked("Turns the frame's light halfway to grey, on the photos selected"),
            Auto::Warm => oni_i18n::marked("Turns the frame's light to grey, then a little warmer, on the photos selected"),
            Auto::Cold => oni_i18n::marked("Turns the frame's light to grey, then a little cooler, on the photos selected"),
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

    /// A rest lays Settings' choice on the filters the photo keeps, then on the reading kept for it, as a press lays it;
    /// the key of the choice laid lays it all, the others nothing.
    fn rest(&self, eyes: &dyn Eyes, path: &str, read_on: &PipelineSettings, rested: PipelineSettings) -> PipelineSettings {
        let next = match Found::kept(read_on, Modes::current()).balance {
            Some((outcome, auto)) => balance::pressed(&outcome, &rested, auto),
            None => rested.clone(),
        };
        if balance::rest_choice(&next) != Some(self.0) {
            return rested;
        }
        balance::rest_read(next, eyes.kept_balance(path, read_on).as_ref())
    }
}

/// Auto White Point: the photo's lights laid on white, read before any Lighting move.
pub struct WhitePoint;

impl Automation for WhitePoint {
    fn id(&self) -> &'static str {
        "lighting.auto-white"
    }

    fn label(&self) -> &'static str {
        oni_i18n::marked("Auto")
    }

    fn tip(&self) -> &'static str {
        oni_i18n::marked("White point on this photo's own lights")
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

    /// A photo it serves with no reading kept waits on one, kept for its rests while Settings keeps the mode on; none lays it.
    fn opening(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings) -> Opening {
        match Modes::current().white && self.serves(s) && eyes.kept_white(path, s).is_none() {
            true => Opening::Reads,
            false => Opening::Stays,
        }
    }

    /// A rest lays the White point the photo keeps, then the reading kept for it, while Settings keeps the mode on.
    fn rest(&self, eyes: &dyn Eyes, path: &str, read_on: &PipelineSettings, rested: PipelineSettings) -> PipelineSettings {
        let next = match Found::kept(read_on, Modes::current()).white {
            Some(white) => oni_core::auto::whitened(&rested, white),
            None => rested,
        };
        oni_core::auto::rest_white(next, eyes.kept_white(path, read_on))
    }
}
