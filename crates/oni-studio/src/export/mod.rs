//! Export: the photo shown or the gallery's selection, written with the export settings the person keeps, through the
//! app's own batch, so each file is the app's to the byte; a save panel names one file, a folder takes several.

pub mod screen;
pub mod sheet;
pub mod line;
pub mod rows;
pub mod weight;
pub mod presets;
pub mod profiles;
pub mod papers;
pub mod invite;

use crate::studio::Studio;
use gpui::{AsyncWindowContext, Context, PathPromptOptions, PromptLevel, Window};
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
    /// The photos the batch under way has written, and how many it writes.
    pub written: (usize, usize),
    /// The engine the batches render on, apart from the canvas's, made by the first.
    pub engine: std::sync::Arc<std::sync::OnceLock<oni_engine::render::Shared>>,
}

/// One photo an export writes, read as its key is pressed.
pub struct Photo {
    path: PathBuf,
    settings: PipelineSettings,
    line: Line,
}

/// What an export writes: its photos and the person's export settings, artist and copyright.
pub struct Batch {
    photos: Vec<Photo>,
    export: oni_export::Settings,
    artist: String,
    copyright: String,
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
    /// The photo open, written to its sidecar first, or the gallery's selection as their sidecars keep them.
    pub fn prepared(&mut self, cx: &mut Context<Self>) -> Batch {
        let prefs = Preferences::load(&self.support);
        let export = kept(&self.support);
        let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default().to_string(), prefs.string(COPYRIGHT).unwrap_or_default().to_string());
        let defaults = self.kit_defaults();
        let photo = |path: PathBuf, settings: PipelineSettings| {
            let line = export::opening_line(&path, None, &artist, &copyright, &defaults);
            Photo { path, settings, line }
        };
        let photos = if self.editing {
            self.flush(cx);
            let mut open = photo(PathBuf::from(self.path()), self.settings().clone());
            if let Some(line) = self.export.sheet.line.line.clone().filter(|_| self.export.sheet.open) {
                open.line = line;
            }
            vec![open]
        } else {
            let paths: Vec<PathBuf> = self.selected.iter().map(|&i| PathBuf::from(&self.paths[i])).collect();
            let kept = |p: &Path| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).map(|l| l.settings).unwrap_or_default();
            paths.into_iter().map(|p| (kept(&p), p)).map(|(s, p)| photo(p, s)).collect()
        };
        Batch { photos, export, artist, copyright }
    }

    /// Its key: a save panel for one photo, a folder for several, a clash asked about, then the files written; none while
    /// a gesture on the disk runs, as it would read the settings that gesture is replacing.
    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy_said() {
            return cx.notify();
        }
        let b = self.prepared(cx);
        let ledger = Ledger::in_support(&self.support);
        let sheet = self.on_contact_sheet();
        let one = b.photos.len() == 1 || sheet;
        let (panel, folder) = match b.photos.first() {
            Some(p) if one => (Some(b.named(p, sheet)), p.path.parent().map(PathBuf::from)),
            _ => (None, None),
        };
        let file = panel.map(|name| cx.prompt_for_new_path(&folder.unwrap_or_default(), Some(&name)));
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr("Export").into()) };
        let folder = file.is_none().then(|| cx.prompt_for_paths(options));
        cx.spawn_in(window, async move |this, cx| {
            let named = match (file, folder) {
                (Some(file), _) => match file.await {
                    Ok(Ok(Some(path))) => vec![path],
                    _ => return,
                },
                (_, Some(folder)) => match folder.await {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => b.in_folder(&paths[0]),
                    _ => return,
                },
                _ => return,
            };
            let Some((destinations, replacing)) = landed(&b, named, one, &ledger, cx).await else { return };
            let _ = this.update(cx, |this, cx| this.write_export(b, destinations, replacing, cx));
        })
        .detach();
    }

    /// The batch written into `folder` with no panel, a clash answered by its key: for checks and benches.
    pub fn export_to(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.busy_said() {
            return cx.notify();
        }
        let b = self.prepared(cx);
        let sheet = self.on_contact_sheet().then(|| b.photos.first().map(|p| folder.join(b.named(p, true)))).flatten();
        let named = if let Some(sheet) = sheet { vec![sheet] } else if b.photos.len() == 1 { vec![folder.to_path_buf()] } else { b.in_folder(folder) };
        let (destinations, replacing) = match b.clash(&named, &Ledger::in_support(&self.support)) {
            Some(n) => (n.destinations, n.replaces),
            None => (named, false),
        };
        self.write_export(b, destinations, replacing, cx);
    }

    /// The files written off the interface thread on an engine apart from the canvas's, the bar counting them and saying
    /// how it ended; each file written is noted in the year's journal.
    pub fn write_export(&mut self, b: Batch, destinations: Vec<PathBuf>, replacing: bool, cx: &mut Context<Self>) {
        // The folder named is made, as a save makes it, so one typed or gone since is written into; one that cannot be
        // made says why.
        if let Some(Err(e)) = destinations.first().and_then(|d| d.parent()).map(std::fs::create_dir_all) {
            self.notice.set(Some(format!("{}: {}", tr("Export Failed"), oni_export::Failure::Write(e.kind()))));
            return cx.notify();
        }
        if self.on_contact_sheet() {
            return self.write_sheet(b, destinations, replacing, cx);
        }
        let Some(editor) = self.renderer.engine.get().cloned() else { return };
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        self.export.running = Some(stop.clone());
        self.export.written = (0, b.photos.len());
        let targets: Vec<Target> = b.photos.iter().map(|p| Target { path: p.path.clone(), settings: p.settings.clone() }).collect();
        self.notice.set(Some(export::subtitle(&targets, true, 0, None)));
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
                let finished = matches!(heard, Err(batch::End::Done));
                let _ = this.update(cx, |this, cx| {
                    this.notice.set(Some(match heard {
                        Ok(done) => {
                            written = done;
                            this.export.written.0 = done;
                            export::subtitle(&targets, true, done, None)
                        }
                        Err(end) => {
                            this.export.running = None;
                            match end {
                                batch::End::Failed(i, e) => {
                                    let name = targets[i].path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                    format!("{}: {e}", oni_i18n::named(&name))
                                }
                                batch::End::Stopped => export::subtitle(&targets, false, written, Some(written)),
                                batch::End::Done => oni_i18n::trn("{n} photo exported", "{n} photos exported", written as u64),
                            }
                        }
                    }));
                    if finished && written > 0 {
                        this.invite();
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

impl Studio {
    /// The selection written as one contact sheet off the interface thread on the engine apart, through the app's own
    /// writer: numbered on its rolls as the gallery lists them, noted in the year's journal.
    fn write_sheet(&mut self, b: Batch, destinations: Vec<PathBuf>, replacing: bool, cx: &mut Context<Self>) {
        let (Some(editor), Some(destination)) = (self.renderer.engine.get().cloned(), destinations.into_iter().next()) else { return };
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        self.export.running = Some(stop.clone());
        let targets = b.targets();
        self.notice.set(Some(export::subtitle(&targets, true, 0, None)));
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
        let sheet = ContactSheet { targets: targets.clone(), folders, sizes: None, metadata, destination };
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
                this.notice.set(Some(match written {
                    Ok(true) => tr("Done").to_string(),
                    Ok(false) => export::subtitle(&targets, false, 0, Some(0)),
                    Err(e) => format!("{}: {e}", tr("Export Failed")),
                }));
                cx.notify();
            });
        })
        .detach();
    }
}

/// Where the batch lands: as named where nothing stands in the way, else as the person answers the clash; an earlier
/// export of ONI's replaced unasked once a save panel asked.
async fn landed(b: &Batch, named: Vec<PathBuf>, asked: bool, ledger: &Ledger, cx: &mut AsyncWindowContext) -> Option<(Vec<PathBuf>, bool)> {
    let Some(n) = b.clash(&named, ledger) else { return Some((named, false)) };
    if n.replaces && asked {
        return Some((named, true));
    }
    let answers = [if n.replaces { tr("Replace") } else { tr("Rename") }, tr("Cancel")];
    let answer = cx.update(|window, cx| window.prompt(PromptLevel::Warning, &n.title, Some(&n.message), &answers, cx)).ok()?;
    (answer.await == Ok(0)).then_some((n.destinations, n.replaces))
}
