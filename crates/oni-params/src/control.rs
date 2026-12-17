//! How a hand sets a parameter: a slider, notched or free, a switch, a choice among named options, the keys of its
//! automations, or a plot of several values drawn and moved by hand.

use crate::readout::{Axis, Figure, Quantity, Readout};
use crate::rest::Rest;
use oni_core::knob::Knob;
use oni_core::{Command, Each};
use oni_settings::PipelineSettings;

/// The control a parameter is set with.
pub enum Control {
    Slider(Slider),
    Choice(Choice),
    /// One key a choice of its automations, the one the photo shows pressed.
    Keys,
    Drawn(Drawn),
    Switch(Switch),
}

/// On or off, laid as a switch: what the photo holds, the photo with it turned, and where it rests.
pub struct Switch {
    pub on: fn(&PipelineSettings) -> bool,
    pub set: fn(&PipelineSettings, bool) -> PipelineSettings,
    pub rest: fn(&PipelineSettings) -> bool,
}

impl Switch {
    /// The switch turned `on` on every frame it reaches, each keeping its own other values.
    pub fn turned(&self, on: bool) -> Command {
        let set = self.set;
        Command::Each(Each::new(move |_, s| set(s, on)))
    }
}

/// The plot a drawn control is laid on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    /// A tone curve per channel, points added and removed by hand (`crate::curves`).
    Curves,
    /// Eight hue bands on a wheel and three sliders (`crate::mixer`).
    Wheel,
    /// Five points along the light (`crate::curves`, the saturation's).
    Points,
    /// Each channel's window, five handles on one track (`crate::levels`).
    Window,
}

/// Several values on one plot: its kind, the stage whose count it lays under the hand, and whether the photo's values
/// stand off their rest; the parameter's `clears` lays that rest.
pub struct Drawn {
    pub drawing: Drawing,
    pub counts: Option<crate::Stage>,
    pub moved: fn(&PipelineSettings) -> bool,
}

/// A value moved along a track.
pub struct Slider {
    /// The one value of the settings it reads and writes.
    pub knob: Knob,
    pub range: (f32, f32),
    pub bend: Bend,
    pub readout: Readout,
    /// The colour axis its track runs along, whose end its readout names.
    pub axis: Option<Axis>,
    /// The track runs the other way: right lifts the black, the stored value falls.
    pub inverted: bool,
    pub notches: Notches,
    pub rest: Rest,
    /// Its readout on a scan whose long side is known, in that scan's pixels: a grain's width.
    pub on_scan: Option<fn(f32, f64) -> f32>,
    /// What lights its track, where its axis does not name the ends; its knob in the hue its value carries.
    pub fill: Fill,
    pub knob_hue: Option<Hue>,
}

/// A hue a track or a knob takes, which the interface's palette paints in each appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Red,
    Green,
    Blue,
    Cyan,
    Magenta,
    Yellow,
    White,
    Black,
}

/// What a track shows under its knob: lit from its left end up to it, lit in a hue there from faint to strong, a
/// gradient from one hue to the other, or brushed metal up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Level,
    Ramp(Hue),
    Bipolar(Hue, Hue),
    Metal,
}

/// How a track lays its range under the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bend {
    Even,
    /// Piecewise even either side of this value, which stands at the middle of the travel.
    Centre(f32),
}

/// Whether a slider steps through named levels.
#[derive(Clone, Copy)]
pub enum Notches {
    Off,
    /// The levels on these settings, lowest first, none where the photo takes none; each level's name.
    On { levels: fn(&PipelineSettings) -> Option<Vec<f32>>, names: fn(&PipelineSettings, usize) -> Option<&'static str> },
}

impl Slider {
    /// A slider on `knob` over `range`, read as `readout`: even, free, resting on the photo's import state.
    pub fn on(knob: Knob, range: (f32, f32), readout: Readout) -> Slider {
        let (fill, knob_hue) = (Fill::Level, None);
        Slider { knob, range, bend: Bend::Even, readout, axis: None, inverted: false, notches: Notches::Off, rest: Rest::Imported, on_scan: None, fill, knob_hue }
    }

    /// The fill its track shows: its axis's two ends where it runs along one, else its own.
    pub fn lit(&self) -> Fill {
        match self.axis {
            Some(Axis::Warmth) => Fill::Bipolar(Hue::Blue, Hue::Yellow),
            Some(Axis::Tint) => Fill::Bipolar(Hue::Green, Hue::Magenta),
            None => self.fill,
        }
    }

    /// The travel the track lays on these settings: the knob's own range.
    pub fn travel(&self, s: &PipelineSettings) -> (f32, f32) {
        self.knob.range(s).unwrap_or(self.range)
    }

    /// What the track shows for a stored value: flipped where it runs the other way.
    pub fn shown(&self, stored: f32) -> f32 {
        if self.inverted { -stored } else { stored }
    }

    /// The track's span in the shown sense.
    pub fn track(&self, s: &PipelineSettings) -> (f32, f32) {
        let (low, high) = self.travel(s);
        if self.inverted { (-high, -low) } else { (low, high) }
    }

    /// Where a stored value stands on the track, from 0 to 1.
    pub fn position(&self, s: &PipelineSettings, stored: f32) -> f32 {
        let (low, high) = self.track(s);
        position(self.shown(stored), (low, high), self.bend)
    }

    /// The stored value at `position`, on its nearest notch where it has notches.
    pub fn at(&self, s: &PipelineSettings, position: f32) -> f32 {
        let (low, high) = self.track(s);
        let stored = self.shown(value(position.clamp(0.0, 1.0), (low, high), self.bend));
        match self.levels(s) {
            Some(levels) => nearest(&levels, stored),
            None => stored,
        }
    }

    /// The levels it notches on, none where it slides freely.
    pub fn levels(&self, s: &PipelineSettings) -> Option<Vec<f32>> {
        match self.notches {
            Notches::On { levels, .. } => levels(s),
            Notches::Off => None,
        }
    }

    /// One notch, or a step of a hundredth of its travel, up or down from `stored`.
    pub fn stepped(&self, s: &PipelineSettings, stored: f32, up: bool) -> f32 {
        if let Some(levels) = self.levels(s) {
            let i = levels.iter().position(|l| (l - stored).abs() < 1e-4).unwrap_or_else(|| levels.partition_point(|l| *l < stored));
            let i = if up { (i + 1).min(levels.len() - 1) } else { i.saturating_sub(1) };
            return levels[i];
        }
        let (low, high) = self.travel(s);
        let step = (high - low) / 100.0 * if up { 1.0 } else { -1.0 };
        (stored + if self.inverted { -step } else { step }).clamp(low, high)
    }

    /// `by` units of the readout's last shown digit from `stored`, counted as the readout rounds it and held on the
    /// travel; on a notched slider, a notch its way.
    pub fn shown_steps(&self, s: &PipelineSettings, stored: f32, by: i32) -> f32 {
        match by {
            0 => stored,
            _ if self.levels(s).is_some() => self.stepped(s, stored, by > 0),
            _ => self.digits(s, stored, by),
        }
    }

    /// A number typed over the readout `readout` of `stored`: where the readout would write it, on a notched slider
    /// the notch nearest it; a word or the figure shown leaves the value as it stands, as a step of none does.
    pub fn typed(&self, s: &PipelineSettings, stored: f32, readout: &str, typed: &str) -> f32 {
        let free = match crate::typed::steps(readout, typed) {
            0 => stored,
            by => self.digits(s, stored, by),
        };
        self.levels(s).map_or(free, |levels| nearest(&levels, free))
    }

    fn digits(&self, s: &PipelineSettings, stored: f32, by: i32) -> f32 {
        let per_unit = self.readout.scaled(1.0) * 10f64.powi(self.readout.places() as i32);
        let digit = (f64::from(self.shown(stored)) * per_unit).round_ties_even();
        let (low, high) = self.track(s);
        self.shown((((digit + f64::from(by)) / per_unit) as f32).clamp(low, high))
    }

    /// The readout of a stored value, after its axis's end; a grain's width in the scan's pixels once `long` is known.
    pub fn readout(&self, stored: f32, long: Option<f64>) -> String {
        match (self.on_scan, long) {
            (Some(f), Some(long)) => Readout::Pixels.along(self.axis, f(stored, long)),
            _ => self.readout.along(self.axis, self.shown(stored)),
        }
    }

    /// `readout` set apart for a screen in `language`.
    pub fn figure(&self, stored: f32, long: Option<f64>, language: oni_i18n::Language) -> Figure {
        let figure = match (self.on_scan, long) {
            (Some(f), Some(long)) => Readout::Pixels.figure(f(stored, long), language),
            _ => self.readout.figure(self.shown(stored), language),
        };
        match self.axis {
            Some(axis) => axis.leant(figure, language),
            None => figure,
        }
    }

    /// `figure` at one more place, the readout a slow, fine move shows.
    pub fn figure_fine(&self, stored: f32, long: Option<f64>, language: oni_i18n::Language) -> Figure {
        let figure = match (self.on_scan, long) {
            (Some(f), Some(long)) => Readout::Pixels.figure_finer(f(stored, long), 1, language),
            _ => self.readout.figure_finer(self.shown(stored), 1, language),
        };
        match self.axis {
            Some(axis) => axis.leant(figure, language),
            None => figure,
        }
    }

    /// What its value is, which settles the units its readout may write.
    pub fn quantity(&self) -> Quantity {
        Quantity::of(self.knob)
    }

    /// The name of the level the value stands on, none off its levels.
    pub fn level_name(&self, s: &PipelineSettings, stored: f32) -> Option<&'static str> {
        let Notches::On { levels, names } = self.notches else { return None };
        let rank = levels(s)?.iter().position(|l| (l - stored).abs() < 1e-4)?;
        names(s, rank)
    }
}

/// The level of `levels` nearest `v`.
pub fn nearest(levels: &[f32], v: f32) -> f32 {
    levels.iter().copied().min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v)
}

/// Where `value` stands on a track from `low` to `high`, from 0 to 1.
pub fn position(value: f32, (low, high): (f32, f32), bend: Bend) -> f32 {
    if high <= low {
        return 0.0;
    }
    match bend {
        Bend::Centre(c) if c > low && c < high => {
            if value <= c { 0.5 * (value - low) / (c - low) } else { 0.5 + 0.5 * (value - c) / (high - c) }
        }
        _ => (value - low) / (high - low),
    }
}

/// The exact inverse of `position`, or a knob drifts under the hand one round trip at a time.
pub fn value(position: f32, (low, high): (f32, f32), bend: Bend) -> f32 {
    match bend {
        Bend::Centre(c) if c > low && c < high => {
            if position <= 0.5 { low + 2.0 * position * (c - low) } else { c + 2.0 * (position - 0.5) * (high - c) }
        }
        _ => low + position * (high - low),
    }
}

/// A choice among named options, as a menu lays them.
pub struct Choice {
    /// Every option on these settings and what the photo's decode found, in the menu's order.
    pub options: fn(&PipelineSettings, crate::Prefs) -> Vec<Entry>,
    /// The key of the option the photo stands on, none for the option keyed none.
    pub chosen: fn(&PipelineSettings) -> Option<&'static str>,
    /// The photo on the option keyed `key`.
    pub choose: fn(&PipelineSettings, Option<&str>) -> PipelineSettings,
}

impl Choice {
    /// The option keyed `key` taken on every frame it reaches, each on its own settings, its other values kept.
    pub fn taken(&self, key: Option<&str>) -> Command {
        let (choose, key) = (self.choose, key.map(str::to_string));
        Command::Each(Each::new(move |_, s| choose(s, key.as_deref())))
    }
}

/// One option: its key, none for the option that lays nothing, its name and the group it is listed under.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: Option<&'static str>,
    pub name: &'static str,
    pub group: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_centred_track_returns_the_value_it_was_given() {
        let range = (0.5, 3.0);
        for v in [0.5, 0.8, 1.0, 1.4, 3.0] {
            let back = value(position(v, range, Bend::Centre(1.0)), range, Bend::Centre(1.0));
            assert!((back - v).abs() < 1e-6, "{v} came back as {back}");
        }
        // Twin: an even track puts the centre value off the middle.
        assert!((position(1.0, range, Bend::Even) - 0.5).abs() > 0.1);
    }

    #[test]
    fn the_window_points_and_the_channels_carry_their_hues() {
        let track = |id: &str| crate::get(id).and_then(|p| p.slider()).map(|k| (k.lit(), k.knob_hue));
        assert_eq!(track("lighting.white"), Some((Fill::Ramp(Hue::White), Some(Hue::White))));
        assert_eq!(track("lighting.black"), Some((Fill::Ramp(Hue::Black), Some(Hue::Black))));
        assert_eq!(track("channels.green-white"), Some((Fill::Ramp(Hue::Green), None)));
        assert_eq!(track("channels.red-mid"), Some((Fill::Bipolar(Hue::Cyan, Hue::Red), None)));
        assert_eq!(track("colour.temperature"), Some((Fill::Bipolar(Hue::Blue, Hue::Yellow), None)), "an axis names its ends");
        // Twin: Exposure lights its track plainly, on the keycap's knob.
        assert_eq!(track("lighting.exposure"), Some((Fill::Level, None)));
    }

    #[test]
    fn a_value_lands_on_its_nearest_level() {
        assert_eq!(nearest(&[0.0, 0.2, 0.5], 0.33), 0.2);
        // Twin: past the middle of two levels, the upper one.
        assert_eq!(nearest(&[0.0, 0.2, 0.5], 0.4), 0.5);
    }
}
