//! Each photo of the story developed as large as its scene draws it, off the interface thread in the story's order on
//! an engine apart: a photo filling a card is cut to the card's middle and laid once developed, never a thumbnail
//! stretched, and a card being taken waits for its scene's.

use crate::studio::Studio;
use crate::wrapped::story::Wrapped;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use gpui::{Context, RenderImage};
use oni_engine::display::Screen;
use oni_engine::render::{self, Previews};
use oni_engine::wrapped::share::CARD;
use oni_engine::wrapped::{Kind, Scene, cover};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// A print's long side, and a wall's photo's, in pixels.
const PRINT_SIDE: usize = 1280;
const WALL_SIDE: usize = 640;

/// The showing the prints are developed for: one closed or told again stops them, and none lands on another.
static SHOWINGS: AtomicUsize = AtomicUsize::new(1);

/// How large a scene's photo is wanted: filling a card, or whole with its long side at a size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    Card,
    Long(usize),
}

impl Need {
    pub fn of(kind: Kind) -> Need {
        match kind {
            Kind::Title | Kind::Hero | Kind::Summary => Need::Card,
            Kind::Print | Kind::Palette => Need::Long(PRINT_SIDE),
            Kind::Mosaic => Need::Long(WALL_SIDE),
        }
    }
}

/// A photo of the story to develop: its scene, its slot, its path, and how large its scene wants it.
pub type Owed = (usize, usize, String, Need);

/// The engines a story's photos are developed with: the canvas's, and the one apart made off it, kept between showings.
pub type Engines = (Arc<OnceLock<render::Shared>>, Arc<OnceLock<render::Shared>>);

/// A print landed in its scene and slot; none where its photo could not be developed.
type Developed = (usize, usize, Option<Arc<RenderImage>>);

/// Every showing's prints stopped, the story closed or told again.
pub fn stop() {
    SHOWINGS.fetch_add(1, Ordering::Relaxed);
}

impl Wrapped {
    /// A showing begun on the story laid: every photo it shows owed, in its order, under the showing's own number.
    pub fn owe(&mut self) -> (usize, Vec<Owed>) {
        let mine = SHOWINGS.fetch_add(1, Ordering::Relaxed) + 1;
        let shown = |(i, s): (usize, &Scene)| s.photos.iter().enumerate().map(move |(j, p)| (i, j, p.clone(), Need::of(s.kind))).collect::<Vec<_>>();
        let owed: Vec<Owed> = self.scenes.iter().enumerate().flat_map(shown).collect();
        (self.showing, self.owed) = (mine, owed.iter().map(|(i, j, ..)| (*i, *j)).collect());
        (mine, owed)
    }

    /// Whether a photo of `scene` is still being developed: its card waits for it.
    pub fn owes(&self, scene: usize) -> bool {
        self.owed.iter().any(|(of, _)| *of == scene)
    }
}

/// The story's photos developed in its order on the engine apart, each sent as it lands, a photo met again sent as
/// first made; `shapes` gives each thumbnail's width for its height. Stops once showing `mine` is no longer the story's.
pub fn develop(owed: Vec<Owed>, shapes: &HashMap<String, f32>, (editor, apart): Engines, mine: usize, sent: &UnboundedSender<Developed>) {
    let showing = || SHOWINGS.load(Ordering::Relaxed) == mine;
    let editor = loop {
        if let Some(e) = editor.get() {
            break e.clone();
        }
        if !showing() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let engine = apart.get_or_init(|| crate::gallery::drawer::apart(&editor)).clone();
    let previews = Arc::new(Mutex::new(Previews::default()));
    let mut printed: HashMap<(String, Need), Option<Arc<RenderImage>>> = HashMap::new();
    for (scene, slot, path, need) in owed {
        if !showing() {
            break;
        }
        let key = (path, need);
        let picture = printed.entry(key.clone()).or_insert_with(|| {
            let side = match need {
                Need::Card => cover::side(shapes.get(&key.0).copied().unwrap_or(f32::NAN), CARD),
                Need::Long(side) => side,
            };
            let made = oni_engine::thumbnails::print(&engine, &previews, &key.0, side, Screen::DisplayP3);
            let made = if need == Need::Card { made.and_then(|(rgba, w, h)| cover::filling(&rgba, w, h, CARD)) } else { made };
            made.and_then(|(rgba, w, h)| crate::gallery::picture(rgba, w, h))
        });
        if sent.unbounded_send((scene, slot, picture.clone())).is_err() {
            break;
        }
    }
    // Idle, the textures sized to the last photo go back to the GPU.
    if let Ok(mut e) = engine.lock() {
        e.purge();
    }
}

impl Studio {
    /// The prints of showing `mine` laid as they land, until the story no longer shows it.
    pub(super) fn lay_developed(&mut self, mine: usize, mut landed: futures::channel::mpsc::UnboundedReceiver<Developed>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(developed) = landed.next().await {
                if !this.update(cx, |this, cx| this.wrapped_developed(mine, developed, cx)).unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// A photo developed as large as its scene draws it, laid in its place, owed no more either way; whether the story
    /// still shows showing `mine`.
    fn wrapped_developed(&mut self, mine: usize, (scene, slot, picture): Developed, cx: &mut Context<Self>) -> bool {
        let w = &mut self.wrapped;
        if !w.shown || w.showing != mine {
            return false;
        }
        w.owed.remove(&(scene, slot));
        if let Some(picture) = picture {
            w.developed.insert((scene, slot), picture);
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_filling_its_card_is_owed_at_the_card_s_size_and_the_others_at_their_long_side() {
        assert_eq!([Kind::Title, Kind::Hero, Kind::Summary].map(Need::of), [Need::Card; 3]);
        assert_eq!((Need::of(Kind::Print), Need::of(Kind::Palette), Need::of(Kind::Mosaic)), (Need::Long(1280), Need::Long(1280), Need::Long(640)));
        let scene = |kind, photos: &[&str]| Scene { kind, photos: photos.iter().map(|p| p.to_string()).collect(), ..Scene::default() };
        let story = |scenes| {
            let mut w = Wrapped::default();
            w.scenes = scenes;
            w
        };
        let mut w = story(vec![scene(Kind::Title, &["a"]), scene(Kind::Mosaic, &["a", "b"])]);
        let (mine, owed) = w.owe();
        let order: Vec<_> = owed.iter().map(|(i, j, p, n)| (*i, *j, p.as_str(), *n)).collect();
        assert_eq!(order, [(0, 0, "a", Need::Card), (1, 0, "a", Need::Long(640)), (1, 1, "b", Need::Long(640))]);
        assert!(w.owes(1) && w.showing == mine);
        // Twin: a showing begun after it takes another number, and a scene with no photo owes none.
        let (later, none) = story(vec![scene(Kind::Palette, &[])]).owe();
        assert!(later != mine && none.is_empty());
        w.owed.retain(|(i, _)| *i != 1);
        assert!(!w.owes(1) && w.owes(0));
    }
}
