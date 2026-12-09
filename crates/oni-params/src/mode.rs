//! Every mode of the editor as one module: a way the canvas takes the hand for a while, armed from its key and let go
//! by a press, its key again or Escape. A mode holds where its key sits, when the photo offers it or waits on it, the
//! pointer it draws, what a press reads on the scan and what that reading lays.

use crate::{Eyes, Prefs, Tab};
use oni_settings::cg::Point;
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, PipelineSettings};

/// What a press read.
#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    /// The bare film's transmission, per channel, on the decode the roll is read on.
    Base([f32; 3]),
}

/// What a mode lays.
#[derive(Clone, Debug, PartialEq)]
pub enum Laying {
    /// A reference laid on every frame of its roll, each frame rebased on it, the open photo's balance read again on it.
    Roll(RollReference),
}

pub trait Mode: Sync {
    /// Stable key, never shown.
    fn id(&self) -> &'static str;
    /// The key's label, English; the screen translates it.
    fn label(&self) -> &'static str;
    /// What the hand does while it is armed.
    fn hint(&self) -> &'static str;
    /// The name of the step a reading lays.
    fn step(&self) -> &'static str;
    /// Told when a press read nothing.
    fn missed(&self) -> &'static str;
    fn tab(&self) -> Tab;
    /// The block its key sits in, English, laid first in its tab.
    fn block(&self) -> &'static str;
    /// Whether the open photo offers it.
    fn offered(&self, s: &PipelineSettings) -> bool;
    /// Whether the photo waits on it before the rest of its tab means anything: armed as the photo opens.
    fn awaited(&self, _s: &PipelineSettings) -> bool {
        false
    }
    /// The disc the pointer draws, its radius in pixels of the measuring copy's long side.
    fn disc(&self, _prefs: Prefs) -> Option<f64> {
        None
    }
    /// A press at `unit` on the scan, in fractions, read off the interface thread.
    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings, unit: Point, prefs: Prefs) -> Option<Picked>;
    /// What a reading lays on the photo as it stands.
    fn lay(&self, picked: &Picked, s: &PipelineSettings) -> Option<Laying>;
    /// What its pass key lays while the photo waits on it: the photo going on without it.
    fn passed(&self, _s: &PipelineSettings) -> Option<Laying> {
        None
    }
    /// The label of its pass key, English.
    fn pass_label(&self) -> &'static str {
        "Skip"
    }
    /// The name of the step its pass key lays.
    fn pass_step(&self) -> &'static str;
}

/// The bare film of a measured negative's roll, picked on one photo for the whole roll: a slide's white and a digital
/// photo's film are not read this way.
pub struct FilmBase;

impl FilmBase {
    fn reference(s: &PipelineSettings) -> Option<&RollReference> {
        let negative = matches!(s.mode, ConversionMode::Negative | ConversionMode::Monochrome);
        s.roll_reference.as_ref().filter(|_| negative && s.sheet.is_none())
    }
}

impl Mode for FilmBase {
    fn id(&self) -> &'static str {
        "film_base.pick"
    }

    fn label(&self) -> &'static str {
        "PICK FILM BASE"
    }

    fn hint(&self) -> &'static str {
        "Click on bare film in the photo; Escape lets it go"
    }

    fn step(&self) -> &'static str {
        "Pick the Film Base"
    }

    fn missed(&self) -> &'static str {
        "Nothing could be read there: click inside the photo, on bare film."
    }

    fn pass_step(&self) -> &'static str {
        "Skip the Film Base"
    }

    fn tab(&self) -> Tab {
        Tab::Colour
    }

    fn block(&self) -> &'static str {
        "Film Base"
    }

    fn offered(&self, s: &PipelineSettings) -> bool {
        FilmBase::reference(s).is_some()
    }

    fn awaited(&self, s: &PipelineSettings) -> bool {
        FilmBase::reference(s).is_some_and(|r| r.awaiting_base)
    }

    fn disc(&self, prefs: Prefs) -> Option<f64> {
        Some(prefs.base_radius)
    }

    /// Read on the settings the roll was measured from, so the base belongs to the decode its frames are read on.
    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings, unit: Point, prefs: Prefs) -> Option<Picked> {
        FilmBase::reference(s)?;
        let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
        let mut start = oni_measure::roll::start(s, s.mode, window, None, s.capture_stops);
        start.inverted_source = false;
        start.rgb_passes = s.rgb_passes.clone();
        eyes.base(path, &start, unit, prefs.base_radius).map(Picked::Base)
    }

    fn lay(&self, picked: &Picked, s: &PipelineSettings) -> Option<Laying> {
        let Picked::Base(base) = picked;
        FilmBase::reference(s).map(|r| Laying::Roll(oni_measure::roll::rebased(r, *base, s.mode)))
    }

    /// The roll goes on with the blacks its frames read, written on every frame so no photo of it waits again.
    fn passed(&self, s: &PipelineSettings) -> Option<Laying> {
        FilmBase::reference(s).filter(|r| r.awaiting_base).map(|r| Laying::Roll(RollReference { awaiting_base: false, ..r.clone() }))
    }
}

static MODES: [&dyn Mode; 1] = [&FilmBase];

/// Every mode, in the panel's order.
pub fn all() -> &'static [&'static dyn Mode] {
    &MODES
}

pub fn get(id: &str) -> Option<&'static dyn Mode> {
    all().iter().copied().find(|m| m.id() == id)
}

/// The modes whose keys sit in `block` of `tab`.
pub fn in_block(tab: Tab, block: &str) -> impl Iterator<Item = &'static dyn Mode> {
    all().iter().copied().filter(move |m| m.tab() == tab && m.block() == block)
}

#[cfg(test)]
mod tests;
