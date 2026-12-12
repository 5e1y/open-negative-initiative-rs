//! Pictures rendered at the size their room shows them, off the interface's thread on an engine apart: each export line's
//! render as its file will hold it, and the Prepare window's frame as Prepare reads it, framed and never inverted.

use gpui::{Context, IntoElement, RenderImage, Styled, canvas};
use oni_engine::display::Screen;
use oni_engine::render::{Previews, Shared};
use oni_settings::frame::FlatField;
use oni_settings::{ConversionMode, PipelineSettings};
use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// A picture's room in pixels: its width, its height and the height it never shows under.
pub type Room = (f64, f64, f64);

/// The side a frame `full_long` pixels on its long side renders at, so its crop `cropped` shows as its room lays it,
/// as tall as the room lets and never under its floor, nor past the export's preview.
pub fn preview_side(cropped: (f64, f64), full_long: f64, (width, height, floor): Room) -> usize {
    let aspect = if cropped.0 > 0.0 && cropped.1 > 0.0 { cropped.0 / cropped.1 } else { 1.5 };
    let slot = floor.max(height.min(width / aspect));
    let shown = if slot * aspect < width { slot.max(slot * aspect) } else { width.max(width / aspect) };
    let side = shown * full_long / cropped.0.max(cropped.1).max(1.0);
    (side.ceil() as usize).clamp(1, oni_engine::export::PREVIEW_SIDE as usize)
}

thread_local! {
    static SCALE: Cell<f32> = const { Cell::new(0.0) };
}

/// The screen's pixels a point as a room holding a picture last saw them, none before it was laid.
pub fn scale() -> Option<f64> {
    Some(f64::from(SCALE.with(Cell::get))).filter(|s| *s > 0.0)
}

/// An invisible element keeping the screen's pixels a point for `scale`: the view is drawn again once they change, so
/// a picture is never asked at the size of another screen.
pub fn scale_probe() -> impl IntoElement {
    canvas(
        |_, window, _| {
            if SCALE.with(|s| s.replace(window.scale_factor())) != window.scale_factor() {
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// Pictures kept past those a screen shows, the oldest let go: an export's preview is up to 7 MB.
const KEPT: usize = 16;

/// What a picture shows of its photo.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    /// The render its export writes, on the settings given, else on its sidecar's.
    Written(Option<PipelineSettings>),
    /// Its frame carried onto Prepare's film and flat-field at rest, on its sidecar's settings, framed and uninverted.
    Framed(ConversionMode, Option<FlatField>),
}

/// What a picture depicts: what it shows, and the tile standing for the sidecar it reads, whose redrawing asks it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub shows: Shows,
    pub tile: Option<gpui::ImageId>,
}

/// A picture a screen shows: its photo, what it depicts and its room.
pub type Ask = (String, Look, Room);

/// What a screen shows of a picture: one drawing, one drawn, or one that never will be.
#[derive(Clone)]
pub enum Slot {
    Drawing,
    Drawn(Arc<RenderImage>),
    Failed,
}

impl Slot {
    pub fn drawn(&self) -> Option<Arc<RenderImage>> {
        if let Slot::Drawn(picture) = self { Some(picture.clone()) } else { None }
    }
}

type Picture = (Look, Room, Option<Arc<RenderImage>>);
type Gone = Vec<Arc<RenderImage>>;
type Queued = (Ask, futures::channel::oneshot::Sender<Gone>);

/// The pictures by photo, in the order they landed, and the photos the screen last showed, which no landing lets go.
#[derive(Default)]
struct Kept {
    by: HashMap<String, Picture>,
    order: VecDeque<String>,
    shown: HashSet<String>,
}

impl Kept {
    /// `path`'s picture kept, the one it replaces and the oldest no screen shows past `KEPT` given back to be let go.
    fn keep(&mut self, path: String, picture: Picture) -> Gone {
        let mut gone: Gone = self.by.insert(path.clone(), picture).and_then(|(.., p)| p).into_iter().collect();
        self.order.retain(|p| *p != path);
        self.order.push_back(path);
        while self.order.len() > KEPT {
            let Some(at) = self.order.iter().position(|p| !self.shown.contains(p)) else { break };
            let oldest = self.order.remove(at);
            gone.extend(oldest.and_then(|p| self.by.remove(&p)).and_then(|(.., p)| p));
        }
        gone
    }

    /// What shows of `path` as `look` depicts it in `room`, and whether it is to be asked: the picture kept when it
    /// serves, else asked, a smaller one of the same look showing meanwhile.
    fn slot(&self, path: &str, look: &Look, room: Room) -> (Slot, bool) {
        let Some((laid, picture)) = self.by.get(path).filter(|(l, ..)| l == look).map(|(_, r, p)| (*r, p)) else { return (Slot::Drawing, true) };
        let shown = picture.clone().map_or(Slot::Failed, Slot::Drawn);
        (shown, !covers(laid, room))
    }
}

/// The photos asked, in the order the screen shows them, and the one drawing, which no ask repeats while it draws.
#[derive(Default)]
struct Asked {
    queue: VecDeque<Queued>,
    drawing: Option<Ask>,
}

impl Asked {
    /// Whether a picture asked or drawing serves `path` as `look` depicts it in `room`.
    fn serves(&self, path: &str, look: &Look, room: Room) -> bool {
        let serves = |(p, l, r): &Ask| p == path && l == look && covers(*r, room);
        self.queue.iter().any(|(ask, _)| serves(ask)) || self.drawing.as_ref().is_some_and(serves)
    }

    /// The asks of a screen showing `asks`: those of photos it no longer shows dropped, the others in its order.
    fn follow(&mut self, asks: &[Ask]) {
        let at = |path: &str| asks.iter().position(|(p, ..)| p == path);
        self.queue.retain(|((p, ..), _)| at(p).is_some());
        self.queue.make_contiguous().sort_by_key(|((p, ..), _)| at(p));
    }
}

/// The pictures kept by photo, with the look and the room each was rendered for, none where it failed; and the photos
/// asked, drawn one at a time.
#[derive(Clone)]
pub struct Pictures {
    kept: Arc<Mutex<Kept>>,
    asked: Arc<(Mutex<Asked>, Condvar)>,
    started: Arc<OnceLock<()>>,
    engine: Arc<OnceLock<Shared>>,
}

impl Pictures {
    /// Pictures drawn on an engine apart from the canvas's, once the canvas's exists.
    pub fn on(engine: Arc<OnceLock<Shared>>) -> Pictures {
        Pictures { kept: Arc::default(), asked: Arc::default(), started: Arc::default(), engine }
    }

    /// The pictures a screen shows, in its order: each kept one that serves its room, the others asked and the view drawn
    /// again as each lands. Asks for photos it no longer shows are dropped, and no picture it shows is let go.
    pub fn showing<T: 'static>(&self, asks: &[Ask], cx: &Context<T>) -> Vec<Slot> {
        let Ok(mut kept) = self.kept.lock() else { return vec![Slot::Failed; asks.len()] };
        kept.shown = asks.iter().map(|(p, ..)| p.clone()).collect();
        let shown: Vec<(Slot, bool)> = asks.iter().map(|(p, l, r)| kept.slot(p, l, *r)).collect();
        drop(kept);
        let (asked, ready) = &*self.asked;
        let Ok(mut asked) = asked.lock() else { return shown.into_iter().map(|(s, _)| s).collect() };
        for ((path, look, room), _) in asks.iter().zip(&shown).filter(|(_, (_, ask))| *ask) {
            if asked.serves(path, look, *room) {
                continue;
            }
            asked.queue.retain(|((p, ..), _)| p != path);
            let (sent, landed) = futures::channel::oneshot::channel();
            asked.queue.push_back(((path.clone(), look.clone(), *room), sent));
            cx.spawn(async move |this, cx| {
                if let Ok(gone) = landed.await {
                    let _ = this.update(cx, |_, cx| {
                        gone.into_iter().for_each(|image| cx.drop_image(image, None));
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        asked.follow(asks);
        if !asked.queue.is_empty() {
            ready.notify_one();
            self.start();
        }
        shown.into_iter().map(|(s, _)| s).collect()
    }

    /// Each picture kept, by photo, at the pixels it was drawn at.
    pub fn sizes(&self) -> Vec<(String, (i32, i32))> {
        let Ok(kept) = self.kept.lock() else { return Vec::new() };
        let sized = |(path, (.., picture)): (&String, &Picture)| picture.as_ref().map(|p| (path.clone(), (p.size(0).width.0, p.size(0).height.0)));
        kept.by.iter().filter_map(sized).collect()
    }

    /// The drawing thread, started at the first ask: its decodes yield to any the hand waits on.
    fn start(&self) {
        let (kept, asked, engine) = (self.kept.clone(), self.asked.clone(), self.engine.clone());
        self.started.get_or_init(|| {
            let run = move || {
                oni_engine::decode_gate::in_background();
                let editor = loop {
                    if let Some(e) = engine.get() {
                        break e.clone();
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                };
                let (engine, previews) = (crate::gallery::drawer::apart(&editor), Arc::new(Mutex::new(Previews::default())));
                loop {
                    let ((path, look, room), sent) = {
                        let (queue, ready) = &*asked;
                        let mut q = queue.lock().expect("pictures");
                        let ask = loop {
                            match q.queue.pop_front() {
                                Some(ask) => break ask,
                                None => q = ready.wait(q).expect("pictures"),
                            }
                        };
                        q.drawing = Some(ask.0.clone());
                        ask
                    };
                    let made = drawn(&engine, &previews, &path, &look.shows, room);
                    if let Err(e) = &made {
                        eprintln!("oni-studio: a picture not drawn: {}", crate::editor::reader::said(e));
                    }
                    let picture = made.ok().and_then(|(rgba, w, h)| crate::gallery::picture(rgba, w, h));
                    let gone = kept.lock().expect("pictures").keep(path, (look, room, picture));
                    asked.0.lock().expect("pictures").drawing = None;
                    let _ = sent.send(gone);
                }
            };
            let _ = std::thread::Builder::new().name("pictures".into()).spawn(run);
        });
    }
}

/// `path`'s picture as `shows` asks it, at the size `room` shows it, on the screen's primaries.
fn drawn(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, shows: &Shows, room: Room) -> Result<oni_engine::thumbnails::Rgba, String> {
    let side = |cropped: (f64, f64), long: f64| preview_side(cropped, long, room);
    let file = Path::new(path);
    let kept = || oni_settings::sidecar::read(file, oni_decode::decodes_via_mosaic(file)).map(|l| l.settings).unwrap_or_default();
    match shows {
        Shows::Written(given) => oni_engine::thumbnails::pictured(engine, previews, path, &given.clone().unwrap_or_else(kept), &side, Screen::DisplayP3),
        Shows::Framed(film, flat) => oni_engine::thumbnails::framed(engine, previews, path, &on_film(&kept(), *film, flat.as_ref()), &side, Screen::DisplayP3),
    }
}

/// The frame carried onto Prepare's `film` at rest, its flat-field the roll's where one is laid, per-pixel stages only.
pub fn on_film(base: &PipelineSettings, film: ConversionMode, flat: Option<&FlatField>) -> PipelineSettings {
    let mut s = base.carried(film);
    if let Some(flat) = flat {
        s.flat_field = flat.clone();
    }
    s.per_pixel_only()
}

/// A picture laid for `laid` serves `room` when it was drawn for a room as large on both sides.
fn covers(laid: Room, room: Room) -> bool {
    laid.0 >= room.0 && laid.1 >= room.1 && laid.2 >= room.2
}

#[cfg(test)]
mod tests;
