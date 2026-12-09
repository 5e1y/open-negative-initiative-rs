//! Where a parameter rests: the value its track's tick marks, a double click lays and its block's reset writes.

use oni_core::auto::{Found, Modes};
use oni_core::knob::Knob;
use oni_settings::PipelineSettings;

/// What a parameter's rest is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// The photo's import state in its mode and decode, what the automatic modes found on it laid.
    Imported,
    /// The import state bare, whatever the modes laid: a double click centres it.
    Centred,
    /// The gains its roll's window rests on, a slide's measure's, a digital photo's film's reference.
    Gains,
    /// Its paper's own, the import state's elsewhere.
    Paper,
    /// Where its own film lays it, on a digital photo.
    Film,
}

impl Rest {
    /// The rest of `knob` on the photo `s` under the automatic modes `modes`.
    pub fn of(self, knob: Knob, s: &PipelineSettings, modes: Modes) -> f32 {
        let bare = PipelineSettings::rest(s.mode, s.decoded_from_mosaic);
        let mut rest = if self == Rest::Centred { bare } else { Found::kept(s, modes).laid(&bare) };
        match self {
            Rest::Gains => {
                let film = s.film().map(|f| f.stock.reference().stops);
                let stops = s.roll_reference.as_ref().map(|r| r.stops).or(s.measured_gains).or(film).unwrap_or([0.0; 3]);
                rest = s.clone();
                rest.gains.stops = stops;
            }
            Rest::Paper => rest.print_paper = s.print_paper,
            Rest::Film => {
                if let Some(film) = s.film() {
                    rest = rest.picking(film.stock);
                }
            }
            Rest::Imported | Rest::Centred => {}
        }
        knob.get(&rest)
    }
}
