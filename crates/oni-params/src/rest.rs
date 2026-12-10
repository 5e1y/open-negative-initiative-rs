//! Where a parameter rests: the value its track's tick marks, a double click lays and its block's reset writes; a
//! block's reset and the photo's lay their parameters' rests, then what each automation keeps for the photo.

use crate::{Eyes, Prefs, Tab};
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

/// The photo `live` at `path` with the block's sliders shown at their rests, then what its automations keep for it.
pub fn block(tab: Tab, name: &str, prefs: Prefs, eyes: &dyn Eyes, path: &str, live: &PipelineSettings) -> PipelineSettings {
    let modes = Modes::current();
    let params: Vec<_> = crate::in_block(tab, name).filter(|p| (p.shown)(live, prefs)).collect();
    let mut next = live.clone();
    for k in params.iter().filter_map(|p| p.slider()) {
        next = k.knob.set(&next, k.rest.of(k.knob, live, modes));
    }
    for w in params.iter().filter_map(|p| p.switch()) {
        next = (w.set)(&next, (w.rest)(live));
    }
    params.iter().filter_map(|p| p.clears).for_each(|clear| clear(&mut next));
    let next = params.iter().flat_map(|p| &p.automations).fold(next, |next, a| a.rest(eyes, path, live, next));
    crate::mode::all().iter().filter(|m| m.tab() == tab).fold(next, |next, m| m.rest(&next, name).unwrap_or(next))
}

/// The photo `live` at `path` back to its imported state, each automation laying what it keeps on the state so far.
pub fn photo(eyes: &dyn Eyes, path: &str, live: &PipelineSettings) -> PipelineSettings {
    let blank = oni_core::parameters::reset_blank(live);
    crate::all().iter().flat_map(|p| &p.automations).fold(blank, |next, a| a.rest(eyes, path, &next.clone(), next))
}
