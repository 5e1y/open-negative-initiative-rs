//! The Per-Channel Levels block: each channel's window on one track under its histogram, five handles, its black and
//! white ends, which Prepare the Roll sets, its midpoint, shadows and highlights; every move one write on the density axis.

use crate::readout::{Unit, number};
use oni_core::{Channel, Command, Each, Handle, Knob};
use oni_settings::PipelineSettings;
use oni_settings::levels::{Levels, LevelsChannel, LevelsSet};

/// The handles in drawing order: the ends last, so they stand in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Shadows,
    Mid,
    Highlights,
    Black,
    White,
}

impl Grip {
    pub const ALL: [Grip; 5] = [Grip::Shadows, Grip::Mid, Grip::Highlights, Grip::Black, Grip::White];
    /// Left to right on the track, as the readouts read.
    pub(crate) const READING: [Grip; 5] = [Grip::Black, Grip::Shadows, Grip::Mid, Grip::Highlights, Grip::White];

    /// Its readout's name, English; the screen translates it.
    pub fn name(self) -> &'static str {
        match self {
            Grip::Black => oni_i18n::marked("Black"),
            Grip::Shadows => oni_i18n::marked("Shadows"),
            Grip::Mid => oni_i18n::marked("Mid"),
            Grip::Highlights => oni_i18n::marked("Highs"),
            Grip::White => oni_i18n::marked("White"),
        }
    }

    /// The grey its knob is tinted with, from black to white.
    pub fn grey(self) -> f32 {
        match self {
            Grip::Black => 0.0,
            Grip::Shadows => 0.25,
            Grip::Mid => 0.5,
            Grip::Highlights => 0.75,
            Grip::White => 1.0,
        }
    }

    fn handle(self) -> Handle {
        match self {
            Grip::Black => Handle::Black,
            Grip::Shadows => Handle::Shadows,
            Grip::Mid => Handle::Mid,
            Grip::Highlights => Handle::Highlights,
            Grip::White => Handle::White,
        }
    }

    /// What its knob holds: an end's density, an inner point's stored share.
    fn handle_value(self, l: &Levels) -> f32 {
        match self {
            Grip::Black => l.black,
            Grip::Shadows => l.shadows,
            Grip::Mid => l.mid,
            Grip::Highlights => l.highlights,
            Grip::White => l.white,
        }
    }

    fn value(self, l: &Levels) -> f32 {
        match self {
            Grip::Mid => l.display_mid(),
            Grip::Shadows => l.display_shadows(),
            Grip::Highlights => l.display_highlights(),
            Grip::Black => l.black,
            Grip::White => l.white,
        }
    }
}

/// The block's tabs, R, G and B.
pub const CHANNELS: [LevelsChannel; 3] = LevelsChannel::PER_CHANNEL;

/// Where `grip` of `channel` stands on the track, from 0 to 1.
pub fn place(s: &PipelineSettings, channel: LevelsChannel, grip: Grip) -> f32 {
    channel.position_of_value(grip.value(&s.levels.get(channel)), s.mode).clamp(0.0, 1.0)
}

/// `s` with `grip` of `channel` moved to `position` of the track.
pub fn moved(s: &PipelineSettings, channel: LevelsChannel, grip: Grip, position: f32) -> PipelineSettings {
    // A handle laid where it stands keeps its value, never the track's round trip nor the track's end past it.
    if position == place(s, channel, grip) {
        return s.clone();
    }
    let asked = channel.value_at_position(position, s.mode);
    let mut l = s.levels.get(channel);
    match grip {
        Grip::Black => l.set_black(asked),
        Grip::White => l.set_white(asked),
        Grip::Shadows => l.set_display_shadows(asked),
        Grip::Highlights => l.set_display_highlights(asked),
        Grip::Mid => l.set_display_mid(asked),
    }
    let mut next = s.clone();
    next.levels.set(channel, l);
    next
}

/// The store's knob for `grip` of `channel`.
pub fn knob(grip: Grip, channel: LevelsChannel) -> Knob {
    let c = match channel {
        LevelsChannel::Green => Channel::Green,
        LevelsChannel::Blue => Channel::Blue,
        _ => Channel::Red,
    };
    Knob::Level(c, grip.handle())
}

/// Each handle `after` stands moved off `before` as one step of its knob, which frames together move by the same
/// distance from their own window.
pub fn steps(before: &PipelineSettings, after: &PipelineSettings) -> Vec<Command> {
    let knobs = CHANNELS.into_iter().flat_map(|c| Grip::ALL.map(|g| knob(g, c)));
    knobs.filter_map(|knob| Some(knob.get(after) - knob.get(before)).filter(|by| *by != 0.0).map(|by| Command::Step { knob, by })).collect()
}

/// A double click's rest of `grip` of `channel` alone, on the bare axis, each frame shown on its own axis's rest: an
/// inner point at its quarter between its neighbours.
pub fn rested(channel: LevelsChannel, grip: Grip) -> Command {
    let knob = knob(grip, channel);
    Command::Each(Each::new(move |_, s| knob.set(s, grip.handle_value(&LevelsSet::resting(channel, s.mode, s.density_ceiling)))))
}

/// The handle a press at `at` of the track catches, within `reach` of it, the front one first.
pub fn caught(s: &PipelineSettings, channel: LevelsChannel, at: f32, reach: f32) -> Option<Grip> {
    Grip::ALL.into_iter().rev().find(|g| (place(s, channel, *g) - at).abs() <= reach)
}

/// The handle a scroll at `at` of the track moves: the one caught there, else the nearest, front to back.
pub fn scrolled(s: &PipelineSettings, channel: LevelsChannel, at: f32, reach: f32) -> Grip {
    let distance = |g: Grip| (place(s, channel, g) - at).abs();
    let nearest = Grip::ALL.into_iter().rev().fold(Grip::White, |best, g| if distance(g) < distance(best) { g } else { best });
    caught(s, channel, at, reach).unwrap_or(nearest)
}

/// The windows the block rests on: the roll's measure where the photo stands on one, a digital photo's film's own, else
/// the bare axis.
pub fn resting(s: &PipelineSettings) -> LevelsSet {
    match (&s.roll_reference, s.film()) {
        (Some(reference), _) => oni_core::balance::written(reference, s).levels,
        (None, Some(film)) => film.stock.reference().levels(),
        (None, None) => LevelsSet::neutral(s.mode, s.density_ceiling),
    }
}

/// `s` with the three channels' windows at their rest, the linked and luma ones kept.
pub fn rest(s: &PipelineSettings) -> PipelineSettings {
    let rest = resting(s);
    let mut next = s.clone();
    for c in CHANNELS {
        next.levels.set(c, rest.get(c));
    }
    next
}

/// Which channels' windows stand off their rest: their tabs are marked.
pub fn marked(s: &PipelineSettings) -> [bool; 3] {
    let rest = resting(s);
    CHANNELS.map(|c| s.levels.get(c) != rest.get(c))
}

/// Each handle's name and value, in reading order, three decimals of density.
pub fn readouts(s: &PipelineSettings, channel: LevelsChannel) -> [(&'static str, String); 5] {
    let l = s.levels.get(channel);
    Grip::READING.map(|g| (g.name(), number(f64::from(g.value(&l)), 3, false, Unit::Bare)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    #[test]
    fn a_handle_moved_lands_where_the_track_reads_and_rests_alone() {
        let s = PipelineSettings { mode: ConversionMode::Negative, ..PipelineSettings::default() };
        let red = CHANNELS[0];
        let moved = moved(&s, red, Grip::Black, 0.2);
        assert!((place(&moved, red, Grip::Black) - 0.2).abs() < 1e-4, "the black stands where it was put");
        assert_eq!(moved.levels.get(CHANNELS[1]), s.levels.get(CHANNELS[1]), "another channel keeps its window");
        assert!(marked(&moved)[0] && !marked(&moved)[1], "the red tab is marked, the green one not: {:?}", marked(&moved));
        let laid = |c: Command, on: &PipelineSettings| match c {
            Command::Each(each) => each.on("", on),
            _ => panic!("a rest lays each frame's own"),
        };
        let back = laid(rested(red, Grip::Black), &moved);
        assert!((back.levels.get(red).black - LevelsSet::resting(red, s.mode, s.density_ceiling).black).abs() < 1e-6);
        // Twin: resting another handle leaves the black where it was moved.
        assert_eq!(laid(rested(red, Grip::White), &moved).levels.get(red).black, moved.levels.get(red).black);
        // A slide shown beside rests on its own axis's black, never the negative's.
        let slide = PipelineSettings { mode: ConversionMode::Positive, ..moved.clone() };
        let own = LevelsSet::resting(red, slide.mode, slide.density_ceiling).black;
        assert!((laid(rested(red, Grip::Black), &slide).levels.get(red).black - own).abs() < 1e-6);
        assert!((own - back.levels.get(red).black).abs() > 0.05, "twin: the negative's rest laid on it would stand apart");
    }

    /// Frames together move by the hand's distance from their own window, so a drag is one step per handle it moved.
    #[test]
    fn a_handle_moved_is_one_step_of_its_own_knob() {
        let s = PipelineSettings { mode: ConversionMode::Negative, ..PipelineSettings::default() };
        let (green, at) = (CHANNELS[1], place(&s, CHANNELS[1], Grip::White) - 0.1);
        let next = moved(&s, green, Grip::White, at);
        let by = next.levels.green.white - s.levels.green.white;
        assert_eq!(steps(&s, &next), vec![Command::Step { knob: Knob::Level(Channel::Green, Handle::White), by }]);
        // A frame standing elsewhere takes the move from its own white, not the open frame's value.
        let mut other = s.clone();
        other.levels.green.white -= 0.2;
        let Command::Step { knob, by } = steps(&s, &next)[0] else { panic!("a step") };
        let theirs = knob.set(&other, knob.get(&other) + by);
        assert!((theirs.levels.green.white - (other.levels.green.white + by)).abs() < 1e-6);
        // Twin: the whole settings laid on it would have given it the open frame's white.
        assert!((theirs.levels.green.white - next.levels.green.white).abs() > 0.1);
        assert!(steps(&s, &s).is_empty(), "twin: nothing moved, nothing to step");
    }

    #[test]
    fn a_handle_laid_where_it_stands_keeps_its_value() {
        let mut s = PipelineSettings { mode: ConversionMode::Negative, ..PipelineSettings::default() };
        let red = CHANNELS[0];
        let (lo, hi) = red.domain(s.mode);
        s.levels.red.white = hi + 0.5;
        assert_eq!(place(&s, red, Grip::White), 1.0, "a white past the axis stands at the track's end");
        assert_eq!(moved(&s, red, Grip::White, 1.0).levels.red.white, hi + 0.5, "laid there, it keeps its own value");
        assert!(steps(&s, &moved(&s, red, Grip::White, 1.0)).is_empty());
        // Twin: the track's own reading of its end would have pulled it back onto the axis.
        assert!((red.value_at_position(1.0, s.mode) - hi).abs() < 1e-5 && hi > lo);
    }

    #[test]
    fn a_press_catches_the_front_handle_and_a_scroll_the_nearest() {
        let s = PipelineSettings { mode: ConversionMode::Negative, ..PipelineSettings::default() };
        let red = CHANNELS[0];
        let (white, black) = (place(&s, red, Grip::White), place(&s, red, Grip::Black));
        assert_eq!(caught(&s, red, white - 0.01, 0.04), Some(Grip::White));
        assert_eq!(caught(&s, red, (white + black) / 2.0 + 0.3, 0.0001), None, "twin: a press on bare rail catches none");
        assert_eq!(scrolled(&s, red, black + 0.001, 0.0001), Grip::Black, "the nearest handle takes a scroll beside it");
        // Twin: within reach of two handles, the one in front wins.
        let mid = place(&s, red, Grip::Mid);
        assert_eq!(caught(&s, red, mid, 1.0), Some(Grip::White));
    }
}
