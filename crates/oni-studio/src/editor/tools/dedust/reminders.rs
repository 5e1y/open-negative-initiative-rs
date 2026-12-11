//! The dust each correction covers, as the frame shows it with no patch: De-dust's tiles, rendered off the interface
//! thread and kept until the photo's look moves.

use super::Dust;
use crate::studio::Studio;
use gpui::{Context, RenderImage};
use oni_engine::display::{Params, Screen};
use oni_engine::render::{self, Reading};
use oni_settings::PipelineSettings;
use oni_settings::id::Id;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// A tile's dust as the screen shows it: its correction, its pixels in RGBA and its size.
type Drawn = (Id, Vec<u8>, usize, usize);

/// The look the tiles were rendered on, each tile by its correction, whether a render is out or the look's failed,
/// which is not asked again until the look moves, and the tiles of a look gone, let go once the interface can.
#[derive(Default)]
pub(super) struct Kept {
    path: String,
    look: Option<PipelineSettings>,
    images: HashMap<Id, Arc<RenderImage>>,
    asking: bool,
    failed: bool,
    gone: Vec<Arc<RenderImage>>,
}

/// The photo's settings with no correction: what a tile shows, whatever was healed since.
fn look_of(settings: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { corrections: Vec::new(), ..settings.clone() }
}

impl Dust {
    /// Correction `id`'s dust once it landed.
    pub fn reminder(&self, id: Id) -> Option<Arc<RenderImage>> {
        self.reminders.borrow().images.get(&id).cloned()
    }
}

impl Studio {
    /// The tiles' dust the pane lacks rendered on a thread, every one again once the photo's look moved; none while a
    /// hand is down on the canvas.
    pub(super) fn ask_reminders(&self, cx: &Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned().filter(|_| self.editor.hold.is_none()) else { return };
        let (path, settings) = (self.path().to_string(), self.settings().clone());
        let look = look_of(&settings);
        let lacking: Vec<(Id, Vec<oni_settings::cg::Point>, f64)> = {
            let mut k = self.editor.dust.reminders.borrow_mut();
            if k.path != path || k.look.as_ref() != Some(&look) {
                let gone: Vec<_> = k.images.drain().map(|(_, i)| i).collect();
                k.gone.extend(gone);
                (k.path, k.look, k.failed) = (path.clone(), Some(look.clone()), false);
            }
            if k.asking || k.failed {
                return;
            }
            let lacking: Vec<_> = settings.corrections.iter().filter(|c| !c.stroke.is_empty() && !k.images.contains_key(&c.id)).map(|c| (c.id, c.stroke.clone(), c.radius)).collect();
            k.asking = !lacking.is_empty();
            lacking
        };
        if lacking.is_empty() {
            return;
        }
        let (tx, rx) = futures::channel::oneshot::channel();
        let draw = {
            let path = path.clone();
            move || -> Result<Vec<Drawn>, String> {
                let negative = engine.prepare(render::decode(Path::new(&path), Reading::of(&settings))?)?;
                // A stroke lies on the scan; its tile is cut from the frame the canvas shows.
                let placing = settings.placing(negative.full());
                let strokes: Vec<_> = lacking.iter().map(|(_, s, r)| (s.iter().map(|p| placing.on_frame(*p)).map(|f| (f.x, f.y)).collect(), *r)).collect();
                let list = engine.lock()?.originals(&negative, &settings, &strokes)?;
                let screen = |w: usize, h: usize| Params::new(Screen::DisplayP3, w as u32, h as u32, 0);
                Ok(lacking.iter().zip(list).map(|((id, ..), l)| (*id, render::encoded(&l, &screen(l.width, l.height), 1), l.width, l.height)).collect())
            }
        };
        let _ = std::thread::Builder::new().name("dust tiles".into()).spawn(move || drop(tx.send(draw())));
        cx.spawn(async move |this, cx| {
            let drawn = rx.await.unwrap_or_else(|_| Err("the tiles' thread ended".into()));
            let _ = this.update(cx, |this, cx| this.reminders_landed(&path, &look, drawn, cx));
        })
        .detach();
    }

    /// The tiles' dust landed, kept if the photo still shows that look, else asked again; the tiles of a look gone let go.
    fn reminders_landed(&mut self, path: &str, look: &PipelineSettings, drawn: Result<Vec<Drawn>, String>, cx: &mut Context<Self>) {
        let gone = {
            let mut k = self.editor.dust.reminders.borrow_mut();
            k.asking = false;
            match drawn {
                Ok(drawn) if k.path == path && k.look.as_ref() == Some(look) => {
                    let laid = drawn.into_iter().filter_map(|(id, rgba, w, h)| Some((id, crate::gallery::picture(rgba, w, h)?)));
                    let replaced: Vec<_> = laid.filter_map(|(id, i)| k.images.insert(id, i)).collect();
                    k.gone.extend(replaced);
                }
                Ok(_) => {}
                Err(e) => {
                    k.failed = true;
                    eprintln!("dust tiles not drawn: {}", crate::editor::reader::said(&e));
                }
            }
            std::mem::take(&mut k.gone)
        };
        for image in gone {
            cx.drop_image(image, None);
        }
        cx.notify();
    }
}
