//! The Per-Channel Levels block: each channel's window on one track under its histogram, five handles, its black and
//! white ends, which Prepare the Roll sets, its midpoint, shadows and highlights; every move one write on the density axis.

use crate::readout::{Unit, number};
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

/// `s` with `grip` of `channel` back on the bare axis's rest, alone: an inner point at its quarter between its neighbours.
pub fn rested(s: &PipelineSettings, channel: LevelsChannel, grip: Grip) -> PipelineSettings {
    let rest = LevelsSet::resting(channel, s.mode, s.density_ceiling);
    let mut l = s.levels.get(channel);
    match grip {
        Grip::Black => l.black = rest.black,
        Grip::White => l.white = rest.white,
        Grip::Mid => l.mid = rest.mid,
        Grip::Shadows => l.shadows = rest.shadows,
        Grip::Highlights => l.highlights = rest.highlights,
    }
    let mut next = s.clone();
    next.levels.set(channel, l);
    next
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
        let back = rested(&moved, red, Grip::Black);
        assert!((back.levels.get(red).black - LevelsSet::resting(red, s.mode, s.density_ceiling).black).abs() < 1e-6);
        // Twin: resting another handle leaves the black where it was moved.
        assert_eq!(rested(&moved, red, Grip::White).levels.get(red).black, moved.levels.get(red).black);
    }
}
