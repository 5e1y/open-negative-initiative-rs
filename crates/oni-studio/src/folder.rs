//! Open Folder…, Refresh and Show the Selected Photo, as the app's File menu holds them: the studio shows one folder at
//! a time, another one picked laid in its place, the open photo's edits written first.

use crate::studio::Studio;
use gpui::{Context, PathPromptOptions};
use oni_i18n::tr;
use std::collections::BTreeSet;
use std::path::Path;

impl Studio {
    /// The folder picked in the system's panel, shown in place of this one.
    pub fn ask_folder(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr("Open").to_string().into()) };
        let picked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(folder) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.open_folder(&folder, cx));
        })
        .detach();
    }

    /// `folder`'s photos in the gallery, none selected but the first; refused while a Prepare or an export runs.
    pub fn open_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() || self.exporting.is_some() {
            return;
        }
        let listed = crate::folder::photos(folder);
        if listed.is_empty() {
            let missing = || oni_i18n::tr!("Not found: {path}", path = oni_i18n::named(&folder.to_string_lossy()));
            self.notice = Some(if folder.is_dir() { tr("No Photo Recognised").to_string() } else { missing() });
            return cx.notify();
        }
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::OPENED_FOLDER, folder.to_string_lossy().into());
        self.back(cx);
        self.flush(cx);
        self.store.close();
        self.store.forget_measured();
        self.paths = listed;
        self.projects.showing = None;
        self.store.set_archive_paths(self.paths.clone());
        (self.index, self.selected, self.filter) = (0, BTreeSet::from([0]), Default::default());
        (self.prepare, self.roll, self.trash_open) = (Default::default(), None, false);
        self.drop_tiles(cx);
        self.read_folder();
        self.resume_draft(cx);
        self.ask_tree_tiles();
        self.index_shown(cx);
        self.dng_folder_read(cx);
        cx.notify();
    }

    /// The folder listed and every tile and medal read again, as files another app wrote may have changed.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.flush(cx);
        self.info_stale();
        self.relist();
        self.read_folder();
        cx.notify();
    }

    fn read_folder(&mut self) {
        self.unprepared = crate::preparing::unprepared(&self.paths);
        self.marks_read();
        self.paths.iter().for_each(|p| self.drawer.ask(p));
    }

    /// The Finder opened on the photo open, else the first selected.
    pub fn reveal_selected(&self) {
        if let Some(path) = self.targets().first() {
            oni_engine::system::reveal(Path::new(path));
        }
    }
}

/// The roll's photos, by name: every file but sidecars and hidden ones.
pub fn photos(roll: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(roll)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_file())
        .filter(|p| p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.')))
        .filter(|p| p.extension().is_some_and(|e| !matches!(e.to_ascii_lowercase().to_str(), Some("json" | "log" | "xmp"))))
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !crate::prepare_passes::is_pass(p))
        .collect();
    oni_engine::adobe_dng::superseded(&mut out);
    out.sort();
    out
}
