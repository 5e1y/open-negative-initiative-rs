//! What the picker, a menu and a drop from the Finder open, looked at off the interface thread first: a path gone or
//! denied, another app's library, or a file at the top of a disk opens nothing and says so; a whole disk asks first;
//! a photo dropped opens in the editor once its folder is read, and items of other folders left out are counted.

use crate::app::asking::Ask;
use crate::ds::ask::Role;
use crate::studio::Studio;
use gpui::{Context, DispatchPhase, DragMoveEvent, ExternalPaths, FileDropEvent, IntoElement, MouseUpEvent, Styled, Window, canvas};
use oni_i18n::{named, tr, trn};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{self, Away, Presence};
use std::path::{Path, PathBuf};

/// A photo a drop or a launch names, opened in the editor once its folder's read lays it, the first when none is named;
/// what the drop left out is said once it opened, as an opening says its photo's own state in the notice.
#[derive(Debug, Default)]
pub struct Opening {
    photo: String,
    left: usize,
}

/// What paths handed to the app open, once looked at on the disk.
#[derive(Debug, Clone, PartialEq)]
enum Added {
    /// The folder to open, the photo to open in the editor once it is read, the items handed over that lie outside the
    /// folder, and whether it is a whole disk or the home.
    Open { folder: String, opening: Option<String>, left: usize, wide: bool },
    Refused { path: String, state: Presence },
    /// A file lying at the top of a whole disk or of the home, which is never read for one file.
    Wide { folder: String },
    /// A Photos or Photo Booth library: its photos are its app's to change.
    Package(String),
}

/// The first item's folder, the item itself when a folder, and the first photo among them. Reads the disk.
fn looked(items: &[PathBuf], computer: &Computer) -> Option<Added> {
    let first = items.first()?;
    let spelt = paths::normal(&first.to_string_lossy()).into_owned();
    let folder = match std::fs::metadata(first) {
        Ok(m) if m.is_dir() => paths::canonical(first),
        Ok(_) => {
            let folder = paths::parent(&paths::canonical(first));
            if computer.is_wide(&folder) {
                return Some(Added::Wide { folder });
            }
            folder
        }
        Err(e) => return Some(Added::Refused { state: presence::refused(&spelt, &e, computer), path: spelt }),
    };
    if let Some(package) = oni_library::roots::package_holding(Path::new(&folder)) {
        return Some(Added::Package(paths::normal(&package.to_string_lossy()).into_owned()));
    }
    let inside = |p: &PathBuf| paths::holds(&folder, &paths::canonical(p));
    let opening = items.iter().find(|p| p.is_file() && oni_library::library::is_importable(p) && inside(p)).map(|p| paths::canonical(p));
    let left = items[1..].iter().filter(|p| !inside(p)).count();
    Some(Added::Open { wide: computer.is_wide(&folder), folder, opening, left })
}

impl Studio {
    /// The folder looked at off this thread, then opened, asked about or refused in words.
    pub fn open_asked(&mut self, asked: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_items(vec![asked], window, cx);
    }

    /// Files the Finder carries over the window, kept as they move, as GPUI tells a drop only to the element hovered,
    /// which a sheet's veil or a key pressed last takes from the window.
    pub fn finder_carried(&mut self, moved: &DragMoveEvent<ExternalPaths>, _: &mut Window, cx: &mut Context<Self>) {
        self.gallery.carried = Some(moved.drag(cx).clone());
    }

    /// The window's own drop: the files carried opened where they are let go, whatever covers the window.
    pub fn finder_drops(&self, cx: &Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        let paint = move |_, _, window: &mut Window, _: &mut gpui::App| {
            let up = me.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = up.update(cx, |this, cx| this.gallery.carried.take().map(|carried| this.dropped(&carried, window, cx)));
                }
            });
            let left = me.clone();
            window.on_mouse_event(move |e: &FileDropEvent, _, _, cx| {
                if matches!(e, FileDropEvent::Exited) {
                    let _ = left.update(cx, |this, _| this.gallery.carried = None);
                }
            });
        };
        canvas(|_, _, _| {}, paint).absolute().size_0()
    }

    /// Files dropped from the Finder open as the picker opens them, the gallery coming back for them; under a sheet or
    /// a roll being prepared the drop says why it waits, as it would change what they act on.
    pub fn dropped(&mut self, dropped: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        if dropped.paths().is_empty() {
            return;
        }
        if self.sheet_up() || self.prepare.placing.is_some() || self.prepare.progress.is_some() {
            self.notice.tell(tr("Not Opened"), tr("Go back to the gallery to open these files."));
            return cx.notify();
        }
        self.back(cx);
        self.open_items(dropped.paths().to_vec(), window, cx);
    }

    fn open_items(&mut self, items: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let seen = cx.background_executor().spawn(async move { looked(&items, &Computer::system()) });
        cx.spawn_in(window, async move |this, cx| {
            let Some(seen) = seen.await else { return };
            let _ = this.update(cx, |this, cx| this.looked(seen, cx));
        })
        .detach();
    }

    fn looked(&mut self, seen: Added, cx: &mut Context<Self>) {
        let refused = match seen {
            Added::Open { folder, opening, left, wide: false } => return self.open_added(folder, opening, left, cx),
            Added::Open { folder, opening, left, wide: true } => return self.ask_wide(folder, opening, left, cx),
            Added::Refused { path, state: Presence::Offline(Away::Denied) } => oni_i18n::tr!("Not opened: ONI has no access to {path}", path = named(&path)),
            Added::Refused { path, .. } => oni_i18n::tr!("Not found: {path}", path = named(&path)),
            Added::Wide { folder } => {
                oni_i18n::tr!("Not opened: {folder} is a whole disk or the home folder. Open the folder of scans inside it.", folder = named(&folder))
            }
            Added::Package(package) => oni_i18n::tr!(
                "Not opened: “{name}” is another app's library, which keeps its photos inside. ONI changes nothing in it.",
                name = named(&paths::name(&package))
            ),
        };
        self.notice.tell(tr("Open"), refused);
        cx.notify();
    }

    /// The folder opened, the photo named kept to open once its read lands, the items left out counted.
    fn open_added(&mut self, folder: String, opening: Option<String>, left: usize, cx: &mut Context<Self>) {
        let read = self.gallery.reading;
        self.open_folder(Path::new(&folder), cx);
        match opening.filter(|_| self.gallery.reading != read) {
            Some(photo) => self.gallery.opening = Some(Opening { photo, left }),
            None => self.left_out(left),
        }
    }

    /// The items a drop left out, said unless a notice already says the photo's own state.
    fn left_out(&mut self, left: usize) {
        if left > 0 && !self.notice.is_some() {
            let said = trn("One item from another folder was left out: ONI opens one folder at a time.", "{n} items from other folders were left out: ONI opens one folder at a time.", left as u64);
            self.notice.tell(tr("Open"), said);
        }
    }

    /// The photo a drop named opened in the editor once its folder's read laid it; none named, the first.
    pub(crate) fn open_dropped(&mut self, cx: &mut Context<Self>) {
        let Some(opening) = self.gallery.opening.take() else { return };
        let first = opening.photo.is_empty() && !self.paths.is_empty();
        if let Some(at) = if first { Some(0) } else { self.paths.iter().position(|p| *p == opening.photo) } {
            self.index = at;
            self.select_alone(at, crate::gallery::Moves::NONE);
            self.edit(cx);
        }
        self.left_out(opening.left);
    }

    /// A whole disk or the home, opened once a key says so: every folder on it is read.
    fn ask_wide(&mut self, folder: String, opening: Option<String>, left: usize, cx: &mut Context<Self>) {
        let title = oni_i18n::tr!("Show Every Photo on “{name}”?", name = named(&self.gallery.computer.name(&folder)));
        let message = tr("ONI reads every folder on it, which takes long on a full disk. A folder of scans inside it opens at once: pick one under it.");
        let asked = Ask::confirm(title, message, tr("Show Every Photo"), Role::Confirm);
        self.ask(asked, move |this, at, cx| if at == Some(0) { this.open_added(folder.clone(), opening.clone(), left, cx) }, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig(label: &str, files: &[&str]) -> (PathBuf, Computer) {
        let root = std::env::temp_dir().join(format!("oni-studio-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in files {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), b"a").unwrap();
        }
        let root = PathBuf::from(paths::canonical(&root));
        let computer = Computer { home: paths::canonical(&root.join("Home")), volumes: paths::canonical(&root.join("Volumes")) };
        (root, computer)
    }

    #[test]
    fn a_path_handed_over_opens_its_folder_or_nothing() {
        let (root, computer) = rig("adding", &["Home/Scans/A.tif", "Home/loose.tif", "Volumes/T7/top.tif"]);
        let p = |rel: &str| paths::canonical(&root.join(rel));
        let scans = Added::Open { folder: p("Home/Scans"), opening: Some(p("Home/Scans/A.tif")), left: 0, wide: false };
        assert_eq!(looked(&[root.join("Home/Scans/A.tif")], &computer), Some(scans), "a photo opens its folder, then itself");
        assert_eq!(looked(&[root.join("Home/Scans")], &computer), Some(Added::Open { folder: p("Home/Scans"), opening: None, left: 0, wide: false }));
        // A path mistyped: nothing, never the home it would have climbed to.
        let typo = paths::normal(&root.join("Home/Scnas").to_string_lossy()).into_owned();
        assert_eq!(looked(&[root.join("Home/Scnas")], &computer), Some(Added::Refused { path: typo, state: Presence::Missing }));
        // A file at the top of the home or of a volume never opens the whole of it.
        assert_eq!(looked(&[root.join("Home/loose.tif")], &computer), Some(Added::Wide { folder: p("Home") }));
        assert_eq!(looked(&[root.join("Volumes/T7/top.tif")], &computer), Some(Added::Wide { folder: p("Volumes/T7") }));
        // On a volume away: offline, and nothing opens either.
        let away = paths::normal(&root.join("Volumes/T8/Roll").to_string_lossy()).into_owned();
        assert_eq!(looked(&[root.join("Volumes/T8/Roll")], &computer), Some(Added::Refused { path: away, state: Presence::Offline(Away::Disconnected) }));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_drop_from_two_folders_counts_what_it_leaves_and_a_whole_disk_is_marked() {
        let (root, computer) = rig("dropping", &["Home/A/1.tif", "Home/A/2.tif", "Home/B/3.tif", "Volumes/T7/Roll/4.tif", "Home/P.photoslibrary/o/1.jpg"]);
        let left = |items: &[&str]| match looked(&items.iter().map(|i| root.join(i)).collect::<Vec<_>>(), &computer) {
            Some(Added::Open { left, .. }) => left,
            other => panic!("{other:?}"),
        };
        assert_eq!(left(&["Home/A/1.tif", "Home/B/3.tif", "Home/B"]), 2, "B's photo and B itself are left out");
        assert_eq!(left(&["Home/A/1.tif", "Home/A/2.tif"]), 0, "twin: one folder's files leave nothing out");
        let wide = |item: &str| matches!(looked(&[root.join(item)], &computer), Some(Added::Open { wide: true, .. }));
        assert!(wide("Home") && wide("Volumes/T7"), "the home and a disk dropped whole ask first");
        assert!(!wide("Volumes/T7/Roll"), "twin: a folder on the disk opens as it is");
        let package = Some(Added::Package(paths::canonical(&root.join("Home/P.photoslibrary"))));
        assert_eq!(looked(&[root.join("Home/P.photoslibrary/o/1.jpg")], &computer), package, "a photo inside another app's library opens nothing");
        let _ = std::fs::remove_dir_all(&root);
    }
}
