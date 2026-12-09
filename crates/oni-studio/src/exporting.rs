//! Export: the photo shown or the gallery's selection, written with the export settings the person keeps, through the
//! app's own batch, so each file is the app's to the byte; a save panel names one file, a folder takes several.

use crate::studio::Studio;
use gpui::{AsyncWindowContext, Context, PathPromptOptions, PromptLevel, Window};
use oni_app::app::export_card::{ARTIST, COPYRIGHT};
use oni_app::export::{self, Line, Target, batch, clash};
use oni_app::preferences::Preferences;
use oni_export::file::Ledger;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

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
pub fn proof(support: &Path) -> oni_app::proof::Wanted {
    let colour_only = Preferences::load(support).bool(oni_app::app::export_card::PROOF_COLOUR_ONLY).unwrap_or(false);
    oni_app::proof::wanted(kept(support).space().clone(), colour_only)
}

impl Studio {
    /// The photo open, written to its sidecar first, or the gallery's selection as their sidecars keep them.
    pub fn prepared(&mut self, cx: &mut Context<Self>) -> Batch {
        let prefs = Preferences::load(&self.support);
        let export = kept(&self.support);
        let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default().to_string(), prefs.string(COPYRIGHT).unwrap_or_default().to_string());
        let photo = |path: PathBuf, settings: PipelineSettings| {
            let line = export::opening_line(&path, None, &artist, &copyright, &Default::default());
            Photo { path, settings, line }
        };
        let photos = if self.editing {
            self.flush(cx);
            vec![photo(PathBuf::from(self.path()), self.settings().clone())]
        } else {
            let paths: Vec<PathBuf> = self.selected.iter().map(|&i| PathBuf::from(&self.paths[i])).collect();
            let kept = |p: &Path| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).map(|l| l.settings).unwrap_or_default();
            paths.into_iter().map(|p| (kept(&p), p)).map(|(s, p)| photo(p, s)).collect()
        };
        Batch { photos, export, artist, copyright }
    }

    /// Its key: a save panel for one photo, a folder for several, a clash asked about, then the files written.
    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exporting.is_some() {
            return;
        }
        let b = self.prepared(cx);
        let ledger = Ledger::in_support(&self.support);
        let one = b.photos.len() == 1;
        let (panel, folder) = match b.photos.first() {
            Some(p) if one => (Some(oni_export::name(&p.path, &p.line.row.name, b.export.format())), p.path.parent().map(PathBuf::from)),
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
        let b = self.prepared(cx);
        let named = if b.photos.len() == 1 { vec![folder.to_path_buf()] } else { b.in_folder(folder) };
        let (destinations, replacing) = match b.clash(&named, &Ledger::in_support(&self.support)) {
            Some(n) => (n.destinations, n.replaces),
            None => (named, false),
        };
        self.write_export(b, destinations, replacing, cx);
    }

    /// The files written off the interface thread on an engine apart from the canvas's, the bar counting them and saying
    /// how it ended; each file written is noted in the year's journal, as the app notes it.
    pub fn write_export(&mut self, b: Batch, destinations: Vec<PathBuf>, replacing: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.renderer.engine.get().cloned() else { return };
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        self.exporting = Some(stop.clone());
        let targets: Vec<Target> = b.photos.iter().map(|p| Target { path: p.path.clone(), settings: p.settings.clone() }).collect();
        self.notice = Some(export::subtitle(&targets, true, 0, None));
        cx.notify();
        let (artist, copyright) = (b.artist, b.copyright);
        let jobs: Vec<batch::Job> = b
            .photos
            .into_iter()
            .zip(destinations)
            .map(|(p, destination)| {
                let typed = p.line.typed(&artist, &copyright, false);
                batch::Job { target: Target { path: p.path, settings: p.settings }, destination, metadata: p.line.row.metadata, typed }
            })
            .collect();
        let (apart, support, export) = (self.apart.clone(), self.support.clone(), b.export);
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
                let _ = this.update(cx, |this, cx| {
                    this.notice = Some(match heard {
                        Ok(done) => {
                            written = done;
                            export::subtitle(&targets, true, done, None)
                        }
                        Err(end) => {
                            this.exporting = None;
                            match end {
                                batch::End::Failed(_, e) => format!("{}: {e}", tr("Export Failed")),
                                batch::End::Stopped => export::subtitle(&targets, false, written, Some(written)),
                                batch::End::Done => tr("Done").to_string(),
                            }
                        }
                    });
                    cx.notify();
                });
            }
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
