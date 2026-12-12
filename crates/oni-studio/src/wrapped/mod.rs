//! WRAPPED, the year on film: through December and the January after, a key in the gallery's bar
//! reads the year off the library the app keeps, its journal and its thumbnails, and tells it scene by scene.

pub mod cards;
pub mod developing;
pub mod frame;
pub mod journal;
pub mod light;
pub mod reading;
pub mod scenes;
pub mod story;
pub mod view;

pub use story::{HOLD, Wrapped};

use crate::ds::motion;
use crate::studio::Studio;
use gpui::Context;
use oni_engine::year::{SHOWN_YEAR_KEY, offer_due, season, told_year};
use oni_library::wrapped::today;
use std::time::Duration;
use story::Light;

/// How often the story looks whether its scene has held long enough.
const TICK: Duration = Duration::from_millis(50);

/// What a launch opens over the gallery: the welcome while due, which gives the year itself; else in December the year
/// not shown yet.
#[derive(Debug, PartialEq)]
pub enum Opening {
    Welcome,
    Wrapped,
}

pub fn at_launch(welcome: bool, today: (i32, u32), shown: i64) -> Option<Opening> {
    if welcome { Some(Opening::Welcome) } else { offer_due(today, shown).then_some(Opening::Wrapped) }
}

impl Studio {
    /// The bar's key through the season, `WRAPPED 26` in every language; none out of it. Read once a launch.
    pub fn wrapped_title() -> Option<&'static str> {
        static TITLE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        TITLE.get_or_init(|| season(today()).map(|year| format!("WRAPPED {:02}", year.rem_euclid(100)))).as_deref()
    }

    /// The year told from its first scene once read, at once where it was read ahead and nothing moved since.
    pub fn show_wrapped(&mut self, cx: &mut Context<Self>) {
        let year = told_year(today());
        // A year shown in its own December, by the launch, the bar or the welcome, is December's offer made.
        let mut prefs = oni_engine::preferences::Preferences::load(&self.support);
        if year == today().0 && offer_due(today(), prefs.value(SHOWN_YEAR_KEY).and_then(serde_json::Value::as_i64).unwrap_or(0)) {
            let _ = prefs.set(SHOWN_YEAR_KEY, year.into());
        }
        self.wrapped.reread(year);
        cx.notify();
        self.read_wrapped(year, cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |this, cx| {
                    let w = &this.wrapped;
                    if !w.shown || w.year != year {
                        return false;
                    }
                    if w.running() && w.held(w.now()) >= HOLD {
                        this.wrapped_step(1, cx);
                    }
                    if this.wrapped_lit() {
                        cx.notify();
                    }
                    true
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// The scene `by` away. Past the last every card is laid out; from there back is the last scene again and on is
    /// the story closed. Nothing lies before the first, and nothing moves while cards are taken.
    pub fn wrapped_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.reading || w.sharing.is_some() {
            return;
        }
        // What the last save or copy did is said until the film moves on.
        w.said = None;
        let now = motion::now();
        if w.board {
            w.board = false;
            let last = w.scenes.len().saturating_sub(1);
            w.pull(last, now);
            w.rerun(now);
            return if by < 0 { cx.notify() } else { self.close_wrapped(cx) };
        }
        let next = w.at as isize + by;
        if next >= w.scenes.len() as isize {
            w.board = !w.scenes.is_empty();
            w.rerun(now);
            return if w.board { cx.notify() } else { self.close_wrapped(cx) };
        }
        w.pull(next.max(0) as usize, now);
        cx.notify();
    }

    /// The story holds the keys while shown: an arrow moves a scene, the space bar pauses it, S saves its card and C
    /// copies it, Escape closes it, the one key taken while cards are, which drops them.
    pub fn wrapped_key(&mut self, key: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.wrapped.sharing.is_some() && key != "escape" {
            return;
        }
        if let Some(cap) = cap_of(key) {
            crate::ds::keycap::hold(cap, true);
        }
        match key {
            "left" | "up" => self.wrapped_step(-1, cx),
            "right" | "down" | "enter" => self.wrapped_step(1, cx),
            "space" => self.wrapped_pause(cx),
            "s" => self.save_wrapped(false, window, cx),
            "c" => self.copy_wrapped(window, cx),
            "escape" => self.close_wrapped(cx),
            _ => {}
        }
    }

    /// A key let go, the story shown or closed by it: its keycap rises, at once past its hold, else as the hold ends.
    pub fn wrapped_key_up(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(wait) = cap_of(key).and_then(|cap| crate::ds::keycap::hold(cap, false)) else { return };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// The story as the checks read it: the scene shown, how many, the cards laid out or being taken, the card copied, the
    /// words, the years read off the disk, and each photo developed (scene, slot, its pixels) or still owed.
    pub fn wrapped_state(&self) -> serde_json::Value {
        let w = &self.wrapped;
        let (sharing, reads) = (w.sharing.is_some(), reading::READS.load(std::sync::atomic::Ordering::Relaxed));
        let (at, count) = (w.at, w.scenes.len());
        let mut developed: Vec<_> = w.developed.iter().map(|((i, j), p)| (*i, *j, p.size(0).width.0, p.size(0).height.0)).collect();
        developed.sort_unstable();
        let (owed, kinds) = (w.owed.len(), w.scenes.iter().map(|s| format!("{:?}", s.kind)).collect::<Vec<_>>());
        serde_json::json!({ "at": at, "count": count, "board": w.board, "paused": w.paused, "sharing": sharing, "copied": w.copied, "said": w.said, "reads": reads,
            "developed": developed, "owed": owed, "kinds": kinds })
    }

    /// The story held on its scene, or going on from where it was held.
    pub fn wrapped_pause(&mut self, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.sharing.is_some() {
            return;
        }
        w.paused = !w.paused;
        let now = motion::now();
        w.rerun(now);
        cx.notify();
    }

    /// The story's clock held `after` past its last move, so a scripted run takes the very frame due; none lets it run.
    pub fn wrapped_clock(&mut self, after: Option<Duration>, cx: &mut Context<Self>) {
        self.wrapped.freeze(after);
        cx.notify();
    }

    /// A press held on the strip keeps its scene until let go.
    pub fn wrapped_press(&mut self, down: bool, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        if w.pressed != down && w.sharing.is_none() {
            w.pressed = down;
            let now = motion::now();
            w.rerun(now);
            cx.notify();
        }
    }

    pub fn close_wrapped(&mut self, cx: &mut Context<Self>) {
        for picture in self.wrapped.close() {
            cx.drop_image(picture, None);
        }
        self.welcome_after_wrapped(cx);
        cx.notify();
    }
}

impl Studio {
    /// The light of each scene whose first photo the gallery's drawer drew after the year was read; whether any came.
    fn wrapped_lit(&mut self) -> bool {
        let w = &self.wrapped;
        let unlit = w.scenes.iter().enumerate().filter(|(i, _)| w.lights.get(*i).is_some_and(|l| l.backdrop.is_none()));
        let drawn: Vec<_> = unlit.filter_map(|(i, s)| s.photos.first().and_then(|p| self.gallery.tiles.get(p)).map(|t| (i, t.clone()))).collect();
        for (i, tile) in &drawn {
            let size = tile.size(0);
            // GPUI holds a picture in B, G, R, A order.
            let rgba: Vec<u8> = tile.as_bytes(0).unwrap_or_default().chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            self.wrapped.lights[*i] = light_of(Some(&(rgba, size.width.0 as usize, size.height.0 as usize)));
        }
        !drawn.is_empty()
    }
}

/// The keycap a key of the keyboard stands for, which shows pressed while it is held.
fn cap_of(key: &str) -> Option<&'static str> {
    Some(match key {
        "left" | "up" => "wrapped-previous",
        "right" | "down" | "enter" => "wrapped-next",
        "space" => "wrapped-pause",
        "s" => "save-card",
        "c" => "copy-card",
        "escape" => "wrapped-close",
        _ => return None,
    })
}

/// A scene's light read off its first photo's thumbnail; none for a photo not read yet.
fn light_of(thumb: Option<&(Vec<u8>, usize, usize)>) -> Light {
    let Some((rgba, w, h)) = thumb else { return Light::default() };
    let backdrop = light::backdrop(rgba, *w, *h).and_then(|(b, bw, bh)| crate::gallery::picture(b, bw, bh));
    Light { backdrop, ink: light::ink(rgba, *w, *h) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_opens_the_welcome_while_due_else_december_s_year_once() {
        assert_eq!(at_launch(false, (2026, 12), 0), Some(Opening::Wrapped));
        assert_eq!(at_launch(true, (2026, 12), 0), Some(Opening::Welcome), "the welcome gives the year itself");
        // Twins: a year shown already, and November, open nothing.
        assert_eq!(at_launch(false, (2026, 12), 2026), None);
        assert_eq!(at_launch(false, (2026, 11), 0), None);
    }

    #[test]
    fn a_held_key_sinks_its_own_keycap_alone() {
        assert_eq!((cap_of("escape"), cap_of("down"), cap_of("space")), (Some("wrapped-close"), Some("wrapped-next"), Some("wrapped-pause")));
        crate::ds::keycap::hold("wrapped-close", true);
        assert!(crate::ds::keycap::touch("wrapped-close", true).held, "Escape held shows Close pressed");
        // Twin: the keycap beside it stays up, and a key standing for none presses nothing.
        assert!(!crate::ds::keycap::touch("wrapped-next", true).held);
        assert_eq!(cap_of("x"), None);
        let wait = crate::ds::keycap::hold("wrapped-close", false);
        assert!(wait.is_some_and(|w| w <= crate::ds::motion::HOLD.get()), "a tap rises as its hold ends: {wait:?}");
    }
}
