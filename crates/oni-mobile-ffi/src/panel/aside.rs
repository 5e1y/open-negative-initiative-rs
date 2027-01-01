//! What the phone keeps out of its row of effects, and the choices it lays as a key beside a slider.

use super::{Key, prefs};
use oni_core::command::Command;
use oni_i18n::tr;
use oni_params::Param;
use oni_settings::PipelineSettings;

/// Sliders the owner hardly moves, left to the desktop beside each channel's gain and stretch: each stands in the phone's
/// row only while a photo carries one off its rest.
const ASIDE: [&str; 3] = ["tone.white-lift", "effects.vignette-reach", "effects.chrome"];

/// The window's two points, which Highlights and Shadows stand in for on a colour photo.
const POINTS: [&str; 2] = ["lighting.white", "lighting.black"];

/// Each choice of two the phone lays as a key beside a slider, after that slider.
pub(super) const BESIDE: [(&str, &str); 1] = [("effects.vignette", "effects.vignette-shape")];

/// Whether the phone keeps `p` out of its row on `s`, a black and white photo keeping its two points.
pub(super) fn aside(p: &Param, s: &PipelineSettings) -> bool {
    ASIDE.contains(&p.id) || [oni_params::FILTRATION, oni_params::STRETCH].contains(&p.block) || (POINTS.contains(&p.id) && !s.is_monochrome())
}

/// Whether a slider kept out of the row acts on `s`, off its rest, and so stands in it: no value acts unseen.
pub(super) fn moved_aside(p: &Param, s: &PipelineSettings) -> bool {
    let fresh = oni_core::compare::reference(s);
    p.slider().is_some_and(|k| {
        let stored = k.knob.get(s);
        !(p.idle)(s) && stored != k.knob.get(&fresh) && stored != k.rest.of(k.knob, s, oni_core::auto::Modes::current())
    })
}

/// A choice of two laid as one key beside the slider it shapes: its second option's name, pressed while that one is chosen.
pub(super) fn beside(p: &Param, s: &PipelineSettings, fresh: &PipelineSettings) -> Option<Key> {
    let (_, id) = BESIDE.iter().find(|(slider, _)| *slider == p.id)?;
    let oni_params::Control::Choice(c) = &oni_params::get(id)?.control else { return None };
    let second = (c.options)(s, prefs()).into_iter().nth(1)?;
    let on = |s: &PipelineSettings| (c.chosen)(s) == second.key;
    Some(Key { id: id.to_string(), label: tr(second.name).to_string(), pressed: on(s), departed: on(s) != on(fresh) })
}

/// The choice `id` names where the phone lays it as a key, and its option a press takes.
pub(super) fn turned_over(id: &str, s: &PipelineSettings) -> Option<Command> {
    BESIDE.iter().find(|(_, choice)| *choice == id)?;
    let oni_params::Control::Choice(c) = &oni_params::get(id)?.control else { return None };
    (c.options)(s, prefs()).into_iter().find(|e| e.key != (c.chosen)(s)).map(|e| c.taken(e.key))
}
