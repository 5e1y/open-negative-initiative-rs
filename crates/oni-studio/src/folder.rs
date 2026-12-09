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
        let listed = crate::window::photos(folder);
        if listed.is_empty() {
            self.notice = Some(tr("No Photo Recognised").to_string());
            return cx.notify();
        }
        self.back(cx);
        self.flush(cx);
        self.store.close();
        self.store.forget_measured();
        self.paths = listed;
        self.store.set_archive_paths(self.paths.clone());
        (self.index, self.selected, self.filter) = (0, BTreeSet::from([0]), None);
        (self.prepare, self.roll) = (Default::default(), None);
        self.tiles.clear();
        self.read_folder();
        crate::menus::lay(cx, None);
        cx.notify();
    }

    /// The folder listed and every tile and medal read again, as files another app wrote may have changed.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.flush(cx);
        self.relist();
        self.read_folder();
        cx.notify();
    }

    fn read_folder(&mut self) {
        self.unprepared = crate::preparing::unprepared(&self.paths);
        self.medals = crate::medals::read(&self.paths);
        self.paths.iter().for_each(|p| self.drawer.ask(p));
    }

    /// The Finder opened on the photo open, else the first selected.
    pub fn reveal_selected(&self) {
        if let Some(path) = self.targets().first() {
            oni_app::system::reveal(Path::new(path));
        }
    }
}
