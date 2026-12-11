//! What the measure's screens hold: each frame's channels and negative, and the roll's histogram summed so far with its
//! ends; counted on the measure's thread, morphed here from the one shown to the one landed.

use crate::ds::motion;
use crate::prepare::negative::{self, Bitmap};
use crate::prepare::trace::{Drawn, eased};
use gpui::RenderImage;
use oni_engine::display::Screen;
use oni_engine::prepare::roll_measure::{self, SoFar};
use oni_settings::ConversionMode;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

/// What one frame read sends: its name, its histogram and negative, and the roll's once the frame voted.
pub struct Landed {
    pub name: String,
    pub frame: Option<(Drawn, Bitmap)>,
    pub roll: Option<(Drawn, usize)>,
}

impl Landed {
    /// What the screens draw of a frame read on a `film` roll, counted on the measure's thread.
    pub fn of(l: roll_measure::Landed, film: ConversionMode) -> Landed {
        let frame = l.tile.and_then(|t| Drawn::of(t, Screen::DisplayP3).zip(negative::of(t)));
        let roll = match l.roll {
            SoFar::Frames(frames, true) => {
                oni_measure::roll::combined(frames, film, None).map(|r| (Drawn::roll(frames, &r, film), frames.len()))
            }
            SoFar::Slides(slides, true) => slides.summed().map(|(sum, n)| (Drawn::stacked((0..3).map(|c| sum.iter().map(|b| b[c]).collect()).collect(), None), n)),
            _ => None,
        };
        Landed { name: oni_library::paths::name(l.path), frame, roll }
    }
}

/// A histogram on its way from the one shown to the one landed.
#[derive(Default)]
struct Morph {
    from: Option<Drawn>,
    to: Option<Drawn>,
}

impl Morph {
    fn shown(&self, k: f32) -> Option<Drawn> {
        let to = self.to.as_ref()?;
        Some(self.from.as_ref().map_or_else(|| to.clone(), |from| from.mixed(to, k)))
    }

    /// `to` landed: the one shown at `k` morphs into it, the first rising from the floor; the one it was becoming returned.
    fn landed(&mut self, to: Drawn, k: f32) -> Option<Drawn> {
        self.from = Some(self.shown(k).unwrap_or_else(|| Drawn::floor(&to)));
        self.to.replace(to)
    }
}

/// The measure's screens: the frame's and the roll's histograms morphing, the frames before fading, the negatives.
#[derive(Default)]
pub struct Floor {
    frame: Morph,
    roll: Morph,
    since: Option<Instant>,
    trail: VecDeque<Drawn>,
    pub name: String,
    pub voted: usize,
    /// The negative before, under the one landed, which fades in over it.
    pub negatives: [Option<Arc<RenderImage>>; 2],
}

impl Floor {
    /// How far the screens stand from the histograms before to those landed, eased in and out.
    pub fn k(&self) -> f32 {
        let length = motion::SETTLE.full().as_secs_f32();
        self.since.map_or(1.0, |at| eased(motion::now().duration_since(at).as_secs_f32() / length))
    }

    pub fn moving(&self) -> bool {
        self.k() < 1.0
    }

    /// The frame's histogram and the roll's as they stand now, and the frames before with their fade, oldest first.
    pub fn shown(&self) -> (Option<Drawn>, Option<Drawn>, Vec<(Drawn, f32)>) {
        let k = self.k();
        let n = self.trail.len() as f32;
        let trail = self.trail.iter().enumerate().map(|(i, d)| (d.clone(), (i + 1) as f32 / n)).collect();
        (self.frame.shown(k), self.roll.shown(k), trail)
    }

    /// A frame read: what it carries morphs in, the histogram it replaces joins the trail, its negative fades in; the
    /// pictures let go returned, for the window to drop.
    pub fn landed(&mut self, landed: Landed, picture: impl FnOnce(Bitmap) -> Option<Arc<RenderImage>>) -> Vec<Arc<RenderImage>> {
        if landed.frame.is_none() && landed.roll.is_none() {
            return Vec::new();
        }
        let k = self.k();
        let mut gone = Vec::new();
        match landed.frame {
            Some((drawn, bitmap)) => {
                if let Some(before) = self.frame.landed(drawn, k) {
                    self.trail.push_back(before);
                    while self.trail.len() > crate::ds::theme::CRT_TRAIL {
                        self.trail.pop_front();
                    }
                }
                let [before, now] = std::mem::take(&mut self.negatives);
                gone.extend(before);
                self.negatives = [now, picture(bitmap)];
                self.name = landed.name;
            }
            None => self.frame.from = self.frame.shown(k),
        }
        match landed.roll {
            Some((roll, voted)) => {
                self.roll.landed(roll, k);
                self.voted = voted;
            }
            None => self.roll.from = self.roll.shown(k),
        }
        self.since = Some(motion::now());
        gone
    }

    /// The screens dark again, their pictures returned for the window to drop.
    pub fn cleared(&mut self) -> Vec<Arc<RenderImage>> {
        let [a, b] = std::mem::take(self).negatives;
        a.into_iter().chain(b).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: f32) -> Drawn {
        Drawn { bins: vec![[v; 3]; 4], ends: None }
    }

    /// The first frame rises from the floor, the next morphs from it, and the one replaced joins the trail, which keeps
    /// the last three; twin: a landing carrying nothing moves no screen.
    #[test]
    fn each_frame_morphs_from_the_one_before_and_the_trail_keeps_three() {
        let mut floor = Floor::default();
        let frame = |v: f32| Landed { name: format!("F{v}"), frame: Some((flat(v), Bitmap { rgba: Vec::new(), width: 0, height: 0 })), roll: None };
        floor.landed(frame(0.5), |_| None);
        assert_eq!(floor.frame.from, Some(flat(0.0)), "the first rises from the floor");
        for v in [0.6, 0.7, 0.8, 0.9] {
            floor.landed(frame(v), |_| None);
        }
        assert_eq!(floor.trail.len(), 3);
        assert_eq!(floor.trail.back(), Some(&flat(0.8)));
        assert_eq!(floor.name, "F0.9");
        let since = floor.since;
        assert!(floor.landed(Landed { name: "X".into(), frame: None, roll: None }, |_| None).is_empty());
        assert_eq!((floor.since, floor.name.as_str()), (since, "F0.9"), "twin: nothing landed, nothing moves");
    }
}
