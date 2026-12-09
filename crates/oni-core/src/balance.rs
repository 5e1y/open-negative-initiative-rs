//! The automatic balance key: it runs only on a click, reads the image through a measurement the
//! host provides, and writes only what it shows, one undoable step.

use oni_settings::axis::graduation;
use oni_settings::blocks::chroma_decompression;
use oni_settings::frame::RollReference;
use oni_settings::geometry::proposal;
use oni_settings::levels::{Levels, LevelsChannel};
use oni_settings::{AutoBalance, ConversionMode, PipelineSettings};

/// A channel's handles as fractions of the graduation window, not the densities the handles store.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Suggestion {
    pub black: f32,
    pub white: f32,
    pub mid: f32,
    pub shadows: f32,
    pub highlights: f32,
}

impl Suggestion {
    pub fn ends(black: f32, white: f32) -> Suggestion {
        Suggestion { black, white, mid: 0.5, shadows: 0.25, highlights: 0.75 }
    }
}

pub fn placed(suggestion: &Suggestion, mode: ConversionMode) -> Levels {
    Levels {
        black: graduation::value(suggestion.black, mode),
        white: graduation::value(suggestion.white, mode),
        mid: suggestion.mid,
        shadows: suggestion.shadows,
        highlights: suggestion.highlights,
    }
}

/// The two steps as one value: the gains, then each channel's ends at those gains.
#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub stops: [f32; 3],
    pub levels: [Suggestion; 3],
}

impl Balance {
    pub fn of(reference: &RollReference) -> Balance {
        Balance {
            stops: reference.stops,
            levels: [0, 1, 2].map(|c| Suggestion::ends(reference.black[c], reference.white[c])),
        }
    }
}

/// The balance laid on a frame; its fractions land on that frame's own axis.
pub fn applied(balance: &Balance, settings: &PipelineSettings) -> PipelineSettings {
    let mut out = settings.clone();
    out.gains.stops = balance.stops;
    // A key reads the film's own colour, unless the hand dialled that dose.
    if !settings.chroma_decompression_by_hand {
        out.chroma_decompression = chroma_decompression::BASE;
    }
    out.levels.red = placed(&balance.levels[0], settings.mode);
    out.levels.green = placed(&balance.levels[1], settings.mode);
    out.levels.blue = placed(&balance.levels[2], settings.mode);
    out
}

/// The Auto levels key's balance on a frame: gains and windows, no key named.
pub fn levelled(balance: &Balance, settings: &PipelineSettings) -> PipelineSettings {
    let mut out = applied(balance, settings);
    out.balance_method = None;
    out
}

/// A frame standing on its roll's reference, on the paper it names or none; no key named, so a paste inside the roll
/// carries every handle raw.
pub fn written(reference: &RollReference, settings: &PipelineSettings) -> PipelineSettings {
    let mut out = applied(&Balance::of(reference), settings);
    out.balance_method = None;
    out.roll_reference = Some(reference.clone());
    out
}

/// A frame of the roll on its reference picked again: each channel's ends where the roll's now lie, every other move of
/// the hand kept.
pub fn rebased(reference: &RollReference, settings: &PipelineSettings) -> PipelineSettings {
    let mut out = settings.clone();
    for (c, levels) in [&mut out.levels.red, &mut out.levels.green, &mut out.levels.blue].into_iter().enumerate() {
        levels.black = graduation::value(reference.black[c], settings.mode);
        levels.white = graduation::value(reference.white[c], settings.mode);
    }
    out.roll_reference = Some(reference.clone());
    out
}

/// A frame of its roll measured again: its gains and each channel's ends moved by what the roll's moved, so a move of
/// the hand rides on the new measure, every other setting kept, read as the new measure reads.
pub fn remeasured(old: &RollReference, new: &RollReference, settings: &PipelineSettings) -> PipelineSettings {
    const SPAN: f32 = 0.02;
    let (mut out, mode) = (settings.clone(), settings.mode);
    for (c, levels) in [&mut out.levels.red, &mut out.levels.green, &mut out.levels.blue].into_iter().enumerate() {
        let black = (graduation::fraction(levels.black, mode) + new.black[c] - old.black[c]).clamp(0.0, 1.0 - SPAN);
        let white = (graduation::fraction(levels.white, mode) + new.white[c] - old.white[c]).clamp(black + SPAN, 1.0);
        (levels.black, levels.white) = (graduation::value(black, mode), graduation::value(white, mode));
    }
    let (low, high) = oni_settings::blocks::Gains::RANGE;
    out.gains.stops = [0, 1, 2].map(|c| (settings.gains.stops[c] + new.stops[c] - old.stops[c]).clamp(low, high));
    out.camera_channels = new.camera_channels;
    out.roll_reference = Some(new.clone());
    out
}

/// No balance key named, the gains and per-channel windows at rest.
pub fn unbalanced(settings: &PipelineSettings) -> bool {
    let rest = PipelineSettings::rest(settings.mode, settings.decoded_from_mosaic);
    settings.balance_method.is_none()
        && settings.gains == rest.gains
        && LevelsChannel::PER_CHANNEL.iter().all(|&c| settings.levels.get(c) == rest.levels.get(c))
}

/// `adopt`: a frame never balanced opens where a balance begins, the window its key proposes armed;
/// a sheet drops the margin an earlier opening proposed, so it reads its grid. Whether it is armed.
/// A slide or a digital photo is never measured, so it never opens on a window (owner's call).
pub fn opening_window(settings: &mut PipelineSettings) -> bool {
    let sheet = settings.sheet.is_some();
    let armed = unbalanced(settings) && !sheet && settings.mode.is_measured();
    let g = &mut settings.geometry;
    if armed {
        g.propose_measure_window(false);
    }
    if sheet && g.measure_window == Some(proposal(g.crop, false)) {
        g.measure_window = None;
    }
    armed
}

/// What the balance key found on one frame: the roll it stands on, none for a slide, which is read
/// as it stands, and the full correction.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub reference: Option<RollReference>,
    /// Each channel's exposure on the print that would print the frame's light grey.
    pub filters: [f32; 3],
}

/// An outcome kept with the fingerprint of everything it was read from, as a session holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub fingerprint: String,
    /// The roll the frame was read on; none for a slide, read as it stands.
    pub reference: Option<RollReference>,
    pub filters: [f32; 3],
}

impl Kept {
    pub fn new(fingerprint: String, outcome: &Outcome) -> Kept {
        Kept { fingerprint, reference: outcome.reference.clone(), filters: outcome.filters }
    }

    /// The outcome when kept for `fingerprint`, never one read from anything else.
    pub fn outcome_for(&self, fingerprint: &str) -> Option<Outcome> {
        (self.fingerprint == fingerprint).then(|| Outcome { reference: self.reference.clone(), filters: self.filters })
    }

    /// As the sidecar keeps it.
    pub fn stored(&self) -> AutoBalance {
        AutoBalance { fingerprint: self.fingerprint.clone(), filters: self.filters, reference: self.reference.clone() }
    }

    /// From the sidecar's.
    pub fn of(stored: &AutoBalance) -> Kept {
        Kept { fingerprint: stored.fingerprint.clone(), reference: stored.reference.clone(), filters: stored.filters }
    }
}

pub use oni_settings::blocks::filter_balance::{Auto, WARMTH};

/// The outcome a choice lays: the key's correction kept, the filters the choice lays on it, a frame of no roll written
/// onto the one the outcome read; the photo keeps the choice until a hand moves its filters.
pub fn pressed(outcome: &Outcome, settings: &PipelineSettings, auto: Auto) -> PipelineSettings {
    if auto == Auto::Original {
        return original(settings);
    }
    let mut out = match (&settings.roll_reference, &outcome.reference) {
        (None, Some(reference)) => written(reference, settings),
        _ => settings.clone(),
    };
    out.balance_method = None;
    out.balance_filters = Some(outcome.filters);
    out.print.set_filters(auto.laid(outcome.filters));
    out.balance_mode = Some(auto);
    out
}

/// Original laid: the filters at rest, the photo as its decode holds it, with no reading and no roll written; the key's
/// correction kept for another choice.
pub fn original(s: &PipelineSettings) -> PipelineSettings {
    let mut out = s.clone();
    out.balance_method = None;
    out.print.set_filters(Auto::Original.laid([0.0; 3]));
    out.balance_mode = Some(Auto::Original);
    out
}

/// A rest's balance laid as a press lays it: the choice the rest laid, or Settings' where it laid none, on `read`, the
/// reading kept for the photo as it rests, so a Reset and a press on one choice lay one picture; with none, the rest.
pub fn rest_read(rested: PipelineSettings, read: Option<&Outcome>) -> PipelineSettings {
    match (rest_choice(&rested), read) {
        (Some(auto), Some(read)) => pressed(read, &rested, auto),
        _ => rested,
    }
}

/// The choice a rest lays its balance with: the one the rest laid, or Settings' where it laid none.
pub fn rest_choice(rested: &PipelineSettings) -> Option<Auto> {
    rested.auto_balance_mode().or(crate::auto::Modes::current().balance.filter(|_| automatic(rested)))
}

/// Whether Settings' automatic balance lays itself on the photo: a slide and a monochrome photo keep theirs.
pub fn automatic(s: &PipelineSettings) -> bool {
    !s.mode.is_slide() && !s.is_monochrome()
}

/// The choice a photo opens on: the one it shows, else `default` for one never balanced; none for one the hand balanced,
/// a slide, a monochrome photo or a frame still waiting on its roll.
pub fn opening_choice(s: &PipelineSettings, outcome: Option<&Outcome>, default: Option<Auto>) -> Option<Auto> {
    let unbalanced = s.balance_filters.is_none() && s.balance_mode.is_none() && s.print.filters() == [0.0; 3];
    let on_roll = match &s.roll_reference {
        Some(r) => !r.awaiting_base,
        None => outcome.is_none_or(|o| o.reference.is_none()),
    };
    match s.auto_balance_mode() {
        Some(own) => Some(own),
        None if unbalanced && on_roll && automatic(s) => default,
        None => None,
    }
}

/// The photo on its balance's reading as it opens, on `opening_choice`. Original reads nothing, so it lays with no reading
/// kept; the other choices wait on one.
pub fn opened(s: &PipelineSettings, outcome: Option<&Outcome>, default: Option<Auto>) -> Option<PipelineSettings> {
    let auto = opening_choice(s, outcome, default)?;
    let next = match outcome {
        _ if auto == Auto::Original => original(s),
        Some(o) => pressed(o, s, auto),
        None => return None,
    };
    (next != *s).then_some(next)
}

/// Every outcome carrying the mean of all their corrections; each keeps its own roll reference.
pub fn averaged(outcomes: &[Outcome]) -> Vec<Outcome> {
    let count = outcomes.len().max(1) as f32;
    let mut mean = [0.0f32; 3];
    for outcome in outcomes {
        for (sum, value) in mean.iter_mut().zip(outcome.filters) {
            *sum += value;
        }
    }
    let mean = mean.map(|v| v / count);
    outcomes.iter().map(|o| Outcome { reference: o.reference.clone(), filters: mean }).collect()
}

/// Reads one frame through the host's renderer: the store itself holds no pixels.
pub trait Measure {
    /// The key's outcome on the frame at `path` with these settings, `None` where nothing reads.
    fn balance(&self, path: &str, settings: &PipelineSettings) -> Option<Outcome>;
}

impl<F: Fn(&str, &PipelineSettings) -> Option<Outcome>> Measure for F {
    fn balance(&self, path: &str, settings: &PipelineSettings) -> Option<Outcome> {
        self(path, settings)
    }
}

/// How a press over several frames lands: each for itself, or every one on the mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Each,
    Average,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmeasurable(pub String);

impl std::fmt::Display for Unmeasurable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = std::path::Path::new(&self.0).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        f.write_str(&oni_i18n::tr!("{name}: nothing to balance. The file could not be read, or one of its channels is too flat to place points in.", name = oni_i18n::named(&name)))
    }
}

/// The frames to write, in order. Each lands what it read before an unreadable frame stops the
/// run; Average needs every reading, so one unreadable frame writes nothing.
pub fn run(
    frames: &[(String, PipelineSettings)],
    strategy: Strategy,
    measure: &dyn Measure,
) -> (Vec<(String, Outcome)>, Option<Unmeasurable>) {
    let mut found = Vec::with_capacity(frames.len());
    for (path, settings) in frames {
        match measure.balance(path, settings) {
            Some(outcome) => found.push((path.clone(), outcome)),
            None if strategy == Strategy::Each => return (found, Some(Unmeasurable(path.clone()))),
            None => return (Vec::new(), Some(Unmeasurable(path.clone()))),
        }
    }
    if strategy == Strategy::Average {
        let mean = averaged(&found.iter().map(|(_, o)| o.clone()).collect::<Vec<_>>());
        found = found.into_iter().map(|(p, _)| p).zip(mean).collect();
    }
    (found, None)
}

#[cfg(test)]
mod tests;
