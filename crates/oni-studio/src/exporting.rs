//! Export: the photo shown, written with the export settings the person keeps, through the app's own batch, so the file
//! is the app's to the byte; a save panel names it, and a file of another app in its way is asked about before it lands.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_app::app::export_card::{ARTIST, COPYRIGHT};
use oni_app::export::{self, Line, Target, batch};
use oni_app::preferences::Preferences;
use oni_export::file::Ledger;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// What an export writes, read as its key is pressed.
pub struct Prepared {
    path: PathBuf,
    settings: PipelineSettings,
    export: oni_export::Settings,
    line: Line,
    artist: String,
    copyright: String,
}

impl Studio {
    /// The photo shown as it stands, the open one written to its sidecar first, with the person's export settings.
    pub fn prepared(&mut self, cx: &mut Context<Self>) -> Prepared {
        let path = PathBuf::from(self.path());
        let settings = if self.editing {
            self.flush(cx);
            self.settings().clone()
        } else {
            oni_settings::sidecar::read(&path, oni_decode::decodes_via_mosaic(&path)).map(|l| l.settings).unwrap_or_default()
        };
        let prefs = Preferences::load(&self.support);
        let export = prefs.string(oni_export::settings::PREFERENCE_KEY).and_then(oni_export::Settings::from_raw_value).unwrap_or_default();
        let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default().to_string(), prefs.string(COPYRIGHT).unwrap_or_default().to_string());
        let line = export::opening_line(&path, None, &artist, &copyright, &Default::default());
        Prepared { path, settings, export, line, artist, copyright }
    }

    /// Its key: the save panel, then a clash with a file ONI did not write asked about, then the file written.
    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.exporting {
            return;
        }
        let p = self.prepared(cx);
        let name = oni_export::name(&p.path, &p.line.row.name, p.export.format());
        let folder = p.path.parent().map(PathBuf::from).unwrap_or_default();
        let asked = cx.prompt_for_new_path(&folder, Some(&name));
        let ledger = Ledger::in_support(&self.support);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(destination))) = asked.await else { return };
            let plan = oni_export::landing::plan(std::slice::from_ref(&destination), std::slice::from_ref(&p.path), &ledger);
            // The save panel has asked already before an earlier export is replaced; another file keeps its name.
            let (destination, replacing) = match export::clash::notice(&plan) {
                Some(n) if n.replaces => (destination, true),
                Some(n) => {
                    let answers = [tr("Rename"), tr("Cancel")];
                    let Ok(answer) = cx.update(|window, cx| window.prompt(PromptLevel::Warning, &n.title, Some(&n.message), &answers, cx)) else { return };
                    match (answer.await, n.destinations.into_iter().next()) {
                        (Ok(0), Some(renamed)) => (renamed, false),
                        _ => return,
                    }
                }
                None => (destination, false),
            };
            let _ = this.update(cx, |this, cx| this.write_export(p, destination, replacing, cx));
        })
        .detach();
    }

    /// The file written off the interface thread on an engine apart from the canvas's, the bar saying how it ended.
    pub fn write_export(&mut self, p: Prepared, destination: PathBuf, replacing: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.renderer.engine.get().cloned() else { return };
        self.exporting = true;
        self.notice = Some(tr("Exporting…").to_string());
        cx.notify();
        let typed = p.line.typed(&p.artist, &p.copyright, false);
        let job = batch::Job { target: Target { path: p.path, settings: p.settings }, destination, metadata: p.line.row.metadata, typed };
        let (apart, support, export) = (self.apart.clone(), self.support.clone(), p.export);
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::Builder::new()
            .name("export".into())
            .spawn(move || {
                let engine = apart.get_or_init(|| editor.apart().unwrap_or_else(|_| editor.clone())).clone();
                let mut ledger = Ledger::in_support(&support);
                let (end, _) = batch::write_batch(&engine, &[job], &export, &mut ledger, replacing, &AtomicBool::new(false), |_| {});
                let _ = tx.send(end);
            })
            .expect("export thread");
        cx.spawn(async move |this, cx| {
            let Ok(end) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.exporting = false;
                this.notice = Some(match end {
                    batch::End::Failed(_, e) => format!("{}: {e}", tr("Export Failed")),
                    _ => tr("Done").to_string(),
                });
                cx.notify();
            });
        })
        .detach();
    }
}
