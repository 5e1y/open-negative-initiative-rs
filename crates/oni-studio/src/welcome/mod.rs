//! The welcome: its screens, clock and films are the app's own (`help::welcome::screens::Playing`,
//! `help::reels`), each frame a film gives laid as GPUI's picture; a gift opened is kept until the welcome is seen.

pub mod view;

use crate::studio::Studio;
use gpui::{Context, RenderImage};
use oni_engine::welcome::reels::{self, Frame, Reel};
use oni_engine::welcome::screens::{MESSAGE, On, Playing, gift_of, slot};
use oni_engine::welcome::{PROGRESS_KEY, screens::progress};
use oni_engine::welcome::{EDITION, KIT_GIFT, WELCOME_KEY, welcome_due};
use oni_engine::preferences::Preferences;
use oni_engine::stage::unwrap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A picture every 8 ms at the most, a 120 Hz screen's pace.
const PACE: Duration = Duration::from_millis(8);
/// The overture's last beat, `OvertureStyle.leaving` and `leave`: past it the overture is gone.
pub const OVERTURE_END: f32 = 2.6;
/// Each gift's still, its take's first frame, standing while the gift is wrapped.
const STILLS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/welcome/gift-0-closed.jpg"),
    include_bytes!("../../../../assets/welcome/gift-1-closed.jpg"),
    include_bytes!("../../../../assets/welcome/gift-2-closed.jpg"),
    include_bytes!("../../../../assets/welcome/gift-3-closed.jpg"),
];

/// The welcome while it shows: the app's clock and screens, and the pictures its films last gave.
pub struct Welcome {
    pub play: Playing,
    pub stills: Vec<Option<Arc<RenderImage>>>,
    /// The take's frame on the stage; the screen's demo, and the one its screen leaves, each with its gift.
    pub stage: Option<Arc<RenderImage>>,
    pub demo: Option<(usize, Arc<RenderImage>)>,
    pub demo_from: Option<(usize, Arc<RenderImage>)>,
    /// The gift standing as its still: wrapped, or opened until its take gives a frame.
    pub still: Option<usize>,
}

/// A film's frame as GPUI's picture.
fn picture(frame: Arc<Frame>) -> Option<Arc<RenderImage>> {
    crate::gallery::picture(frame.rgba.clone(), frame.width as usize, frame.height as usize)
}

impl Studio {
    /// At a launch a person makes, the version's picture, then the welcome due on this computer, the release not yet
    /// seen, else December's year not shown yet; a script opens each by its own step.
    pub fn welcome_at_launch(&mut self, cx: &mut Context<Self>) {
        if std::env::var_os("ONI_STUDIO_STEPS").is_none() {
            self.show_starter(Self::opening_at_launch, cx);
        }
    }

    fn opening_at_launch(&mut self, cx: &mut Context<Self>) {
        let prefs = Preferences::load(&self.support);
        let shown = prefs.value(oni_engine::year::SHOWN_YEAR_KEY).and_then(serde_json::Value::as_i64).unwrap_or(0);
        let today = oni_library::wrapped::today();
        // The year a click would tell is read ahead in its season, as the welcome, which gives it, reads it.
        match crate::wrapped::at_launch(welcome_due(prefs.string(WELCOME_KEY)), today, shown) {
            Some(crate::wrapped::Opening::Welcome) => self.open_welcome(false, cx),
            Some(crate::wrapped::Opening::Wrapped) => self.show_wrapped(cx),
            None if oni_engine::year::season(today).is_some() => self.ready_wrapped(cx),
            None => {}
        }
    }

    /// The welcome on its first gift still wrapped, those opened on an earlier showing left open; from the menu, every
    /// gift wrapped again. The year its last gift tells is read ahead.
    pub fn open_welcome(&mut self, again: bool, cx: &mut Context<Self>) {
        let mut prefs = Preferences::load(&self.support);
        if again {
            let _ = prefs.set(PROGRESS_KEY, serde_json::Value::Null);
        }
        let bits = if again { 0 } else { progress(prefs.string(PROGRESS_KEY)) };
        let opened: [Option<f32>; 4] = std::array::from_fn(|i| (bits & (1 << i) != 0 || i == 1 && !KIT_GIFT).then_some(-1000.0));
        let page = (1..MESSAGE).find(|p| gift_of(*p).is_some_and(|i| opened[i].is_none())).unwrap_or(MESSAGE);
        let still = |bytes: &[u8]| image::load_from_memory(bytes).ok().map(|i| i.to_rgba8()).and_then(|i| {
            let (w, h) = (i.width() as usize, i.height() as usize);
            crate::gallery::picture(i.into_raw(), w, h)
        });
        let play = Playing {
            takes: reels::takes(),
            filmed: None,
            began: Instant::now(),
            held: None,
            page,
            from: page,
            moved: -10.0,
            origin: slot(page),
            opened,
            size: (0.0, 0.0),
            middle: 0.5,
            told: None,
            left_turn: 0.0,
            wrapped: false,
            overture: true,
            reels: reels::reels(),
            kept: None,
        };
        self.close_welcome_pictures(cx);
        self.welcome = Some(Welcome { play, stills: STILLS.iter().map(|b| still(b)).collect(), stage: None, demo: None, demo_from: None, still: None });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PACE).await;
                let going = this.update(cx, |this, cx| {
                    this.welcome_frame(cx);
                    this.welcome.is_some()
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        self.ready_wrapped(cx);
        cx.notify();
    }

    /// One picture: the take's frame on the stage while it runs, the screen's demo from the moment its words come.
    fn welcome_frame(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.welcome.as_mut() else { return };
        let play = &mut w.play;
        let now = play.now();
        if play.overture && now >= OVERTURE_END {
            play.overture = false;
        }
        let cue = play.cue(now);
        let running: [Option<f32>; 4] = std::array::from_fn(|i| play.running(i, now));
        let playing = cue.gift.filter(|i| running[*i].is_some());
        let mut dropped = Vec::new();
        if play.filmed != playing {
            play.filmed = None;
            dropped.extend(w.stage.take());
            play.takes.iter_mut().filter(|r| Some(r.gift) == playing).for_each(Reel::again);
        }
        for reel in &mut play.takes {
            let Some(since) = running[reel.gift] else {
                reel.rest();
                continue;
            };
            if let Some(frame) = reel.at(since, false).filter(|_| Some(reel.gift) == playing).and_then(picture) {
                dropped.extend(w.stage.replace(frame));
                play.filmed = playing;
            }
        }
        let begun = play.takes.iter().any(|r| Some(r.gift) == playing && r.begun());
        w.still = cue.gift.filter(|_| cue.since.is_none()).or(playing.filter(|_| !begun));
        // The screen's film, from the moment its words come; the film left keeps its last frame as its screen glides.
        let current = gift_of(play.page);
        play.reels.iter_mut().filter(|r| Some(r.gift) != current).for_each(Reel::rest);
        let opened = current.and_then(|i| play.opened[i].map(|o| (i, (now - o).max(0.0))));
        if let Some((i, since)) = opened
            && let Some(reel) = play.reels.iter_mut().find(|r| r.gift == i)
        {
            if w.demo.as_ref().is_some_and(|(g, _)| *g != i) {
                dropped.extend(w.demo_from.replace(w.demo.take().expect("a demo shown")).map(|(_, p)| p));
                reel.again();
            }
            if let Some(frame) = reel.at(since - unwrap::title(i) - 0.4, false).and_then(picture) {
                dropped.extend(w.demo.replace((i, frame)).map(|(_, p)| p));
            }
        }
        for picture in dropped {
            cx.drop_image(picture, None);
        }
        cx.notify();
    }

    /// Continue, at once whatever still moves: the gift opened if wrapped, else the next screen; the message turned,
    /// then the welcome left.
    pub fn welcome_on(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.welcome.as_mut() else { return };
        let now = w.play.now();
        match w.play.on(now, false) {
            On::Left => return self.close_welcome(cx),
            On::Opened => self.keep_opened(),
            _ => {}
        }
        cx.notify();
    }

    /// The screen's gift opened, kept opened for a showing after this one.
    pub fn welcome_open(&mut self, cx: &mut Context<Self>) {
        let opened = self.welcome.as_mut().is_some_and(|w| {
            let now = w.play.now();
            w.play.open(now, false)
        });
        if opened {
            self.keep_opened();
        }
        cx.notify();
    }

    /// `by` screens, on only past an opened gift; a press under the overture skips it.
    pub fn welcome_go(&mut self, by: i32, wheel: bool, cx: &mut Context<Self>) {
        let Some(w) = self.welcome.as_mut() else { return };
        let now = w.play.now();
        if std::mem::take(&mut w.play.overture) {
            return cx.notify();
        }
        if !wheel || w.play.come(now, false) {
            w.play.go(by, now, false);
        }
        cx.notify();
    }

    fn keep_opened(&self) {
        if let Some(w) = &self.welcome {
            let _ = Preferences::load(&self.support).set(PROGRESS_KEY, format!("{EDITION}:{}", w.play.bits()).into());
        }
    }

    /// The keys while it shows: Return goes on, the arrows move a screen, Escape skips the overture alone.
    pub fn welcome_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "enter" => self.welcome_on(cx),
            "left" | "up" => self.welcome_go(-1, false, cx),
            "right" | "down" => self.welcome_go(1, false, cx),
            "escape" => {
                if let Some(w) = self.welcome.as_mut() {
                    w.play.overture = false;
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// The keys of what lies over the window: the Wrapped's first, opened over the welcome from its mystery gift.
    pub fn overlay_key(&mut self, key: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.wrapped.shown { self.wrapped_key(key, window, cx) } else { self.welcome_key(key, cx) }
    }

    /// The Wrapped opened from the mystery gift's key closed: the welcome goes on to its message.
    pub fn welcome_after_wrapped(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.welcome.as_mut() else { return };
        let now = w.play.now();
        if std::mem::take(&mut w.play.wrapped) && w.play.page == MESSAGE - 1 {
            w.play.go(1, now, false);
        }
        cx.notify();
    }

    /// Seen to its end: not shown again for this release, the gifts wrapped for a showing asked from the menu.
    fn close_welcome(&mut self, cx: &mut Context<Self>) {
        let mut prefs = Preferences::load(&self.support);
        let _ = prefs.set(WELCOME_KEY, EDITION.into());
        let _ = prefs.set(PROGRESS_KEY, serde_json::Value::Null);
        self.close_welcome_pictures(cx);
        cx.notify();
    }

    fn close_welcome_pictures(&mut self, cx: &mut Context<Self>) {
        let Some(w) = self.welcome.take() else { return };
        let demos = [w.demo, w.demo_from].into_iter().flatten().map(|(_, p)| p);
        for picture in w.stills.into_iter().flatten().chain(w.stage).chain(demos) {
            cx.drop_image(picture, None);
        }
    }
}
