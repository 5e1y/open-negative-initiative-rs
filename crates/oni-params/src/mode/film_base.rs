//! The bare film of a measured negative's roll, picked on one photo for the whole roll: a slide's white and a digital
//! photo's film are not read this way.

use super::{Gesture, Laying, Mode, Picked};
use crate::{Eyes, Prefs, Tab};
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, PipelineSettings};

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
        oni_i18n::marked("PICK FILM BASE")
    }

    fn hint(&self) -> &'static str {
        oni_i18n::marked("Click on bare film in the photo; Escape lets it go")
    }

    fn step(&self) -> &'static str {
        oni_i18n::marked("Pick the Film Base")
    }

    fn missed(&self) -> &'static str {
        oni_i18n::marked("Nothing could be read there: click inside the photo, on bare film.")
    }

    fn tab(&self) -> Tab {
        Tab::Colour
    }

    fn block(&self) -> &'static str {
        oni_i18n::marked("Film Base")
    }

    fn offered(&self, s: &PipelineSettings) -> bool {
        FilmBase::reference(s).is_some()
    }

    /// Its block rests folded once the base is picked; the studio keeps it open while the photo waits on it.
    fn folds(&self, s: &PipelineSettings) -> Option<bool> {
        FilmBase::reference(s).map(|r| r.base.is_some())
    }

    /// The disc the pick reads: its radius is in pixels of the measuring copy, the scan's long side read at `MEASURE_SIDE`.
    fn brush(&self, prefs: Prefs, scan: (f64, f64)) -> Option<f64> {
        let side = scan.0.max(scan.1);
        Some(prefs.base_radius * side / side.min(oni_measure::reader::MEASURE_SIDE).max(1.0))
    }

    fn note(&self) -> Option<&'static str> {
        Some(oni_i18n::marked("Pick the film base for more accurate blacks across your roll"))
    }

    fn disc(&self) -> Option<super::Disc> {
        Some(super::Disc::Picker)
    }

    fn loupe(&self) -> Option<&'static str> {
        Some(oni_i18n::marked("Pick the film base"))
    }

    fn awaited(&self, s: &PipelineSettings) -> bool {
        FilmBase::reference(s).is_some_and(|r| r.awaiting_base)
    }

    /// Read where the press landed, on the settings the roll was measured from, so the base belongs to the decode its
    /// frames are read on.
    fn read(&self, eyes: &dyn Eyes, path: &str, s: &PipelineSettings, gesture: &Gesture, prefs: Prefs) -> Option<Picked> {
        FilmBase::reference(s)?;
        let at = *gesture.points.first()?;
        let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
        let mut start = oni_measure::roll::start(s, s.mode, window, None, s.capture_stops);
        start.inverted_source = false;
        start.rgb_passes = s.rgb_passes.clone();
        eyes.base(path, &start, at, prefs.base_radius).map(Picked::Base)
    }

    fn lay(&self, picked: &Picked, s: &PipelineSettings) -> Option<Laying> {
        let Picked::Base(base) = picked else { return None };
        FilmBase::reference(s).map(|r| Laying::Roll(oni_measure::roll::rebased(r, *base, s.mode)))
    }

    /// The roll goes on with the blacks its frames read, written on every frame so no photo of it waits again.
    fn passed(&self, s: &PipelineSettings) -> Option<Laying> {
        FilmBase::reference(s).filter(|r| r.awaiting_base).map(|r| Laying::Roll(RollReference { awaiting_base: false, ..r.clone() }))
    }

    fn pass_step(&self) -> &'static str {
        oni_i18n::marked("Skip the Film Base")
    }
}
