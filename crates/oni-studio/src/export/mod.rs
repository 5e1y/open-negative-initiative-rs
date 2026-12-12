//! Export: the photo shown or the gallery's selection, written with the export settings the person keeps, through the
//! app's own batch, so each file is the app's to the byte; a save panel names one file, a folder takes several.

pub mod screen;
pub mod sheet;
pub mod line;
pub mod column;
pub mod contact;
pub mod folder;
pub mod rows;
pub mod weight;
pub mod presets;
pub mod profiles;
pub mod papers;
pub mod invite;
pub mod flight;

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::Context;
use oni_engine::contact::{ContactSheet, Inks, Lettering, write_contact_sheet};
use oni_engine::export_card::{ARTIST, COPYRIGHT};
use oni_engine::export::{self, Line, Target, batch, clash};
use oni_engine::preferences::Preferences;
use oni_export::file::Ledger;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// The export's state: its sheet, and the batch under way.
#[derive(Default)]
pub struct Export {
    pub sheet: sheet::Sheet,
    /// The batch under way, its Stop raised between files.
    pub running: Option<std::sync::Arc<AtomicBool>>,
    /// A batch pressed whose file or folder is still asked: no other starts until the panel answers.
    pub asking: bool,
    /// The photos the batch under way has written, and how many it writes.
    pub written: (usize, usize),
    /// The files a batch stopped while the sheet stood had written, which its subtitle says until the sheet closes.
    pub stopped: Option<usize>,
    /// The open photo flying onto the lone preview as the sheet opens.
    pub flight: Option<flight::Flying>,
    /// The engine the batches render on, apart from the canvas's, made by the first.
    pub engine: std::sync::Arc<std::sync::OnceLock<oni_engine::render::Shared>>,
}

/// One photo an export writes, read as its key is pressed.
pub struct Photo {
    path: PathBuf,
    settings: PipelineSettings,
    line: Line,
}

/// What an export writes, read whole as its key is pressed: its photos and the person's export settings, artist and
/// copyright, whether its lines are the sheet's, whose first artist and copyright are then remembered, and whether it is
/// one contact sheet, laid on the shapes its lines read once all are.
pub struct Batch {
    photos: Vec<Photo>,
    export: oni_export::Settings,
    artist: String,
    copyright: String,
    lined: bool,
    sheet: bool,
    shapes: Option<Vec<(f64, f64)>>,
}

impl Batch {
    fn targets(&self) -> Vec<Target> {
        self.photos.iter().map(|p| Target { path: p.path.clone(), settings: p.settings.clone() }).collect()
    }

    /// The file `p` or, on a sheet, the batch writes.
    fn named(&self, p: &Photo, sheet: bool) -> String {
        oni_export::name(&p.path, if sheet { tr("Contact Sheet") } else { &p.line.row.name }, self.export.format())
    }

    /// The files in `folder`, each under its line's name.
    fn in_folder(&self, folder: &Path) -> Vec<PathBuf> {
        let rows: Vec<Option<Line>> = self.photos.iter().map(|p| Some(p.line.clone())).collect();
        clash::destinations(folder, &self.targets(), &rows, self.export.format())
    }

    /// What stands in the way of `named`, none where nothing does.
    fn clash(&self, named: &[PathBuf], ledger: &Ledger) -> Option<clash::Notice> {
        let sources: Vec<PathBuf> = self.photos.iter().map(|p| p.path.clone()).collect();
        clash::notice(&oni_export::landing::plan(named, &sources, ledger))
    }
}

/// The export settings the person keeps.
pub fn kept(support: &Path) -> oni_export::Settings {
    Preferences::load(support).string(oni_export::settings::PREFERENCE_KEY).and_then(oni_export::Settings::from_raw_value).unwrap_or_default()
}

/// The proof the person's export settings ask: their space, its colours alone where they chose so.
pub fn proof(support: &Path) -> oni_engine::proof::Wanted {
    let colour_only = Preferences::load(support).bool(oni_engine::export_card::PROOF_COLOUR_ONLY).unwrap_or(false);
    oni_engine::proof::wanted(kept(support).space().clone(), colour_only)
}

impl Studio {
    /// The photos the export writes: those the sheet opened on while it stands, else `export_scope`'s.
    pub fn export_targets(&self) -> Vec<String> {
        match self.export.sheet.open {
            true => self.export.sheet.line.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
            false => self.export_scope(),
        }
    }

    /// The photos the gestures reach; in the editor, the open one and the frames edited together with it, in the folder's
    /// order, as the selection the editor works on.
    pub(crate) fn export_scope(&self) -> Vec<String> {
        if self.scope.is_some() || !self.editing || !self.together() {
            return self.targets();
        }
        let mut frames: Vec<String> = std::iter::once(self.path().to_string()).chain(self.store.together().iter().cloned()).collect();
        frames.sort_by_key(|p| self.paths.iter().position(|q| q == p));
        frames
    }

    /// The settings the editor holds and its sidecars may not yet: the open photo's and each frame's edited together.
    pub(crate) fn held_live(&self) -> Vec<(PathBuf, PipelineSettings)> {
        if !self.editing {
            return Vec::new();
        }
        let together = self.store.together_live().into_iter().map(|(p, s)| (PathBuf::from(p), s));
        std::iter::once((PathBuf::from(self.path()), self.settings().clone())).chain(together).collect()
    }

    /// The photos the export writes, those the editor holds as it holds them, written to their sidecars first, every other
    /// as its sidecar keeps it, each on its line as the sheet shows it, a line not yet read read now.
    pub fn prepared(&mut self, cx: &mut Context<Self>) -> Batch {
        let prefs = Preferences::load(&self.support);
        let export = kept(&self.support);
        let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default().to_string(), prefs.string(COPYRIGHT).unwrap_or_default().to_string());
        let defaults = self.kit_defaults();
        let paths: Vec<PathBuf> = self.export_targets().into_iter().map(PathBuf::from).collect();
        let l = &self.export.sheet.line;
        let lined = self.export.sheet.open && l.paths == paths;
        let shown = |i: usize| l.rows.get(i).cloned().flatten().filter(|_| lined);
        let line = |i: usize, p: &Path| shown(i).unwrap_or_else(|| export::opening_line(p, None, &artist, &copyright, &defaults));
        let lines: Vec<Line> = paths.iter().enumerate().map(|(i, p)| line(i, p)).collect();
        let live = self.held_live();
        if !live.is_empty() {
            self.flush(cx);
        }
        let kept = |p: &PathBuf| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).map(|l| l.settings).unwrap_or_default();
        let held = |p: &PathBuf| live.iter().find(|(o, _)| o == p).map(|(_, s)| s.clone());
        let settings: Vec<PipelineSettings> = paths.iter().map(|p| held(p).unwrap_or_else(|| kept(p))).collect();
        let photos: Vec<Photo> = paths.into_iter().zip(settings).zip(lines).map(|((path, settings), line)| Photo { path, settings, line }).collect();
        // The first line's artist and copyright are the ones remembered, which every line's own is told from.
        let first = photos.first().filter(|_| lined).map(|p| (p.line.row.metadata.artist.clone(), p.line.row.metadata.copyright.clone()));
        let (artist, copyright) = first.unwrap_or((artist, copyright));
        let sheet = self.on_contact_sheet();
        let shapes = self.sheet_shapes().filter(|_| sheet && lined);
        Batch { photos, export, artist, copyright, lined, sheet, shapes }
    }

    /// Its key: a save panel for one photo, a folder for several, a clash asked about, then the files written; none while
    /// a gesture on the disk runs, as it would read the settings that gesture is replacing, nor while another export is
    /// asked or runs.
    pub fn export(&mut self, cx: &mut Context<Self>) {
        if self.busy_said(tr("Export")) || self.export.running.is_some() || self.export.asking {
            return cx.notify();
        }
        let b = self.prepared(cx);
        let ledger = Ledger::in_support(&self.support);
        let one = b.photos.len() == 1 || b.sheet;
        let (panel, folder) = match b.photos.first() {
            Some(p) if one => (Some(b.named(p, b.sheet)), p.path.parent().map(PathBuf::from)),
            _ => (None, None),
        };
        let scripted = folder::scripted();
        let file = panel.filter(|_| scripted.is_none()).map(|name| cx.prompt_for_new_path(&folder.unwrap_or_default(), Some(&name)));
        let count = b.photos.len();
        self.export.asking = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let chosen = match (scripted, file) {
                (Some(answer), _) => answer.await.ok().flatten(),
                (None, Some(file)) => file.await.ok().and_then(Result::ok).flatten(),
                (None, None) => folder::ask_folder(count).await.ok().flatten(),
            };
            let _ = this.update(cx, |this, cx| {
                this.export.asking = false;
                cx.notify();
                if let Some(chosen) = chosen {
                    let named = if one { vec![chosen] } else { b.in_folder(&chosen) };
                    this.export_lands(b, named, one, &ledger, cx);
                }
            });
        })
        .detach();
    }

    /// Where the batch lands: as named where nothing stands in the way, else as the person answers the clash, Replace
    /// destructive and Rename the confirm; an earlier export of ONI's replaced unasked once a save panel asked.
    fn export_lands(&mut self, b: Batch, named: Vec<PathBuf>, asked: bool, ledger: &Ledger, cx: &mut Context<Self>) {
        let Some(n) = b.clash(&named, ledger) else { return self.write_export(b, named, false, cx) };
        if n.replaces && asked {
            return self.write_export(b, named, true, cx);
        }
        let key = if n.replaces { (tr("Replace"), Role::Destructive) } else { (tr("Rename"), Role::Confirm) };
        let (destinations, replaces) = (n.destinations, n.replaces);
        let question = Ask::confirm(n.title, n.message, key.0, key.1);
        self.ask(question, move |this, at, cx| if at == Some(0) { this.write_export(b, destinations, replaces, cx) }, cx);
    }

    /// The batch written into `folder` with no panel, a clash answered by its key: for checks and benches.
    pub fn export_to(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.busy_said(tr("Export")) {
            return cx.notify();
        }
        let b = self.prepared(cx);
        let sheet = b.sheet.then(|| b.photos.first().map(|p| folder.join(b.named(p, true)))).flatten();
        let named = if let Some(sheet) = sheet { vec![sheet] } else if b.photos.len() == 1 { vec![folder.to_path_buf()] } else { b.in_folder(folder) };
        let (destinations, replacing) = match b.clash(&named, &Ledger::in_support(&self.support)) {
            Some(n) => (n.destinations, n.replaces),
            None => (named, false),
        };
        self.write_export(b, destinations, replacing, cx);
    }

    /// The files written off the interface thread on an engine apart from the canvas's, the sheet closed and the bar
    /// counting them and saying how it ended; each file written is noted in the year's journal.
    pub fn write_export(&mut self, b: Batch, destinations: Vec<PathBuf>, replacing: bool, cx: &mut Context<Self>) {
        // The folder named is made, as a save makes it, so one typed or gone since is written into; one that cannot be
        // made says why, the sheet open for another.
        if let Some(Err(e)) = destinations.first().and_then(|d| d.parent()).map(std::fs::create_dir_all) {
            return self.ask(Ask::advice(tr("Export Failed"), oni_export::Failure::Write(e.kind()).to_string()), |_, _, _| {}, cx);
        }
        self.learn_gear(&b);
        if b.lined {
            let mut prefs = Preferences::load(&self.support);
            let _ = prefs.set(ARTIST, b.artist.clone().into()).and_then(|_| prefs.set(COPYRIGHT, b.copyright.clone().into()));
        }
        self.leave_export(cx);
        if b.sheet {
            return self.write_sheet(b, destinations, replacing, cx);
        }
        let Some(editor) = self.renderer.engine.get().cloned() else { return };
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        self.export.running = Some(stop.clone());
        self.export.written = (0, b.photos.len());
        let targets: Vec<Target> = b.photos.iter().map(|p| Target { path: p.path.clone(), settings: p.settings.clone() }).collect();
        cx.notify();
        let (artist, copyright, kept) = (b.artist, b.copyright, self.kit.kept.clone());
        let jobs: Vec<batch::Job> = b
            .photos
            .into_iter()
            .zip(destinations)
            .map(|(p, destination)| {
                let typed = p.line.typed(&artist, &copyright, false);
                let mut metadata = p.line.row.metadata;
                oni_engine::kit::facts::complete(&kept, &mut metadata);
                batch::Job { target: Target { path: p.path, settings: p.settings }, destination, metadata, typed }
            })
            .collect();
        let (apart, support, export) = (self.export.engine.clone(), self.support.clone(), b.export);
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        std::thread::Builder::new()
            .name("export".into())
            .spawn(move || {
                let engine = apart.get_or_init(|| editor.apart().unwrap_or_else(|_| editor.clone())).clone();
                let mut ledger = Ledger::in_support(&support);
                let journal = oni_library::journal::Journal::in_support(&support);
                let mut done = 0;
                let (end, _) = batch::write_batch(&engine, &jobs, &export, &mut ledger, replacing, &stop, |i| {
                    let subject = oni_library::paths::canonical(&jobs[i].target.path);
                    journal.note(oni_library::journal::Kind::Exported, Some(&subject), 0, 0, None, oni_settings::Date::now());
                    done += 1;
                    let _ = tx.unbounded_send(Ok(done));
                });
                let _ = tx.unbounded_send(Err(end));
            })
            .expect("export thread");
        cx.spawn(async move |this, cx| {
            let mut written = 0;
            while let Some(heard) = futures::StreamExt::next(&mut rx).await {
                let _ = this.update(cx, |this, cx| match heard {
                    // The status line counts the files as they land; the end alone is said.
                    Ok(done) => {
                        written = done;
                        this.export.written.0 = done;
                        cx.notify();
                    }
                    Err(end) => {
                        this.export.running = None;
                        let end = match end {
                            batch::End::Done => Ended::Done,
                            batch::End::Stopped => Ended::Stopped,
                            batch::End::Failed(i, e) => {
                                let name = targets[i].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                Ended::Failed(format!("{}: {e}", oni_i18n::named(&name)))
                            }
                        };
                        this.export_told(end, written, targets.first().map(|t| t.path.to_string_lossy().into_owned()));
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}

/// How an export ended, as its notice says it.
enum Ended {
    Done,
    Stopped,
    Failed(String),
}

impl Studio {
    /// An export's end told, Show in Finder on `first` once a file is written; a batch written whole invites a word.
    fn export_told(&mut self, end: Ended, done: usize, first: Option<String>) {
        let whole = matches!(end, Ended::Done) && done > 0;
        self.export.stopped = matches!(end, Ended::Stopped).then_some(done).filter(|_| self.export.sheet.open);
        let (title, said) = match end {
            Ended::Done => (tr("Export"), oni_i18n::trn("{n} photo exported", "{n} photos exported", done as u64)),
            Ended::Stopped => (tr("Export"), oni_i18n::trn("Stopped after {n} file was written.", "Stopped after {n} files were written.", done as u64)),
            Ended::Failed(why) => (tr("Export Failed"), why),
        };
        self.told_in(title, said, first.filter(|_| done > 0));
        if whole {
            self.invite();
        }
    }

    /// The selection written as one contact sheet off the interface thread on the engine apart, through the app's own
    /// writer: numbered on its rolls as the gallery lists them, noted in the year's journal.
    fn write_sheet(&mut self, b: Batch, destinations: Vec<PathBuf>, replacing: bool, cx: &mut Context<Self>) {
        let (Some(editor), Some(destination)) = (self.renderer.engine.get().cloned(), destinations.into_iter().next()) else { return };
        let (shown, named) = (destination.to_string_lossy().into_owned(), destination.file_name().map(|n| n.to_string_lossy().into_owned()));
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        self.export.running = Some(stop.clone());
        // One sheet counts no photos: the status line sweeps while it is written.
        self.export.written = (0, 0);
        let targets = b.targets();
        cx.notify();
        let mut folders: HashMap<String, Vec<String>> = HashMap::new();
        for t in &targets {
            let folder = oni_library::paths::parent(&t.path.to_string_lossy());
            let photos = || self.paths.iter().filter(|p| oni_library::paths::parent(p) == folder).cloned().collect();
            if !folders.contains_key(&folder) {
                folders.insert(folder.clone(), photos());
            }
        }
        let metadata = b.photos.first().map(|p| p.line.row.metadata.clone()).unwrap_or_default();
        // The sheet is laid on the shapes its lines read as it was pressed, so the file has the pixels the column showed.
        let sheet = ContactSheet { targets: targets.clone(), folders, sizes: b.shapes, metadata, destination };
        let [ground, ink, logo] = crate::ds::theme::SHEET_INKS.map(crate::ds::theme::hex).map(|x| [x.r, x.g, x.b]);
        let inks = Inks { ground, numbers: Lettering { ink, weight: crate::ds::theme::SHEET_NUMBER_WEIGHT }, logo };
        let (apart, support, export) = (self.export.engine.clone(), self.support.clone(), b.export);
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("export sheet".into())
            .spawn(move || {
                let engine = apart.get_or_init(|| editor.apart().unwrap_or_else(|_| editor.clone())).clone();
                let mut ledger = Ledger::in_support(&support);
                let written = write_contact_sheet(&engine, &sheet, inks, &export, (&mut ledger, replacing), &stop);
                if matches!(written, Ok(true)) {
                    let journal = oni_library::journal::Journal::in_support(&support);
                    journal.note(oni_library::journal::Kind::Exported, None, 0, 0, None, oni_settings::Date::now());
                }
                let _ = tx.send(written.map_err(|e| e.to_string()));
            })
            .expect("export thread");
        cx.spawn(async move |this, cx| {
            let written = rx.await.unwrap_or_else(|_| Err(String::new()));
            let _ = this.update(cx, |this, cx| {
                this.export.running = None;
                let (end, done) = match written {
                    Ok(true) => (Ended::Done, 1),
                    Ok(false) => (Ended::Stopped, 0),
                    Err(e) => (Ended::Failed(format!("{}: {e}", oni_i18n::named(&named.unwrap_or_default()))), 0),
                };
                this.export_told(end, done, Some(shown));
                cx.notify();
            });
        })
        .detach();
    }
}
