//! Open Folder…, Refresh and Show the Selected Photo: the studio shows one folder at a time, another one picked laid
//! in its place as it is read (`gallery::reading`), the open photo's edits written first.

use crate::studio::Studio;
use gpui::{Context, PathPromptOptions, Window};
use oni_i18n::{tr, trn};
use std::collections::HashSet;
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

    /// Refresh: every listing of the library listed again and the watches made anew, then the folder shown read again
    /// off this thread, what moved said once it lands; under the ONI Trash or a project, their photos listed again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.flush(cx);
        self.info_stale();
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            let listed: Vec<String> = nav.model.listings.keys().cloned().collect();
            listed.iter().for_each(|f| nav.model.list(f, true));
            nav.model.retry();
        }
        self.rewatch_anew();
        if self.folder_shown().is_some() {
            self.gallery.fresh.refreshing = Some(self.paths.iter().cloned().collect());
            self.read_shown_again(cx);
        } else {
            self.relist();
            self.paths.iter().for_each(|p| self.gallery.drawer.ask(p));
            self.read_marks(false, cx);
            self.notice.tell(tr("Refresh"), tr("The folders were read again."));
        }
        cx.notify();
    }

    /// Refresh's answer once the folder shown was read again: what moved against the photos shown as it was asked.
    pub(crate) fn refresh_said(&mut self) {
        let Some(before) = self.gallery.fresh.refreshing.take() else { return };
        let away = self.paths.iter().filter(|p| self.gallery.away.get(*p).is_some_and(|s| !s.is_present())).count();
        self.notice.tell(tr("Refresh"), refreshed(&before, &self.paths, away));
    }

    /// The photo Show the Selected Photo finds: the first selected in the order shown, else with none picked the one the
    /// editor showed last, while the gallery shows it.
    pub fn selected_shown(&self) -> Option<usize> {
        let shown = self.shown();
        let opened = || self.gallery.opened.as_ref().and_then(|o| shown.iter().copied().find(|&i| self.paths.get(i) == Some(o)));
        shown.iter().copied().find(|i| self.selected.contains(i)).or_else(opened)
    }

    /// The gallery scrolled to the photo `selected_shown` finds, as it is laid next.
    pub fn show_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(i) = self.selected_shown() {
            self.gallery.aim = Some(i);
            cx.notify();
        }
    }
}

/// What a read changed against the photos shown before it: those added, those gone, then those out of reach.
pub fn refreshed(before: &HashSet<String>, now: &[String], away: usize) -> String {
    let added = now.iter().filter(|p| !before.contains(*p)).count() as u64;
    let kept: HashSet<&String> = now.iter().collect();
    let gone = before.iter().filter(|p| !kept.contains(p)).count() as u64;
    let mut said: Vec<String> = Vec::new();
    if added > 0 {
        said.push(trn("{n} photo added.", "{n} photos added.", added).to_string());
    }
    if gone > 0 {
        said.push(trn("{n} photo no longer in the folder.", "{n} photos no longer in the folder.", gone).to_string());
    }
    if said.is_empty() {
        said.push(tr("Nothing changed.").to_string());
    }
    if away > 0 {
        said.push(trn("{n} photo cannot be found.", "{n} photos cannot be found.", away as u64).to_string());
    }
    said.join(" ")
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
    fn refresh_says_what_moved_and_nothing_when_nothing_did() {
        let before: super::HashSet<String> = ["A", "B", "C"].map(String::from).into();
        let now = ["A", "B", "D", "E"].map(String::from);
        assert_eq!(oni_i18n::spoken(&super::refreshed(&before, &now, 0)), "2 photos added. 1 photo no longer in the folder.");
        let same = ["A", "B", "C"].map(String::from);
        assert_eq!(oni_i18n::spoken(&super::refreshed(&before, &same, 0)), "Nothing changed.", "twin: the same photos say nothing moved");
        assert_eq!(oni_i18n::spoken(&super::refreshed(&before, &same, 2)), "Nothing changed. 2 photos cannot be found.");
    }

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
