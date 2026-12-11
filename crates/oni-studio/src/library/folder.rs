//! Open Folder…, Refresh and Show the Selected Photo: the studio shows one folder at
//! a time, another one picked laid in its place, the open photo's edits written first.

use crate::studio::Studio;
use gpui::{Context, PathPromptOptions, Window};
use oni_i18n::tr;
use std::collections::BTreeSet;
use std::path::Path;

impl Studio {
    /// The folder picked in the system's panel, shown in place of this one.
    pub fn ask_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr("Open").to_string().into()) };
        let picked = cx.prompt_for_paths(options);
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(folder) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |this, window, cx| this.open_asked(folder, window, cx));
        })
        .detach();
    }

    /// `folder`'s photos in the gallery, none selected but the first, a folder of rolls surveyed off this thread; refused
    /// while a Prepare or an export runs.
    pub fn open_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() || self.export.running.is_some() {
            return;
        }
        let own = crate::library::folder::photos(folder);
        if !own.is_empty() {
            return self.lay_folder(folder, (own, None), cx);
        }
        let (asked, read) = (folder.to_path_buf(), cx.background_executor().spawn({
            let folder = folder.to_path_buf();
            async move {
                let listed = crate::gallery::bands::listed(&folder);
                let unshown = listed.0.is_empty().then(|| crate::library::tree::unshown(&folder, &oni_library::navigator::Computer::system()));
                (listed, unshown)
            }
        }));
        cx.spawn(async move |this, cx| {
            let (listed, unshown) = read.await;
            let _ = this.update(cx, |this, cx| match unshown {
                Some(said) => {
                    this.notice = Some(said);
                    cx.notify();
                }
                None => this.lay_folder(&asked, listed, cx),
            });
        })
        .detach();
    }

    /// The photos `listed` under `folder` laid in the gallery in place of the ones shown.
    fn lay_folder(&mut self, folder: &Path, (listed, bands): crate::gallery::bands::Listed, cx: &mut Context<Self>) {
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::OPENED_FOLDER, folder.to_string_lossy().into());
        self.back(cx);
        self.flush(cx);
        self.store.close();
        self.store.forget_measured();
        self.paths = listed;
        self.gallery.sides.bands = bands;
        self.projects.showing = None;
        self.store.set_archive_paths(self.paths.clone());
        (self.index, self.selected, self.gallery.filter) = (0, BTreeSet::from([0]), Default::default());
        (self.prepare, self.roll, self.gallery.trash_open) = (Default::default(), None, false);
        self.drop_tiles(cx);
        self.read_folder();
        if self.gallery.sides.bands.is_none() {
            self.resume_draft(cx);
        }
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
        self.unprepared_read();
        self.marks_read();
        self.paths.iter().for_each(|p| self.gallery.drawer.ask(p));
    }

    /// The Finder opened on the photo open, else the first selected.
    pub fn reveal_selected(&self) {
        if let Some(path) = self.targets().first() {
            oni_engine::system::reveal(Path::new(path));
        }
    }
}

/// The roll's photos, by name: its images but hidden ones and an RGB frame's passes, a RAW+JPEG pair as one.
pub fn photos(roll: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(roll)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_file())
        .filter(|p| p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.')))
        .filter(|p| oni_library::library::is_importable(p))
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !crate::prepare::passes::is_pass(p))
        .collect();
    oni_engine::adobe_dng::superseded(&mut out);
    oni_library::folders::paired(&mut out, |jpeg| oni_settings::sidecar::url_for(Path::new(jpeg)).exists());
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_roll_lists_its_images_alone_a_raw_jpeg_pair_as_one() {
        let roll = std::env::temp_dir().join(format!("oni-folder-photos-{}", std::process::id()));
        std::fs::create_dir_all(&roll).unwrap();
        for name in ["A.NEF", "a.JPG", "B.JPG", "notes.txt", ".DS_Store", "C.tif", "C.tif.json", "D.NEF", "D.jpg", "D.jpg.json"] {
            std::fs::write(roll.join(name), b"").unwrap();
        }
        let listed = super::photos(&roll);
        let names: Vec<&str> = listed.iter().map(|p| p.rsplit('/').next().unwrap()).collect();
        let _ = std::fs::remove_dir_all(&roll);
        // A's JPEG stands behind its RAW; D's, edited on its own, stays a photo.
        assert_eq!(names, ["A.NEF", "B.JPG", "C.tif", "D.NEF", "D.jpg"]);
        // Twin: a note, a sidecar and a hidden file are no photos.
        assert!(!names.iter().any(|n| n.ends_with(".txt") || n.ends_with(".json") || n.starts_with('.')));
    }
}
