//! Previews read off the interface thread for the canvas to open on: the photo a press in the gallery leaves selected,
//! the open photo and its neighbours, the next first; a newer list replaces one under way.

use crate::editor::stand_in::{Picture, Stand};
use crate::studio::Studio;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{Context, RenderImage};
use oni_engine::display::Screen;
use oni_engine::latest::{Latest, Taken};
use oni_settings::frame::Geometry;
use std::path::Path;
use std::sync::{Arc, Mutex, Once, OnceLock};

/// The longest side a preview is read at, whatever the canvas measures yet, so one read serves every opening: a 5K
/// canvas reads it a little soft, for a quarter of a second.
const SIDE: usize = 2560;

/// A preview to read: whose, and the framing to read it under, its sidecar's when none is given.
type Ask = (String, Option<Geometry>);

/// A preview read: whose, under which framing, its kind, and its picture with its size, none for a file carrying none.
pub struct Read {
    path: String,
    framing: Geometry,
    kind: &'static str,
    made: Option<(Arc<RenderImage>, (usize, usize))>,
}

static ASKED: Latest<Vec<Ask>> = Latest::new();
static THREAD: Once = Once::new();
/// The photos whose previews were wanted last, which the previews kept stay among.
static WANTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LANDING: OnceLock<(UnboundedSender<Read>, Mutex<Option<UnboundedReceiver<Read>>>)> = OnceLock::new();

fn landing() -> &'static (UnboundedSender<Read>, Mutex<Option<UnboundedReceiver<Read>>>) {
    LANDING.get_or_init(|| {
        let (tx, rx) = unbounded();
        (tx, Mutex::new(Some(rx)))
    })
}

/// The previews of `wanted` kept, those of `reading` read in order off the interface thread, each handed to the studio
/// as it is read.
pub fn ask(wanted: Vec<String>, reading: Vec<Ask>) {
    *WANTED.lock().expect("wanted") = wanted;
    THREAD.call_once(|| {
        let tx = landing().0.clone();
        let _ = std::thread::Builder::new().name("previews".into()).spawn(move || {
            while let Taken::Value(asks) = ASKED.take(None) {
                for (path, framing) in asks {
                    if ASKED.waiting() {
                        break;
                    }
                    if tx.unbounded_send(read(path, framing)).is_err() {
                        return;
                    }
                }
            }
        });
    });
    ASKED.put(reading);
}

/// `path`'s preview framed as `framing` frames it, else as its sidecar does, on the canvas's screen.
fn read(path: String, framing: Option<Geometry>) -> Read {
    let file = Path::new(&path);
    let mosaic = oni_decode::decodes_via_mosaic(file);
    let framing = framing.unwrap_or_else(|| oni_settings::sidecar::read(file, mosaic).map(|l| l.settings.geometry).unwrap_or_default());
    let made = oni_engine::preview::preview(file, SIDE, Screen::DisplayP3, &framing);
    let made = made.and_then(|(rgba, w, h)| Some((crate::gallery::picture(rgba, w, h)?, (w, h))));
    Read { path, framing, kind: if mosaic { "jpeg" } else { "read" }, made }
}

/// The previews read handed to the studio as they land, for the window's life.
pub fn drain(cx: &mut Context<Studio>) {
    let Some(mut rx) = landing().1.lock().ok().and_then(|mut r| r.take()) else { return };
    cx.spawn(async move |studio, cx| {
        use futures::StreamExt;
        while let Some(read) = rx.next().await {
            if studio.update(cx, |s, cx| s.preview_landed(read, cx)).is_err() {
                return;
            }
        }
    })
    .detach();
}

impl Studio {
    /// The photo a press in the gallery leaves selected, its preview read ahead of its opening.
    pub fn preview_selected(&self) {
        ask(vec![self.path().to_string()], vec![(self.path().to_string(), None)]);
    }

    /// A preview read: kept while its photo is wanted, and laid while the photo open under its framing waits for a
    /// picture, which from the gallery then sets off from its tile.
    fn preview_landed(&mut self, read: Read, cx: &mut Context<Self>) {
        let waits = self.editing && self.path() == read.path && self.settings().geometry == read.framing;
        let wanted = WANTED.lock().expect("wanted").clone();
        self.canvas.update(cx, |c, cx| {
            let s = &mut c.standing;
            let open = waits && s.open == read.path;
            match read.made {
                Some((image, (w, h))) => {
                    let stand = Stand { path: read.path.clone(), picture: Picture::Preview(image), size: (w as f64, h as f64), kind: read.kind };
                    if open && c.shown.is_none() && s.stand.is_none() {
                        s.lay(stand.clone());
                        cx.notify();
                    }
                    if let Some((_, old)) = s.kept.insert(read.path, (read.framing, stand)) {
                        dropped(old, cx);
                    }
                }
                // A photo with no preview opens on an empty canvas, and flies from no tile.
                None if open => s.armed = None,
                None => {}
            }
            // A preview no longer wanted leaves GPUI's atlas too, which keeps a picture until told.
            for p in s.kept.keys().filter(|p| !wanted.contains(p) && **p != s.open).cloned().collect::<Vec<_>>() {
                if let Some((_, old)) = s.kept.remove(&p) {
                    dropped(old, cx);
                }
            }
        });
    }
}

/// A preview let go of, its picture out of GPUI's atlas.
fn dropped(stand: Stand, cx: &mut gpui::App) {
    if let Picture::Preview(image) = stand.picture {
        cx.drop_image(image, None);
    }
}
