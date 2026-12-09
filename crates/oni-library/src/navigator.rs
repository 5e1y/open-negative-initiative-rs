//! The navigator's walk of the library, folders only and one level at a time: the library's folders
//! under their heading, the unfolded rows and the picked one. No disk is shown beyond them.

use crate::paths::{self, holds, same};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

mod computer;
mod names;
mod probe;
pub use computer::{Computer, DRIVES, home_folder, is_drive_root};
pub use names::{split_end, trails};

/// The ONI Trash's row in `selected` and `unfolded`: never a folder's path, which starts with `/`.
pub const TRASH_ROW: &str = "oni-trash";

/// The library's heading row in `rows` and `folded`, never a folder's path.
pub const LIBRARY_ROW: &str = "oni-library";

/// Whether a row is the library's heading rather than a folder.
pub fn is_heading(row: &str) -> bool {
    row == LIBRARY_ROW
}

/// A folder's subfolders in the Finder's order, hidden ones and packages out, a link by the folder it
/// leads to; `None` while the disk refuses it (asleep, unmounted, denied), never empty. Reads the disk.
pub fn children(folder: &str) -> Option<Vec<String>> {
    crate::presence::looked(folder);
    let listing = std::fs::read_dir(folder).ok()?;
    let mut out = Vec::new();
    for entry in listing.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // The listing's own type (`d_type`) leaves files out with no look each; folders alone are looked at.
        let Ok(kind) = entry.file_type() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            let shown = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && !crate::roots::is_hidden(&path, &m));
            if shown && !crate::roots::is_package(&path) {
                out.push(paths::join(folder, &name));
            }
        } else if let Some(target) = linked(folder, &path, &kind, &name) {
            out.push(target);
        }
    }
    let mut keyed: Vec<(paths::NameKey, String)> = out.into_iter().map(|p| (paths::NameKey::new(&paths::name(&p)), p)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out: Vec<String> = keyed.into_iter().map(|(_, p)| p).collect();
    out.dedup();
    Some(out)
}

/// Files beside photos that are never an alias, so a folder of sidecars on a share pays no look each.
const SIDE_FILES: &[&str] = &[".json", ".xmp", ".pp3", ".dop", ".on1", ".txt", ".pdf", ".mov", ".mp4"];

/// The folder a symbolic link, a Windows junction or a Finder alias leads to, by its real path;
/// never one holding `folder`, which would list itself inside itself.
fn linked(folder: &str, path: &Path, kind: &std::fs::FileType, name: &str) -> Option<String> {
    let target = if kind.is_symlink() {
        path.to_path_buf()
    } else if kind.is_file() && !crate::library::is_importable(path) && !SIDE_FILES.iter().any(|e| name.to_ascii_lowercase().ends_with(e)) {
        crate::roots::alias_target(path)?
    } else {
        return None;
    };
    let hidden = std::fs::symlink_metadata(path).is_ok_and(|m| crate::roots::is_hidden(path, &m));
    if hidden || !std::fs::metadata(&target).is_ok_and(|m| m.is_dir()) || crate::roots::is_package(&target) {
        return None;
    }
    let real = paths::canonical(&target);
    (!holds(&real, &paths::canonical(Path::new(folder)))).then_some(real)
}

/// `FolderNavigation`: the library's folders, those unfolded and listed. A listing is asked through
/// `wanted` and lands through `listed`, so the disk is read off the interface thread.
#[derive(Debug, Clone, Default)]
pub struct Navigation {
    /// `LIBRARY_ROW` while its folders are folded away under it.
    pub folded: BTreeSet<String>,
    /// The unfolded rows and the ONI Trash's.
    pub unfolded: BTreeSet<String>,
    pub selected: Option<String>,
    pub listings: HashMap<String, Vec<String>>,
    pub renaming: Option<String>,
    /// The home folder and the mounted volumes, which say whether a folder's disk is there.
    pub volumes: Vec<String>,
    listing: HashSet<String>,
    wanted: Vec<String>,
    /// Folders the disk refused, left unlisted rather than empty until `retry` or a click.
    pub refused: BTreeSet<String>,
}

/// What a landed listing asks of the app: never an open, so no listing lands over a newer one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landed {
    Nothing,
    /// The listing was held already, so the rows need no new publish.
    Same,
}

impl Navigation {
    /// The remembered heading and rows in the archive's spelling, which an earlier build kept as the disk listed them.
    pub fn new(folded: BTreeSet<String>, unfolded: BTreeSet<String>, volumes: Vec<String>) -> Navigation {
        let unfolded = unfolded.iter().map(|p| paths::normal(p).into_owned()).collect();
        Navigation { folded, unfolded, volumes, ..Navigation::default() }
    }

    /// What `remember()` writes: the heading folded and the unfolded rows.
    pub fn remembered(&self) -> (Vec<String>, Vec<String>) {
        let list = |set: &BTreeSet<String>| set.iter().cloned().collect();
        (list(&self.folded), list(&self.unfolded))
    }

    /// The row `folder` stands on.
    pub fn row_of(&self, rows: &[String], folder: &str) -> Option<usize> {
        rows.iter().position(|r| r == folder)
    }

    /// The picked row among `rows`.
    pub fn picked_row(&self, rows: &[String]) -> Option<usize> {
        self.row_of(rows, self.selected.as_deref()?)
    }

    /// Row `i` of `rows` picked.
    pub fn pick(&mut self, rows: &[String], i: usize) {
        self.selected = rows.get(i).cloned();
    }

    /// The folders to list, each asked once until it lands.
    pub fn take_wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    /// Lists a folder once, or again when `fresh`.
    pub fn list(&mut self, folder: &str, fresh: bool) {
        let known = self.listings.contains_key(folder) || self.refused.contains(folder);
        if (fresh || !known) && self.listing.insert(folder.to_owned()) {
            self.wanted.push(folder.to_owned());
        }
    }

    /// A listing landed: the rows it lays, whatever was clicked or opened while it was read.
    pub fn listed(&mut self, folder: &str, children: Vec<String>) -> Landed {
        self.listing.remove(folder);
        self.refused.remove(folder);
        let same = self.listings.get(folder) == Some(&children);
        self.listings.insert(folder.to_owned(), children);
        if same { Landed::Same } else { Landed::Nothing }
    }

    /// The disk refused the folder: it stays unlisted with its chevron, and a click reads it again.
    pub fn refused(&mut self, folder: &str) -> Landed {
        self.listing.remove(folder);
        let had = self.listings.remove(folder).is_some();
        if self.refused.insert(folder.to_owned()) || had { Landed::Nothing } else { Landed::Same }
    }

    /// The refused folders read again, once the disk may answer.
    pub fn retry(&mut self) {
        for folder in self.refused.clone() {
            self.list(&folder, true);
        }
    }

    /// The home and the volumes as the disk lists them now, the former returned.
    pub fn set_volumes(&mut self, volumes: Vec<String>) -> Vec<String> {
        std::mem::replace(&mut self.volumes, volumes)
    }

    /// The rows laid flat with their depth, each unfolded row's children under it: the library's heading,
    /// then its folders as `library` lists them unless the heading is folded.
    pub fn rows(&mut self, library: &[String]) -> Vec<(String, usize)> {
        let mut out = vec![(LIBRARY_ROW.to_owned(), 0)];
        if !self.folded.contains(LIBRARY_ROW) {
            self.walk(library, 0, &mut out, &mut Vec::new());
        }
        out
    }

    /// The heading clicked: the library's folders fold away, or come back.
    pub fn toggle_section(&mut self, heading: &str) {
        if !self.folded.remove(heading) {
            self.folded.insert(heading.to_owned());
        }
    }

    /// `chain` holds the rows above: a link back to one of them shows, and never unfolds again.
    fn walk(&mut self, folders: &[String], depth: usize, out: &mut Vec<(String, usize)>, chain: &mut Vec<String>) {
        for path in folders {
            out.push((path.clone(), depth));
            if self.unfolded.contains(path) && !chain.iter().any(|c| same(c, path)) {
                self.list(path, false);
                let children = self.listings.get(path).cloned().unwrap_or_default();
                chain.push(path.clone());
                self.walk(&children, depth + 1, out, chain);
                chain.pop();
            }
        }
    }

    /// The Finder sidebar's click: the row picked and its folder opened at once, whatever it holds;
    /// a double click's second opens nothing more. A refused folder is read again for its chevron.
    pub fn click(&mut self, folder: &str, count: usize) -> Option<String> {
        self.selected = Some(folder.to_owned());
        if self.refused.contains(folder) {
            self.list(folder, true);
        }
        (count == 1).then(|| folder.to_owned())
    }

    /// A row's chevron: the row picked, folded or unfolded.
    pub fn toggle(&mut self, folder: &str) {
        self.selected = Some(folder.to_owned());
        if !self.unfolded.remove(folder) {
            self.unfolded.insert(folder.to_owned());
            self.list(folder, true);
        }
    }

    /// A folder renamed or moved: the pick and the unfolded rows follow it.
    pub fn follow(&mut self, old: &str, new: &str) {
        let moved = |path: &str| paths::moved(path, old, new);
        self.selected = self.selected.as_deref().map(moved);
        self.unfolded = self.unfolded.iter().map(|p| moved(p)).collect();
        self.listings.retain(|key, _| !holds(old, key));
        self.list(&paths::parent(new), true);
    }

    /// A folder made inside another: its parent unfolds, and the new row is picked and named.
    pub fn made(&mut self, folder: &str) {
        let parent = paths::parent(folder);
        self.unfolded.insert(parent.clone());
        // Its row shows at once, so the name typed reaches it before its parent is read again.
        let listed = self.listings.entry(parent.clone()).or_default();
        if !listed.iter().any(|p| p == folder) {
            listed.push(folder.to_owned());
            listed.sort_by_cached_key(|p| paths::NameKey::new(&paths::name(p)));
        }
        self.list(&parent, true);
        self.selected = Some(folder.to_owned());
        self.renaming = Some(folder.to_owned());
    }

    /// The open photo's folder, or one opened from elsewhere: the library open and unfolded down to it
    /// under the library's folder holding it; a folder the library does not hold is picked alone.
    pub fn show(&mut self, folder: &str, library: &[String]) {
        if let Some(top) = library.iter().find(|t| holds(t, folder) || same(t, folder)).cloned() {
            self.folded.remove(LIBRARY_ROW);
            self.unfold(&top, folder);
        }
        self.selected = Some(folder.to_owned());
    }

    /// Every folder from `top` down to the one holding `folder` unfolded.
    fn unfold(&mut self, top: &str, folder: &str) {
        let mut at = paths::parent(folder);
        while !same(&at, top) && holds(top, &at) {
            self.unfolded.insert(at.clone());
            self.list(&at, false);
            let up = paths::parent(&at);
            if up == at {
                break;
            }
            at = up;
        }
        if !same(top, folder) {
            self.unfolded.insert(top.to_owned());
            self.list(top, false);
        }
    }

    /// A folder opened from elsewhere: picked where a row shows it, else shown as `show` lays it.
    pub fn reveal(&mut self, folder: &str, library: &[String]) {
        let rows: Vec<String> = self.rows(library).into_iter().map(|(p, _)| p).collect();
        let shown = self.row_of(&rows, folder).or_else(|| rows.iter().position(|p| !is_heading(p) && same(p, folder)));
        match shown {
            Some(i) => self.pick(&rows, i),
            None => self.show(folder, library),
        }
    }
}

#[cfg(test)]
mod tests;
