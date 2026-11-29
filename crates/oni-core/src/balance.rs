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

/// Whether Settings' automatic balance lays itself on the photo: a slide and a monochrome photo keep theirs.
pub fn automatic(s: &PipelineSettings) -> bool {
    !s.mode.is_slide() && !s.is_monochrome()
}

/// The photo on its balance's reading as it opens: one showing a choice follows the correction read, one never balanced
/// takes `default`; one the hand balanced, a slide, a monochrome photo or a frame still waiting on its roll stays.
pub fn opened(s: &PipelineSettings, outcome: &Outcome, default: Option<Auto>) -> Option<PipelineSettings> {
    let unbalanced = s.balance_filters.is_none() && s.balance_mode.is_none() && s.print.filters() == [0.0; 3];
    let on_roll = match &s.roll_reference {
        Some(r) => !r.awaiting_base,
        None => outcome.reference.is_none(),
    };
    let auto = match s.auto_balance_mode() {
        Some(own) => own,
        None if unbalanced && on_roll && automatic(s) => default?,
        None => return None,
    };
    let next = pressed(outcome, s, auto);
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
mod tests {
    use super::*;
    use oni_settings::Id;

    fn reference() -> RollReference {
        RollReference { id: Id::new(), stops: [0.2, 0.0, -0.3], black: [0.1, 0.12, 0.15], white: [0.8, 0.82, 0.9], base: None, median: None, awaiting_base: false }
    }

    #[test]
    fn a_kept_outcome_reads_back_whole_for_its_fingerprint_alone() {
        let outcome = Outcome { reference: Some(RollReference { median: Some([0.4, 0.5, 0.6]), ..reference() }), filters: [0.31, 0.06, -0.37] };
        let kept = Kept::new("a1".into(), &outcome);
        let back = Kept::of(&kept.stored());
        assert_eq!(back.outcome_for("a1"), Some(outcome));
        // Twin: kept for another fingerprint, it is never served.
        assert_eq!(back.outcome_for("a2"), None);
    }

    #[test]
    fn a_frame_written_onto_its_roll_takes_the_rolls_gains_and_windows() {
        let r = reference();
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let on = written(&r, &rest);
        assert_eq!(on.gains.stops, r.stops);
        assert_eq!(on.levels.blue.black, graduation::value(0.15, ConversionMode::Negative));
        assert_eq!(on.roll_reference.as_ref(), Some(&r));
        // Twin: the same fraction placed in positive mode lands elsewhere on the axis.
        assert_ne!(on.levels.blue.black, graduation::value(0.15, ConversionMode::Positive));
    }

    #[test]
    fn soft_lays_half_of_neutral_and_warm_and_cold_move_its_temperature() {
        let outcome = Outcome { reference: Some(reference()), filters: [0.37, -0.11, -0.26] };
        let s = PipelineSettings::rest(ConversionMode::Negative, true);
        let [neutral, soft, warm, cold] = Auto::ALL.map(|a| pressed(&outcome, &s, a));
        assert_eq!(neutral.print.filters(), outcome.filters);
        assert_eq!(soft.print.filters(), neutral.print.filters().map(|f| f * 0.5), "Soft is exactly half of Neutral");
        let temperature = |p: &PipelineSettings| p.print.filters()[0] - p.print.filters()[2];
        let tint = |p: &PipelineSettings| (p.print.filters()[0] + p.print.filters()[2]) / 2.0 - p.print.filters()[1];
        assert!((temperature(&warm) - temperature(&neutral) - WARMTH).abs() < 1e-6 && (tint(&warm) - tint(&neutral)).abs() < 1e-6);
        assert!((temperature(&cold) - temperature(&neutral) + WARMTH).abs() < 1e-6 && (tint(&cold) - tint(&neutral)).abs() < 1e-6);
        for (p, a) in [(&neutral, Auto::Neutral), (&soft, Auto::Soft), (&warm, Auto::Warm), (&cold, Auto::Cold)] {
            assert_eq!((p.balance_filters, p.auto_balance_mode()), (Some(outcome.filters), Some(a)), "{a:?} keeps the bare correction and shows itself");
        }
        // Twins: Warm is not Neutral, and a filter the hand moves shows no choice.
        assert_ne!(warm.print.filters(), neutral.print.filters());
        let moved = crate::knob::Knob::Temperature.set(&warm, 0.1);
        assert_eq!(moved.auto_balance_mode(), None);
    }

    #[test]
    fn average_gives_every_frame_the_mean_and_an_unreadable_frame_stops_the_run() {
        let r = reference();
        let frames: Vec<(String, PipelineSettings)> =
            ["a", "b"].iter().map(|p| (p.to_string(), PipelineSettings::default())).collect();
        let measure = |path: &str, _: &PipelineSettings| {
            Some(Outcome { reference: Some(r.clone()), filters: if path == "a" { [0.2, 0.0, 0.0] } else { [0.4, 0.0, 0.0] } })
        };
        let each = run(&frames, Strategy::Each, &measure).0;
        let mean = run(&frames, Strategy::Average, &measure).0;
        assert_eq!((each[0].1.filters[0], each[1].1.filters[0]), (0.2, 0.4));
        assert!((mean[0].1.filters[0] - 0.3).abs() < 1e-6 && mean[0].1.filters == mean[1].1.filters);
        // Twin: an unreadable frame stops Each after the frames before it, and Average before any.
        let blind = |path: &str, s: &PipelineSettings| if path == "b" { None } else { measure(path, s) };
        let (landed, failure) = run(&frames, Strategy::Each, &blind);
        assert_eq!((landed.len(), failure), (1, Some(Unmeasurable("b".into()))));
        assert!(run(&frames, Strategy::Average, &blind).0.is_empty());
    }

    #[test]
    fn a_frame_never_balanced_opens_with_its_window_proposed_and_armed() {
        let mut fresh = PipelineSettings::rest(ConversionMode::Negative, true);
        assert!(opening_window(&mut fresh));
        assert_eq!(fresh.geometry.measure_window, Some(proposal(fresh.geometry.crop, false)));
        // A slide, never measured, opens as it stands: no window proposed, none armed.
        let mut slide = PipelineSettings::rest(ConversionMode::Positive, true);
        assert!(unbalanced(&slide) && !opening_window(&mut slide) && slide.geometry.measure_window.is_none());
        let mut balanced = written(&reference(), &PipelineSettings::rest(ConversionMode::Negative, true));
        assert!(!unbalanced(&balanced));
        assert!(!opening_window(&mut balanced) && balanced.geometry.measure_window.is_none(), "a balanced frame opens as it was");
        let mut named = PipelineSettings::rest(ConversionMode::Negative, true);
        named.balance_method = Some("balance".into());
        assert!(!unbalanced(&named), "a key named is a balance");
        // A sheet reads its grid: the margin an earlier opening proposed is dropped, never proposed again.
        let mut sheet = PipelineSettings::rest(ConversionMode::Negative, true);
        sheet.sheet = Some(oni_settings::frame::ContactSheetGrid { columns: 2, rows: 1, frames: 2, tile: oni_settings::cg::Size { width: 1.0, height: 1.0 }, margin: 0.0, windows: None });
        sheet.geometry.measure_window = Some(proposal(sheet.geometry.crop, false));
        assert!(!opening_window(&mut sheet));
        assert_eq!(sheet.geometry.measure_window, None);
        // Twin: a window the hand drew on the sheet stays.
        let drawn = oni_settings::cg::Rect { x: 0.2, y: 0.2, width: 0.3, height: 0.3 };
        sheet.geometry.measure_window = Some(drawn);
        opening_window(&mut sheet);
        assert_eq!(sheet.geometry.measure_window, Some(drawn));
    }

    #[test]
    fn a_photo_opens_on_its_own_choice_or_the_default_and_the_hand_s_balance_stays() {
        let (read, again) = (Outcome { reference: None, filters: [0.3, -0.1, -0.2] }, Outcome { reference: None, filters: [-0.2, 0.0, 0.2] });
        let on_roll = PipelineSettings { roll_reference: Some(reference()), ..PipelineSettings::rest(ConversionMode::Negative, true) };
        let opened_warm = opened(&on_roll, &read, Some(Auto::Warm)).expect("a photo never balanced takes the default");
        assert_eq!(opened_warm, pressed(&read, &on_roll, Auto::Warm));
        let cold = pressed(&read, &on_roll, Auto::Cold);
        assert_eq!(opened(&cold, &again, Some(Auto::Warm)), Some(pressed(&again, &cold, Auto::Cold)), "a choice follows its reading");
        assert_eq!(opened(&cold, &read, Some(Auto::Warm)), None, "the same reading lays nothing");
        // Twins: no default, the hand's filters, a slide, a monochrome photo, a roll waiting on its base or a frame on none.
        assert_eq!(opened(&on_roll, &read, None), None);
        assert_eq!(opened(&crate::knob::Knob::Temperature.set(&cold, 0.1), &again, Some(Auto::Warm)), None);
        let awaiting = RollReference { awaiting_base: true, ..reference() };
        for s in [
            PipelineSettings { mode: ConversionMode::Positive, ..on_roll.clone() },
            PipelineSettings { mode: ConversionMode::Monochrome, ..on_roll.clone() },
            PipelineSettings { roll_reference: Some(awaiting), ..on_roll.clone() },
            PipelineSettings::rest(ConversionMode::Negative, true),
        ] {
            assert_eq!(opened(&s, &Outcome { reference: Some(reference()), ..read.clone() }, Some(Auto::Warm)), None, "{:?}", s.mode);
        }
    }
}
