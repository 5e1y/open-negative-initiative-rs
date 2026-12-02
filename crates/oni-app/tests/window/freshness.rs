//! What another app changes shows by itself: a photo dropped in the opened folder, a disk back, the
//! window's return, and Refresh saying what moved. Every wait has a deadline, never a fixed sleep.

use oni_app::app::{Options, Shell};
use oni_app::{Navigator, Told};
use oni_core::{Archive, EditorStore};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::Presence;
use oni_library::watching::{Pace, Watch};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::common;

pub(crate) struct Disk {
    pub(crate) root: PathBuf,
    pub(crate) computer: Computer,
}

/// A home and a volumes folder in the check's own scratch, `files` made under it.
pub(crate) fn disk(label: &str, files: &[&str]) -> Disk {
    let root = std::env::temp_dir().join(format!("oni-app-fresh-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for file in files {
        common::plain_tiff(&root.join(file), 48, 32, 0.5);
    }
    std::fs::create_dir_all(root.join("Home")).unwrap();
    std::fs::create_dir_all(root.join("Volumes")).unwrap();
    let root = PathBuf::from(paths::canonical(&root));
    let computer = Computer { home: paths::canonical(&root.join("Home")), volumes: paths::canonical(&root.join("Volumes")) };
    Disk { root, computer }
}

impl Disk {
    pub(crate) fn launch(&self, gpu: &oni_app::render::Device) -> Shell {
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let options = Options {
            support: self.root.join("Support"),
            caches: self.root.join("Caches"),
            picker: Box::new(|| None),
            computer: self.computer.clone(),
            ..Options::default()
        };
        let shell = Shell::new(store, oni_app::render::Engine::shared(gpu), options).unwrap();
        shell.window.show().unwrap();
        shell
    }

    pub(crate) fn path(&self, rel: &str) -> String {
        paths::normal(&self.root.join(rel).to_string_lossy()).into_owned()
    }

    /// A photo written beside the folder, then moved in whole, as the Finder drops one.
    fn drop_in(&self, rel: &str) {
        let staged = self.root.join(format!("staged-{}", paths::name(rel)));
        common::plain_tiff(&staged, 48, 32, 0.4);
        std::fs::rename(staged, self.root.join(rel)).unwrap();
    }
}

pub(crate) fn rig() -> common::Rig {
    let rig = common::rig();
    rig.window.set_size(slint::PhysicalSize::new(1280, 800));
    rig
}

pub(crate) fn gpu(what: &str) -> Option<oni_app::render::Device> {
    oni_app::render::Device::open().map_err(|e| eprintln!("{e}: {what} is not exercised")).ok()
}

pub(crate) fn names(shell: &Shell) -> Vec<String> {
    let mut out: Vec<String> = shell.ctl.state.borrow().order().iter().map(|p| paths::name(p)).collect();
    out.sort();
    out
}

pub(crate) fn told(shell: &Shell) -> String {
    let t = shell.window.global::<Told>();
    if t.get_shown() { t.get_message().to_string() } else { String::new() }
}

pub(crate) fn opened(rig: &common::Rig, shell: &Shell, folder: &str, photos: usize) {
    shell.open_folder(Path::new(folder));
    let s = &shell.ctl.state;
    rig.until("the folder read", Duration::from_secs(30), || s.borrow().read_done() && s.borrow().photos() == photos);
}

/// A watch of the check's own on `folder`, told when the disk has spoken of it: the app's own watch,
/// were it on that folder, would have heard by then.
fn witness(computer: &Computer, folder: &str) -> (Watch, Arc<AtomicUsize>) {
    let heard = Arc::new(AtomicUsize::new(0));
    let into = heard.clone();
    let watch = Watch::start(computer.clone(), Pace::APP, move |_| {
        into.fetch_add(1, Ordering::Relaxed);
    });
    watch.set(vec![folder.to_owned()], Vec::new());
    (watch, heard)
}

/// The navigator's `title` unfolded by its chevron, until `child` shows under it: its folders are then
/// watched a level down.
fn unfold(rig: &common::Rig, shell: &Shell, title: &str, child: &str) {
    let at = row_titles(shell).iter().position(|t| t == title).expect("the row");
    shell.window.global::<Navigator>().invoke_row_folded(at as i32);
    rig.until("the folder unfolded", Duration::from_secs(30), || row_titles(shell).iter().any(|t| t == child));
}

/// A folder made in Scans, until the app's watch lists it and the read it asked lands: the watch has
/// then told every change made before it, Windows' polling included, which looks every 2 s.
fn told_after(rig: &common::Rig, d: &Disk, shell: &Shell, rel: &str) {
    std::fs::create_dir_all(d.root.join(rel)).unwrap();
    let name = paths::name(rel);
    rig.until("the watch told", Duration::from_secs(30), || row_titles(shell).iter().any(|t| *t == name) && shell.ctl.state.borrow().read_done());
}

pub(crate) fn a_file_dropped_in_the_opened_folder_appears() {
    let Some(gpu) = gpu("the watch") else { return };
    let d = disk("drop", &["Home/Scans/Roll 8/A.tif", "Home/Scans/Roll 8/B.tif", "Home/Scans/Other/C.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    opened(&rig, &shell, &d.path("Home/Scans/Roll 8"), 2);
    unfold(&rig, &shell, "Home", "Scans");
    unfold(&rig, &shell, "Scans", "Other");

    // Dropped by another app: it shows with no command, as does one taken away.
    // Dropped again until the watch, started with the folder's read, is live.
    let n = std::cell::Cell::new(0);
    rig.until("a photo dropped shows", Duration::from_secs(30), || {
        if names(&shell).len() < 3 && n.get() % 50 == 0 {
            d.drop_in(&format!("Home/Scans/Roll 8/D{}.tif", n.get() / 50));
        }
        n.set(n.get() + 1);
        names(&shell).len() >= 3 && ctl.state.borrow().read_done()
    });
    rig.settle();
    let reads = ctl.state.borrow().reads();
    std::fs::remove_file(d.root.join("Home/Scans/Roll 8/A.tif")).unwrap();
    let read = || ctl.state.borrow().reads() > reads && ctl.state.borrow().read_done();
    rig.until("a photo taken away leaves", Duration::from_secs(30), || read() && !names(&shell).contains(&"A.tif".to_string()));
    told_after(&rig, &d, &shell, "Home/Scans/Told 1");

    // Twin: a photo dropped in a folder not opened reads nothing, once the app's watch has told it.
    let reads = ctl.state.borrow().reads();
    d.drop_in("Home/Scans/Other/E.tif");
    told_after(&rig, &d, &shell, "Home/Scans/Told 2");
    assert_eq!(ctl.state.borrow().reads(), reads, "a folder not opened is not read");
    assert!(!names(&shell).iter().any(|n| n.starts_with('E')));
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn a_disk_back_reopens_the_opened_folder() {
    let Some(gpu) = gpu("a disk back") else { return };
    let d = disk("back", &["Volumes/T7/Scans/A.tif", "Volumes/T7/Scans/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    // The volumes' reader alone: the watch would also see the disk go.
    ctl.set_watching(false);
    let scans = d.path("Volumes/T7/Scans");
    opened(&rig, &shell, &scans, 2);
    let state = || ctl.state.borrow().opened_presence();

    // Unplugged in the session, a photo added elsewhere meanwhile, then plugged back in.
    std::fs::rename(d.root.join("Volumes/T7"), d.root.join("T7 away")).unwrap();
    rig.until("the disk gone", Duration::from_secs(20), || !state().is_present());
    let reads = ctl.state.borrow().reads();
    common::plain_tiff(&d.root.join("T7 away/Scans/C.tif"), 48, 32, 0.4);
    std::fs::rename(d.root.join("T7 away"), d.root.join("Volumes/T7")).unwrap();
    rig.until("Scans read again", Duration::from_secs(30), || state() == Presence::Present && ctl.state.borrow().read_done() && names(&shell).len() == 3);
    assert_eq!(names(&shell), ["A.tif", "B.tif", "C.tif"]);
    assert_eq!(ctl.state.borrow().reads(), reads + 1, "read again once on its return");

    // Twin: another disk arriving reads the opened folder never.
    std::fs::create_dir_all(d.root.join("Volumes/T8")).unwrap();
    let n = shell.window.global::<Navigator>();
    let titles = || (0..n.get_rows().row_count()).filter_map(|i| n.get_rows().row_data(i)).map(|r| r.title.to_string()).collect::<Vec<_>>();
    rig.until("T8 mounted", Duration::from_secs(20), || titles().contains(&"T8".to_string()));
    rig.settle();
    assert_eq!(ctl.state.borrow().reads(), reads + 1, "a folder never gone is not read again");
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn a_watch_comes_back_with_its_disk() {
    let Some(gpu) = gpu("a watch back") else { return };
    let d = disk("rewatch", &["Volumes/T7/Scans/A.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    let scans = d.path("Volumes/T7/Scans");
    opened(&rig, &shell, &scans, 1);
    let state = || ctl.state.borrow().opened_presence();
    std::fs::rename(d.root.join("Volumes/T7"), d.root.join("T7 away")).unwrap();
    rig.until("the disk gone", Duration::from_secs(20), || !state().is_present());
    std::fs::rename(d.root.join("T7 away"), d.root.join("Volumes/T7")).unwrap();
    rig.until("the disk back", Duration::from_secs(30), || state() == Presence::Present && ctl.state.borrow().read_done());

    // Watched again once back: a photo dropped there shows with no command.
    let n = std::cell::Cell::new(0);
    rig.until("a photo dropped on the disk back shows", Duration::from_secs(30), || {
        if n.get() % 50 == 0 && names(&shell).len() < 2 {
            d.drop_in(&format!("Volumes/T7/Scans/B{}.tif", n.get() / 50));
        }
        n.set(n.get() + 1);
        names(&shell).len() >= 2
    });
    // Twin: with no watch, the same drop waits for a command.
    ctl.set_watching(false);
    rig.until("the read landed", Duration::from_secs(30), || ctl.state.borrow().read_done());
    let held = names(&shell).len();
    let (_witness, heard) = witness(&d.computer, &scans);
    let k = std::cell::Cell::new(0);
    rig.until("the witness heard", Duration::from_secs(30), || {
        if heard.load(Ordering::Relaxed) == 0 && k.get() % 50 == 0 {
            d.drop_in(&format!("Volumes/T7/Scans/C{}.tif", k.get() / 50));
        }
        k.set(k.get() + 1);
        heard.load(Ordering::Relaxed) > 0
    });
    rig.settle();
    assert_eq!(names(&shell).len(), held, "unwatched, nothing shows by itself");
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn focus_rereads_the_opened_folder() {
    let Some(gpu) = gpu("the window's return") else { return };
    let d = disk("focus", &["Home/Scans/Roll 8/A.tif", "Home/Scans/Roll 8/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    // The return alone, as on a network disk whose changes no event tells.
    ctl.set_watching(false);
    opened(&rig, &shell, &d.path("Home/Scans/Roll 8"), 2);

    // Nothing moved behind the window: its return reads nothing again.
    let away_and_back = || {
        ctl.focus_changed(false);
        rig.until("the listing kept", Duration::from_secs(10), || ctl.state.borrow().listing_kept());
    };
    away_and_back();
    let (reads, returns) = (ctl.state.borrow().reads(), ctl.state.borrow().returns());
    ctl.focus_changed(true);
    rig.until("the return looked", Duration::from_secs(10), || ctl.state.borrow().returns() == returns + 1);
    rig.settle();
    assert_eq!(ctl.state.borrow().reads(), reads, "twin: nothing moved, nothing read");

    // A photo dropped while the window was behind shows on its return.
    away_and_back();
    d.drop_in("Home/Scans/Roll 8/C.tif");
    ctl.focus_changed(true);
    rig.until("C shows", Duration::from_secs(30), || names(&shell).len() == 3 && ctl.state.borrow().read_done());
    assert_eq!(ctl.state.borrow().reads(), reads + 1);
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn refresh_says_what_changed() {
    let Some(gpu) = gpu("Refresh") else { return };
    let d = disk("refresh", &["Home/Scans/Roll 8/A.tif", "Home/Scans/Roll 8/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    ctl.set_watching(false);
    opened(&rig, &shell, &d.path("Home/Scans/Roll 8"), 2);
    let menus = shell.window.global::<oni_app::Menus>();
    assert!(menus.get_live().refresh);

    // Twin: nothing moved says so.
    ctl.act(oni_app::Act::Refresh);
    rig.until("Refresh said", Duration::from_secs(30), || !told(&shell).is_empty());
    assert_eq!(told(&shell), "Nothing changed.");
    assert_eq!(shell.window.global::<Told>().get_title(), "Refresh");
    shell.window.global::<Told>().invoke_closed();

    // Two photos added and one taken away, said in counts.
    d.drop_in("Home/Scans/Roll 8/C.tif");
    d.drop_in("Home/Scans/Roll 8/D.tif");
    std::fs::remove_file(d.root.join("Home/Scans/Roll 8/A.tif")).unwrap();
    ctl.act(oni_app::Act::Refresh);
    rig.until("Refresh said again", Duration::from_secs(30), || !told(&shell).is_empty());
    assert_eq!(told(&shell), "2 photos added. 1 photo no longer in the folder.");
    assert_eq!(names(&shell), ["B.tif", "C.tif", "D.tif"]);
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn two_refreshes_at_once_land_only_the_latest_read() {
    let Some(gpu) = gpu("two reads at once") else { return };
    let d = disk("twice", &["Home/Scans/Roll 8/A.tif", "Home/Scans/Roll 8/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    ctl.set_watching(false);
    opened(&rig, &shell, &d.path("Home/Scans/Roll 8"), 2);
    rig.settle();
    let counts = || (ctl.state.borrow().reads(), ctl.state.borrow().reads_whole());
    let landed = |(reads, _): (usize, usize), more: usize| {
        rig.until("the reads landed", Duration::from_secs(30), || counts().0 == reads + more && ctl.state.borrow().read_done());
        rig.settle();
    };

    // Twin first: two Refreshes one after the other land whole twice.
    let before = counts();
    ctl.act(oni_app::Act::Refresh);
    landed(before, 1);
    ctl.act(oni_app::Act::Refresh);
    landed(before, 2);
    assert_eq!(counts().1, before.1 + 2, "each read alone lands whole");

    // Two asked before either lands: the first is superseded, only the latest lands.
    let before = counts();
    ctl.act(oni_app::Act::Refresh);
    ctl.act(oni_app::Act::Refresh);
    landed(before, 2);
    assert_eq!(counts().1, before.1 + 1, "an older read running beside a newer one never lands");
    assert_eq!(names(&shell), ["A.tif", "B.tif"]);
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

pub(crate) fn row_titles(shell: &Shell) -> Vec<String> {
    let rows = shell.window.global::<Navigator>().get_rows();
    (0..rows.row_count()).filter_map(|i| rows.row_data(i)).map(|r| r.title.to_string()).collect()
}
