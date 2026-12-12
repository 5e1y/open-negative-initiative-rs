//! A medal a hand gives lands on its tile from a larger side, a glint crossing its foil; one a hand takes off sinks and
//! fades. A medal changing as the gallery scrolls or reads its marks again stands still.

use crate::ds::motion::{self, Tween};
use crate::ds::marks;
use crate::ds::theme::{self, px};
use crate::gallery::medals::{FOOT, coin, place};
use crate::studio::Studio;
use gpui::{Div, ParentElement, SharedString, Styled, div, prelude::*};
use oni_settings::Medal;
use std::time::Instant;

/// A medal lands from this share of its side, a glint of this light crossing it; one taken off sinks to `LEAVING`.
const LANDING: f32 = 1.3;
const GLINT: f32 = 0.45;
const LEAVING: f32 = 0.6;

/// A medal a hand laid or took off: its place on the podium, whether it lands, and since when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub at: usize,
    pub lands: bool,
    pub since: Instant,
}

/// A struck medal's side as a share of its own, the light its glint adds and its opacity at `now`; none once settled.
pub fn striking(s: &Struck, now: Instant) -> Option<(f32, f32, f32)> {
    let (from, to, curve) = if s.lands { (LANDING, 1.0, motion::LIVELY) } else { (1.0, LEAVING, motion::FIRM) };
    let mut tween = Tween::at_rest(from);
    tween.aim(to, motion::QUICK.get(), curve, s.since);
    if !tween.moving(now) {
        return None;
    }
    let side = tween.at(now);
    let left = ((side - to) / (from - to)).clamp(0.0, 1.0);
    Some(if s.lands { (side, GLINT * left, 1.0) } else { (side, 0.0, left) })
}

/// Medal `at` of a key, landing while the strike its photo took lays that medal: its side's share and its glint at
/// `now`; none once settled, for a medal taken off, or for another.
pub fn landing(struck: Option<&Struck>, at: usize, now: Instant) -> Option<(f32, f32)> {
    let (side, glint, _) = striking(struck.filter(|s| s.lands && s.at == at)?, now)?;
    Some((side, glint))
}

impl Studio {
    /// The medal `path` wore, `worn`, become `medal` under a hand: one given lands, one taken off leaves.
    pub fn strike(&mut self, path: String, worn: Medal, medal: Medal) {
        let now = motion::now();
        self.gallery.struck.retain(|_, s| striking(s, now).is_some());
        let struck = match (place(medal), place(worn)) {
            _ if motion::reduced() => None,
            (Some(at), _) => Some(Struck { at, lands: true, since: now }),
            (None, Some(at)) => Some(Struck { at, lands: false, since: now }),
            (None, None) => None,
        };
        if let Some(s) = struck {
            self.gallery.struck.insert(path, s);
        }
    }

    /// The key of medal `at` over `path`'s medals landing as a hand gives it there, its side's share and its glint.
    pub fn key_landing(&self, path: &str, at: usize) -> Option<(f32, f32)> {
        landing(self.gallery.struck.get(path), at, motion::now())
    }

    /// A tile's medal at its foot, landing or leaving while a hand's strike runs; it gives way under the hand of `keyed`,
    /// the tile's hover where its keys stand in for it, and stays where none do.
    pub fn tile_badge(&self, path: &str, keyed: Option<SharedString>) -> Option<Div> {
        let medal = self.gallery.medals.get(path).copied().unwrap_or_default();
        let now = motion::now();
        let moving = self.gallery.struck.get(path).and_then(|s| Some((s.at, striking(s, now)?)));
        let (at, (side, glint, opacity)) = match moving {
            Some(m) => m,
            None => (place(medal)?, (1.0, 0.0, 1.0)),
        };
        let size = (theme::MEDAL_SIZE * side).round();
        let shift = ((theme::MEDAL_SIZE - size) / 2.0).round();
        let medal = coin(at, size, true, 1.0 + glint, None);
        let badge = div().absolute().left(px(marks::INSET + shift)).bottom(px(FOOT + shift)).opacity(opacity).child(medal);
        let badge = badge.children(moving.map(|_| motion::next_frame()));
        Some(match keyed {
            Some(group) => badge.group_hover(group, |s| s.invisible()),
            None => badge,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_medal_given_lands_from_larger_and_settles_and_one_taken_off_sinks_as_it_fades() {
        let since = Instant::now();
        let lands = Struck { at: 1, lands: true, since };
        let (side, glint, opacity) = striking(&lands, since).expect("moving at first");
        assert!((side - LANDING).abs() < 1e-3 && glint > 0.4 && opacity == 1.0, "{side} {glint}");
        let leaves = Struck { lands: false, ..lands };
        let (_, _, faded) = striking(&leaves, since + Duration::from_millis(100)).expect("still leaving");
        assert!(faded < 1.0, "it fades as it leaves: {faded}");
        // Twin: long after, it stands still at its own side.
        assert!(striking(&lands, since + Duration::from_secs(2)).is_none());
    }

    #[test]
    fn a_key_lands_only_the_medal_a_hand_just_gave() {
        let since = Instant::now();
        let silver = Struck { at: 2, lands: true, since };
        let (side, glint) = landing(Some(&silver), 2, since).expect("the silver key lands");
        assert!((side - LANDING).abs() < 1e-3 && glint > 0.4, "{side} {glint}");
        // Twins: the gold key beside, a medal taken off and one settled stand still.
        assert!(landing(Some(&silver), 1, since).is_none());
        assert!(landing(Some(&Struck { lands: false, ..silver }), 2, since).is_none());
        assert!(landing(Some(&silver), 2, since + Duration::from_secs(2)).is_none());
    }
}
