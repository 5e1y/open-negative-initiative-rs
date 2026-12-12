//! Nikon High Efficiency RAW made DNGs: offered once as a folder is read and on a photo that could not be
//! decoded; Adobe DNG Converter fetched and installed when missing, the photos converted beside their NEFs, then kept.

use crate::ds::{self, Height, Tone};
use crate::studio::Studio;
use crate::ds::theme;
use futures::StreamExt;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use crate::ds::theme::px;
use oni_engine::{adobe_dng, system};
use oni_i18n::{tr, trn};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often a download's count reaches the sheet.
const TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Offer,
    Fetching,
    Installing,
    Converting,
    Choice,
    Failed,
}

struct Job {
    raws: Vec<PathBuf>,
    /// The photo the editor could not decode, opened again as its DNG.
    from: Option<String>,
    stop: Arc<AtomicBool>,
    converted: Vec<PathBuf>,
    stage: Stage,
    message: String,
    /// The share done, negative while no count is known.
    fraction: f32,
    count: String,
    ready: bool,
}

/// What a job's thread tells the interface.
enum Said {
    Fetching(f32, String),
    Fetched(Result<PathBuf, String>),
    Installed(Result<(), String>),
    Converting(usize, usize),
    Converted(Result<Vec<PathBuf>, String>),
}

#[derive(Default)]
pub struct Converting {
    job: Option<Job>,
    /// The folders whose reading offered the conversion once already.
    offered: HashSet<String>,
    pub failure: Option<Failure>,
    /// The photos whose kept edits Keep for Now answered, the unsaved sheet standing aside while they alone are kept.
    pub kept_for_now: Vec<String>,
}

/// The open photo the canvas cannot show: its path, the card's title and what to do, the nearest folder still on the
/// disk where its original is out of reach, and whether its conversion is offered.
pub struct Failure {
    pub path: String,
    pub title: String,
    pub detail: Option<String>,
    pub folder: Option<String>,
    pub convertible: bool,
}

impl Studio {
    /// The open photo's decode failed: the canvas empties under a card saying why, offering the conversion on a Nikon
    /// High Efficiency RAW.
    pub fn decode_failed(&mut self, path: String, error: &str, cx: &mut Context<Self>) {
        if !self.editing || path != self.path() {
            return;
        }
        // An original out of reach is said in the hand's words, its picture left on the canvas.
        if let Some(f) = crate::editor::absent::looked(&path, self.settings().rgb_passes.as_ref()) {
            self.converting.failure = Some(f);
            return cx.notify();
        }
        let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let failure = if error == oni_engine::render::cut_short() { tr!("{name}: cut short", name = name) } else { tr!("{name}: could not be decoded", name = name) };
        let convertible = adobe_dng::is_nikon_he(Path::new(&path));
        self.canvas.update(cx, |canvas, cx| {
            canvas.shown = None;
            canvas.standing.stand = None;
            cx.notify();
        });
        self.converting.failure = Some(Failure { path, title: failure, detail: None, folder: None, convertible });
        cx.notify();
    }

    /// The card over the canvas while the open photo cannot be shown: a decode's failure over the emptied canvas, or
    /// an original out of reach over its picture, its cause, what to do and the two ways out.
    pub fn failure_card(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let f = self.converting.failure.as_ref()?;
        let Some(detail) = f.detail.clone() else {
            let convert = f.convertible.then(|| ds::key("dng-convert", tr("Convert to DNG")).on_click(cx.listener(|this, _e, _w, cx| this.dng_offered(cx))));
            let card = div().flex().flex_col().items_center().gap(px(theme::SPACE_SM)).child(ds::note(f.title.clone(), true)).children(convert);
            return Some(div().absolute().inset_0().flex().items_center().justify_center().child(card).into_any_element());
        };
        let folder = f.folder.clone().map(|at| ds::key("absent-folder", tr("Show the Folder")).on_click(move |_e, _w, _cx| oni_engine::system::show_folder(Path::new(&at))));
        let back = ds::key("absent-back", tr("Back to the Gallery")).on_click(cx.listener(|this, _e, _w, cx| this.back(cx)));
        let keys = div().flex().justify_end().gap(px(theme::SPACE_SM)).children(folder).child(back);
        let card = div().w(px(theme::NOTICE_WIDTH)).flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).rounded(theme::radius_card());
        let card = card.bg(theme::c(theme::PANEL)).border_1().border_color(theme::c(theme::SEPARATOR)).child(ds::heading(f.title.clone())).child(ds::note(detail, false)).child(keys);
        Some(div().absolute().inset_0().flex().justify_center().pt(px(theme::SPACE_LG * 4.0)).child(card).into_any_element())
    }

    /// The open photo's settings will not be kept, said at the canvas's top centre: its sidecar is a newer build's, or
    /// of an earlier format that could not be brought to this one.
    pub fn read_only_badge(&self) -> Option<AnyElement> {
        (self.editing && self.store.path().is_some() && !self.store.writable()).then(|| {
            let badge = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge()).bg(theme::c(theme::PANEL));
            let badge = badge.border_1().border_color(theme::c(theme::WARNING)).text_size(px(theme::LABEL_SIZE)).text_color(theme::c(theme::WARNING));
            let badge = badge.child(tr("Read-only: settings will not be saved"));
            div().absolute().top(px(read_only_top(self.editor.split.is_some()))).left_0().right_0().flex().justify_center().child(badge).into_any_element()
        })
    }

    /// The failed photo's key: the listed High Efficiency NEFs converted at once, or the converter offered first.
    pub fn dng_offered(&mut self, cx: &mut Context<Self>) {
        let from = self.editing.then(|| self.path().to_string());
        self.dng_propose(self.paths.clone(), from, true, cx);
    }

    /// A folder read offers its High Efficiency NEFs' conversion, once a session.
    pub fn dng_folder_read(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.paths.first().and_then(|p| Path::new(p).parent()) else { return };
        if self.converting.offered.insert(folder.to_string_lossy().into_owned()) {
            self.dng_propose(self.paths.clone(), None, false, cx);
        }
    }

    /// The High Efficiency NEFs found off this thread; a key's press converts them when it can, an offer asks first.
    fn dng_propose(&mut self, listed: Vec<String>, from: Option<String>, clicked: bool, cx: &mut Context<Self>) {
        if self.converting.job.is_some() {
            return;
        }
        let found = cx.background_executor().spawn(async move { adobe_dng::convertible(&listed) });
        cx.spawn(async move |this, cx| {
            let raws = found.await;
            let _ = this.update(cx, |this, cx| this.dng_proposed(raws, from, clicked, cx));
        })
        .detach();
    }

    fn dng_proposed(&mut self, raws: Vec<PathBuf>, from: Option<String>, clicked: bool, cx: &mut Context<Self>) {
        if raws.is_empty() || self.converting.job.is_some() {
            return;
        }
        let ready = adobe_dng::installed();
        let found = trn(
            "One listed photo is Nikon High Efficiency RAW, which ONI reads once it is converted to a lossless DNG beside it.",
            "{n} listed photos are Nikon High Efficiency RAW, which ONI reads once they are converted to lossless DNGs beside them.",
            raws.len() as u64,
        );
        let message = match ready {
            Some(_) => found,
            None => format!("{found}\n\n{}", tr("Adobe DNG Converter, free from Adobe, converts them: ONI downloads it from Adobe (about 1.8 GB), then opens its installer.")),
        };
        let stop = Arc::default();
        let job = Job { raws, from, stop, converted: Vec::new(), stage: Stage::Offer, message, fraction: -1.0, count: String::new(), ready: ready.is_some() };
        self.converting.job = Some(job);
        match (clicked, ready) {
            (true, Some(program)) => self.dng_convert(program, cx),
            _ => cx.notify(),
        }
    }

    /// The job's stage and words as the sheet shows them.
    fn dng_stage(&mut self, stage: Stage, message: &str, fraction: f32) -> Option<Arc<AtomicBool>> {
        let job = self.converting.job.as_mut()?;
        (job.stage, job.message, job.fraction, job.count) = (stage, message.to_string(), fraction, String::new());
        Some(job.stop.clone())
    }

    /// A channel the job's thread speaks on, heard while the job it was opened for is the one under way.
    fn dng_listen(stop: Arc<AtomicBool>, cx: &mut Context<Self>) -> futures::channel::mpsc::UnboundedSender<Said> {
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        cx.spawn(async move |this, cx| {
            while let Some(said) = rx.next().await {
                let heard = this.update(cx, |this, cx| {
                    if this.converting.job.as_ref().is_some_and(|j| Arc::ptr_eq(&j.stop, &stop)) {
                        this.dng_said(said, cx);
                    }
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
        tx
    }

    /// The offer's key: the conversion when the converter is there, else its installer fetched and opened off this
    /// thread, the conversion following its close.
    fn dng_install(&mut self, cx: &mut Context<Self>) {
        if let Some(program) = adobe_dng::installed() {
            return self.dng_convert(program, cx);
        }
        let Some(stop) = self.dng_stage(Stage::Fetching, tr("Downloading Adobe DNG Converter from Adobe…"), 0.0) else { return };
        let tx = Self::dng_listen(stop.clone(), cx);
        let folder = system::caches().join("Adobe DNG Converter");
        std::thread::spawn(move || {
            let told = Mutex::new(Instant::now());
            let going = |done: u64, total: Option<u64>| {
                let mut at = told.lock().unwrap_or_else(|e| e.into_inner());
                if at.elapsed() >= TICK {
                    *at = Instant::now();
                    let count = match total {
                        Some(t) => tr!("{done} MB of {total} MB", done = done.div_ceil(1_000_000), total = t.div_ceil(1_000_000)),
                        None => tr!("{done} MB", done = done.div_ceil(1_000_000)),
                    };
                    let _ = tx.unbounded_send(Said::Fetching(total.map_or(-1.0, |t| done as f32 / t.max(1) as f32), count));
                }
                !stop.load(Ordering::Relaxed)
            };
            let fetched = adobe_dng::fetch(&folder, &going);
            let Ok(installer) = fetched.clone() else { return drop(tx.unbounded_send(Said::Fetched(fetched))) };
            let _ = tx.unbounded_send(Said::Fetched(fetched));
            let ran = adobe_dng::run_installer(&installer);
            if adobe_dng::installed().is_some() {
                let _ = std::fs::remove_file(&installer);
            }
            let _ = tx.unbounded_send(Said::Installed(ran));
        });
        cx.notify();
    }

    /// The job's High Efficiency NEFs converted off this thread, the count moving on the sheet.
    fn dng_convert(&mut self, program: PathBuf, cx: &mut Context<Self>) {
        let Some(stop) = self.dng_stage(Stage::Converting, tr("Converting the High Efficiency NEF files to DNG…"), 0.0) else { return };
        let raws = self.converting.job.as_ref().map(|j| j.raws.clone()).unwrap_or_default();
        let tx = Self::dng_listen(stop.clone(), cx);
        std::thread::spawn(move || {
            let total = raws.len();
            let going = |done: usize| {
                let _ = tx.unbounded_send(Said::Converting(done, total));
                !stop.load(Ordering::Relaxed)
            };
            let converted = if raws.is_empty() { Ok(Vec::new()) } else { adobe_dng::convert(&program, &raws, &going) };
            let _ = tx.unbounded_send(Said::Converted(converted));
        });
        cx.notify();
    }

    fn dng_said(&mut self, said: Said, cx: &mut Context<Self>) {
        match said {
            Said::Fetching(fraction, count) => {
                if let Some(job) = self.converting.job.as_mut() {
                    (job.fraction, job.count) = (fraction, count);
                }
            }
            Said::Fetched(Ok(_)) => {
                let installing = tr("Adobe’s installer is open: follow it to the end. ONI converts the photos once Adobe DNG Converter is installed.");
                self.dng_stage(Stage::Installing, installing, -1.0);
            }
            Said::Fetched(Err(e)) if e.is_empty() => {}
            Said::Fetched(Err(e)) => self.dng_failed(tr!("Adobe DNG Converter could not be downloaded: {error}", error = e)),
            Said::Installed(ran) => match (adobe_dng::installed(), ran) {
                (Some(program), _) => return self.dng_convert(program, cx),
                (None, Err(e)) => self.dng_failed(tr!("Adobe DNG Converter could not be installed: {error}", error = e)),
                (None, Ok(())) => self.dng_failed(tr("Adobe DNG Converter is not installed: its installer closed before the end.").to_string()),
            },
            Said::Converting(done, total) => {
                if let Some(job) = self.converting.job.as_mut() {
                    (job.fraction, job.count) = (done as f32 / total.max(1) as f32, tr!("{done} of {total}", done = done, total = total));
                }
            }
            Said::Converted(Err(e)) => self.dng_failed(e),
            Said::Converted(Ok(converted)) if converted.is_empty() => self.dng_failed(tr("The folder holds no High Efficiency NEF file left to convert.").to_string()),
            Said::Converted(Ok(converted)) => {
                let written = trn("One DNG stands beside its NEF file, which ONI no longer shows.", "{n} DNGs stand beside their NEF files, which ONI no longer shows.", converted.len() as u64);
                self.dng_stage(Stage::Choice, &written, 1.0);
                if let Some(job) = self.converting.job.as_mut() {
                    job.converted = converted;
                }
            }
        }
        cx.notify();
    }

    fn dng_failed(&mut self, why: String) {
        self.dng_stage(Stage::Failed, &why, -1.0);
    }

    /// The NEFs sent to the Trash or kept, the folder listed again, and the photo the editor failed on opened as its DNG.
    fn dng_kept(&mut self, dngs_only: bool, cx: &mut Context<Self>) {
        let Some(job) = self.converting.job.take() else { return };
        let refused = if dngs_only { job.converted.iter().filter(|raw| system::trash(raw).is_err()).count() } else { 0 };
        if refused > 0 {
            self.say_in_status(trn("One NEF file could not be moved to the Trash.", "{n} NEF files could not be moved to the Trash.", refused as u64), cx);
        }
        self.refresh(cx);
        let Some(from) = job.from else { return cx.notify() };
        let raw = Path::new(&from);
        let dng = if job.converted.iter().any(|c| c == raw) { adobe_dng::twin(raw).to_string_lossy().into_owned() } else { from.clone() };
        if let Some(at) = self.paths.iter().position(|p| *p == dng) {
            self.index = at;
            self.converting.failure = None;
            self.open(cx);
        }
        cx.notify();
    }

    /// The sheet closed: a job under way stops where it stands.
    fn dng_closed(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = self.converting.job.take() {
            job.stop.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    /// Escape on the sheet: its Cancel or its OK, the choice between the files waiting on a press.
    pub(crate) fn dng_escaped(&mut self, cx: &mut Context<Self>) {
        if self.converting.job.as_ref().is_some_and(|j| j.stage != Stage::Choice) {
            self.dng_closed(cx);
        }
    }

    /// Whether the conversion's sheet stands over the window.
    pub fn converting_shown(&self) -> bool {
        self.converting.job.is_some()
    }

    /// The sheet while a job is under way.
    pub fn converting_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.converting.job.as_ref()?;
        let title = if job.stage == Stage::Choice { tr("The DNGs Are Written") } else { tr("Nikon High Efficiency RAW") };
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(title);
        let mut card = ds::sheet().id("dng-card").child(head).child(ds::caption(job.message.clone()));
        if matches!(job.stage, Stage::Fetching | Stage::Installing | Stage::Converting) {
            card = card.child(ds::progress(job.fraction)).when(!job.count.is_empty(), |d| d.child(ds::caption(job.count.clone())));
        }
        let cancel = || ds::key("dng-cancel", tr("Cancel")).on_click(cx.listener(|this, _e, _w, cx| this.dng_closed(cx)));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM));
        card = match job.stage {
            Stage::Choice => {
                let only = ds::key_as("dng-only", tr("Keep the new DNGs only"), Tone::Accent, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.dng_kept(true, cx)));
                let both = ds::key("dng-both", tr("Keep the incompatible NEF files")).on_click(cx.listener(|this, _e, _w, cx| this.dng_kept(false, cx)));
                card.child(choice(only, tr("Recommended. The NEF files go to the Trash.")))
                    .child(choice(both, tr("The best option if you already opened them in another software.")))
            }
            Stage::Failed => card.child(foot.child(ds::key_as("dng-ok", tr("OK"), Tone::Keycap, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.dng_closed(cx))))),
            Stage::Offer => {
                let commit = if job.ready { tr("Convert to DNG") } else { tr("Download and Install") };
                let commit = ds::cap("dng-install", None, commit, theme::ACCENT, true).on_click(cx.listener(|this, _e, _w, cx| this.dng_install(cx)));
                card.child(foot.child(cancel()).child(commit))
            }
            _ => card.child(foot.child(cancel())),
        };
        let card = card.on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(crate::ds::veil("dng-veil", card).into_any_element())
    }

    /// A script's step on the conversion: `offer` (the failed photo's key), `install`, `keep <dngs|both>`, `close`.
    pub fn dng_step(&mut self, verb: &str, cx: &mut Context<Self>) {
        match verb {
            "offer" => self.dng_offered(cx),
            "folder" => self.dng_folder_read(cx),
            "install" => self.dng_install(cx),
            "keep-dngs" => self.dng_kept(true, cx),
            "keep-both" => self.dng_kept(false, cx),
            _ => self.dng_closed(cx),
        }
    }
}

/// One way to end the conversion: its key and what it does.
fn choice(key: gpui::Stateful<gpui::Div>, note: &str) -> gpui::Div {
    div().flex().flex_col().items_start().gap(px(theme::SPACE_XS)).child(key).child(ds::caption(note.to_string()))
}


/// The read-only badge's top on the canvas: under Compare's side names while the split shows, else near the top.
fn read_only_top(compared: bool) -> f32 {
    if compared { theme::SPACE_LG + theme::SPACE_XS } else { theme::SPACE_SM }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_read_only_badge_lies_under_compares_names() {
        assert_eq!(super::read_only_top(true), 28.0, "under Before and After");
        assert_eq!(super::read_only_top(false), 8.0);
        // Twin: the badge laid near the top under Compare would cover the side names.
        assert_ne!(super::read_only_top(true), super::read_only_top(false));
    }
}
