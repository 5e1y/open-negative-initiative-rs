//! The welcome's picture: the screens where the clock has them, the gift's take from the moment it is opened, its
//! still while it is wrapped, and the screen's demo from the moment its words come. Nothing here is the GPU's.

use super::super::reels::Reel;
use super::screens::{gift_of, slot};
use crate::app::Ctl;
use crate::stage::{direction, unwrap};
use crate::{Help, StageSpot};
use slint::{ComponentHandle, Image};

impl Ctl {
    /// One picture: the screens where the clock has them, the gift's frame and the demo's told to the sheet.
    pub(in crate::app) fn welcome_frame(&self) {
        let Some(w) = self.window() else { return };
        let help = w.global::<Help>();
        let still = w.global::<crate::Motion>().get_reduced();
        let mut state = self.state.borrow_mut();
        let Some(play) = state.help.welcome.as_mut() else { return };
        if play.size.0 < 1.0 || play.size.1 < 1.0 {
            return;
        }
        let now = play.now();
        let cue = play.cue(now);
        // A take runs from its gift's opening until it has faded, behind another screen too, so one come back to is
        // where it would be.
        let (held, staged) = (play.held.is_some(), cue.gift);
        let running: [Option<f32>; 4] = std::array::from_fn(|i| play.running(i, now));
        let playing = staged.filter(|i| running[*i].is_some());
        if play.filmed != playing {
            play.filmed = None;
            help.set_stage(Image::default());
            // Its frames went unseen meanwhile: the one it stands on is given again.
            play.takes.iter_mut().filter(|r| Some(r.gift) == playing).for_each(Reel::again);
        }
        for reel in &mut play.takes {
            let Some(since) = running[reel.gift] else {
                reel.rest();
                continue;
            };
            let frame = if held { reel.held(since) } else { reel.at(since, false) };
            if let Some(frame) = frame.filter(|_| Some(reel.gift) == playing) {
                help.set_stage(shown(&frame));
                play.filmed = playing;
            }
        }
        // The still, a take's first frame, stands for a wrapped gift, and for one opened until its take gives a frame.
        let begun = play.takes.iter().any(|r| Some(r.gift) == playing && r.begun());
        let wrapped = staged.filter(|_| cue.since.is_none()).or(playing.filter(|_| !begun));
        help.set_stage_live(play.filmed.is_some());
        help.set_gift_shown(wrapped.map_or(-1, |i| i as i32));
        help.set_welcome_page(play.page);
        help.set_welcome_unwrapped(i32::from(play.bits()));
        // The screens glide as one list, the stage's picture with the screen whose gift it shows.
        let scroll = play.scroll(now, still);
        help.set_scroll(scroll);
        help.set_stage_offset(slot(play.staged(now)) - scroll);
        help.set_welcome_from(play.from);
        help.set_from_opened(gift_of(play.from).is_none_or(|i| play.opened[i].is_some()));
        help.set_message_turn(play.turned(now, still));
        help.set_message_said(play.said(now, still));
        help.set_overture_time(if play.overture { now } else { -1.0 });
        let since = gift_of(play.page).and_then(|i| play.opened[i]).map_or(-1.0, |o| (now - o).max(0.0));
        help.set_opened_time(since);
        help.set_words_at(gift_of(play.page).map_or(0.0, |i| if still { 0.0 } else { unwrap::title(i) }));
        // The screen's film, from the moment its words come.
        // Only the screen's film keeps frames decoded; the others hold none.
        let current = gift_of(play.page);
        play.reels.iter_mut().filter(|r| Some(r.gift) != current).for_each(Reel::rest);
        let reel = current.and_then(|i| play.reels.iter_mut().find(|r| r.gift == i).map(|r| (r, i)));
        let showing = help.get_reel_gift();
        // The film left keeps its last frame on the screen gliding away.
        if showing >= 0 && reel.as_ref().is_none_or(|(_, i)| *i as i32 != showing) {
            help.set_reel_from(help.get_reel());
            help.set_reel_from_gift(showing);
        }
        help.set_reel_gift(reel.as_ref().map_or(-1, |(_, i)| *i as i32));
        if let Some((reel, i)) = reel {
            // Another film's frame is in the picture: this one's is given again.
            if showing != i as i32 {
                reel.again();
            }
            let words = if still { 0.0 } else { unwrap::title(i) };
            let at = since - words - 0.4;
            if let Some(frame) = if held && !still { reel.held(at) } else { reel.at(at, still) } {
                help.set_reel(shown(&frame));
            }
        }
        let spot = direction::gift_spot(&direction::frame(&cue), cue.aspect).unwrap_or_default();
        help.set_gift_spot(StageSpot { x: spot[0] * play.size.0, y: spot[1] * play.size.1, width: spot[2] * play.size.0, height: spot[3] * play.size.1 });
    }
}

/// A film's frame as Slint's picture.
fn shown(frame: &oni_engine::welcome::reels::Frame) -> Image {
    Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&frame.rgba, frame.width, frame.height))
}
