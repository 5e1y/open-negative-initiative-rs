//! Edit Together: the photos selected opened as one, five to a row in place of the
//! canvas, the store laying every step on all of them; a thread of its own draws each frame, the latest ask first.

use crate::editor::reader;
use crate::gallery::picture;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, ObjectFit, RenderImage, StyledImage, div, img, prelude::*, relative};
use crate::ds::theme::px;
use oni_engine::display::{Params, Screen};
use oni_engine::render::{self, Previews, Shared};
use oni_measure::histogram::Histogram;
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// A frame drawn: its photo, its picture and the sheet's count, every frame of the ask drawn so far.
pub type Drawn = (String, Arc<RenderImage>, Histogram);

/// The frames to draw, each on its settings.
type Ask = Vec<(String, PipelineSettings)>;

/// A frame's long side on the sheet and the frames a row.
const SIDE: usize = 1024;
const COLUMNS: usize = 5;

/// The interface's side of the sheet's thread: the latest ask waiting, an older one dropped, and the frames it drew.
#[derive(Default)]
pub struct Sheet {
    slot: Arc<(Mutex<Option<Ask>>, Condvar)>,
    frames: HashMap<String, Arc<RenderImage>>,
    /// Each slider's span over the frames together, read once a frame is laid out.
    pub spans: HashMap<&'static str, (f32, f32)>,
}

impl Sheet {
    /// Starts the thread drawing the frames once the canvas's engine exists, each sent on `landed`.
    pub fn start(engine: Arc<OnceLock<Shared>>, landed: futures::channel::mpsc::UnboundedSender<Drawn>) -> Sheet {
        let sheet = Sheet::default();
        let slot = sheet.slot.clone();
        let run = move || {
            let editor = loop {
                if let Some(e) = engine.get() {
                    break e.clone();
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            };
            // Its own engine on the canvas's device, as the tiles have.
            let engine = crate::gallery::apart(&editor);
            let previews = Arc::new(Mutex::new(Previews::default()));
            let mut drawn: HashMap<String, (PipelineSettings, Histogram)> = HashMap::new();
            loop {
                let ask = {
                    let (held, ready) = &*slot;
                    let mut held = held.lock().expect("sheet");
                    while held.is_none() {
                        held = ready.wait(held).expect("sheet");
                    }
                    held.take().expect("an ask")
                };
                let paths: Vec<String> = ask.iter().map(|(p, _)| p.clone()).collect();
                for (path, settings) in ask {
                    // A newer ask replaces what is left of this one.
                    if slot.0.lock().is_ok_and(|s| s.is_some()) {
                        break;
                    }
                    if drawn.get(&path).is_some_and(|(s, _)| *s == settings) {
                        continue;
                    }
                    match frame(&engine, &previews, &path, &settings) {
                        Ok((pic, count)) => {
                            drawn.insert(path.clone(), (settings, count));
                            let sheet = summed(paths.iter().filter_map(|p| drawn.get(p).map(|(_, h)| h)));
                            if landed.unbounded_send((path, pic, sheet)).is_err() {
                                return;
                            }
                        }
                        Err(e) => eprintln!("oni-studio: a frame together: {}", reader::said(&e)),
                    }
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("together".into()).spawn(run) {
            eprintln!("oni-studio: no thread for the sheet: {e}");
        }
        sheet
    }

    fn ask(&self, frames: Ask) {
        let (held, ready) = &*self.slot;
        if let Ok(mut held) = held.lock() {
            *held = Some(frames);
            ready.notify_one();
        }
    }
}

/// The frames' counts added, as one sheet holding them all.
fn summed<'a>(counts: impl Iterator<Item = &'a Histogram>) -> Histogram {
    let mut sum = Histogram::default();
    for h in counts {
        sum.rgb.resize(h.rgb.len().max(sum.rgb.len()), [0.0; 3]);
        sum.luma.resize(h.luma.len().max(sum.luma.len()), 0.0);
        for (s, b) in sum.rgb.iter_mut().zip(&h.rgb) {
            *s = [s[0] + b[0], s[1] + b[1], s[2] + b[2]];
        }
        sum.luma.iter_mut().zip(&h.luma).for_each(|(s, b)| *s += b);
    }
    sum
}

/// One frame through the whole pipeline at `SIDE` and its count, its decode kept for the next ask.
fn frame(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &PipelineSettings) -> Result<(Arc<RenderImage>, Histogram), String> {
    let reading = render::Reading::of(settings);
    let known = previews.lock().map_err(|e| e.to_string())?.get(path, &reading);
    let negative = match known {
        Some(n) => n,
        None => {
            let n = Arc::new(engine.prepare(render::decode_for(Path::new(path), reading.clone(), render::PREVIEW_SIDE)?)?);
            previews.lock().map_err(|e| e.to_string())?.insert(path.to_string(), reading, n.clone());
            n
        }
    };
    let linear = engine.lock().map_err(|e| e.to_string())?.render(&negative, settings, Some(SIDE))?;
    let (w, h) = (linear.width, linear.height);
    let count = oni_engine::histogram::measure(&linear.pixels, w, h, Screen::DisplayP3);
    let rgba = render::encoded(&linear, &Params::new(Screen::DisplayP3, w as u32, h as u32, 1), 1);
    Ok((picture(rgba, w, h).ok_or_else(|| "a frame not laid".to_string())?, count))
}

impl Studio {
    pub fn together(&self) -> bool {
        !self.store.together().is_empty()
    }

    /// Each slider's span over the frames together, from the open frame's value; none where every frame reads it.
    pub fn together_spans(&self) -> HashMap<&'static str, (f32, f32)> {
        if !self.together() {
            return HashMap::new();
        }
        let (live, open) = (self.store.together_live(), self.settings());
        let span = |p: &'static oni_params::Param| {
            let k = p.slider()?;
            let at = k.knob.get(open);
            let (lo, hi) = live.iter().map(|(_, l)| k.knob.get(l) - at).fold((0.0f32, 0.0f32), |(lo, hi), d| (lo.min(d), hi.max(d)));
            (hi - lo > 1e-6).then_some((p.id, (lo, hi)))
        };
        oni_params::all().iter().filter_map(span).collect()
    }

    /// The selection edited together around the open photo, two photos or more; the store reads the others' sidecars.
    pub fn join_selection(&mut self, cx: &mut Context<Self>) {
        let open = self.path().to_string();
        let others: Vec<String> = self.selected.iter().map(|&i| self.paths[i].clone()).filter(|p| *p != open).collect();
        if others.is_empty() || !self.selected.contains(&self.index) {
            return;
        }
        if self.store.set_together(others) {
            self.prepare.landed = None;
            self.lay_split(None, cx);
            self.ask_sheet();
        }
        cx.notify();
    }

    /// The open photo alone again, the frame a roll prepared landed on left, the frames drawn let go.
    pub fn leave_together(&mut self, cx: &mut Context<Self>) {
        self.prepare.landed = None;
        if self.together() {
            self.store.set_together(Vec::new());
        }
        self.editor.sheet.frames.drain().for_each(|(_, old)| cx.drop_image(old, None));
    }

    /// Every frame together asked on the settings it shows, the open one's preview included, in the roll's order.
    pub fn ask_sheet(&self) {
        let mut frames: Ask = self.store.together_live();
        frames.push((self.path().to_string(), self.previewed()));
        let at = |p: &String| self.paths.iter().position(|q| q == p).unwrap_or(usize::MAX);
        frames.sort_by_key(|(p, _)| at(p));
        self.editor.sheet.ask(frames);
    }

    /// A frame drawn, laid on the sheet, the picture it replaces let go, and the sheet's count shown; one landing after
    /// the sheet closed let go at once.
    pub fn frame_landed(&mut self, (path, pic, sheet): Drawn, cx: &mut Context<Self>) {
        if !self.together() {
            return cx.drop_image(pic, None);
        }
        if let Some(old) = self.editor.sheet.frames.insert(path, pic) {
            cx.drop_image(old, None);
        }
        self.editor.histogram.update(cx, |v, cx| v.counted(sheet, cx));
        cx.notify();
    }

    /// The sheet: every frame together in the roll's order, its name under it, the open one's lit.
    pub fn sheet_view(&self) -> Option<AnyElement> {
        if !self.together() {
            return None;
        }
        let open = self.path();
        let mut frames: Vec<&String> = self.store.together().iter().chain([&self.paths[self.index]]).collect();
        frames.sort_by_key(|p| self.paths.iter().position(|q| q == *p));
        let columns = frames.len().min(COLUMNS);
        let sheet = div().id("sheet").absolute().inset_0().occlude().overflow_y_scroll().bg(c(theme::CANVAS)).p(px(theme::SPACE_MD));
        let mut sheet = sheet.flex().flex_wrap().content_center().items_center();
        for path in frames {
            let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            // The gallery's tile stands in until the frame is drawn.
            let shown = self.editor.sheet.frames.get(path).or_else(|| self.gallery.tiles.get(path));
            let ratio = |p: &Arc<RenderImage>| p.size(0).width.0 as f32 / p.size(0).height.0.max(1) as f32;
            let picture = shown.map(|p| div().w_full().aspect_ratio(ratio(p)).child(img(p.clone()).size_full().object_fit(ObjectFit::Contain)));
            let ink = if path == open { theme::ACCENT } else { theme::TEXT_SECONDARY };
            let label = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(ink)).child(name);
            let cell = div().w(relative(1.0 / columns as f32)).p(px(theme::SPACE_SM)).flex().flex_col().items_center().gap(px(theme::SPACE_XS));
            sheet = sheet.child(cell.children(picture).child(label));
        }
        Some(sheet.into_any_element())
    }
}
