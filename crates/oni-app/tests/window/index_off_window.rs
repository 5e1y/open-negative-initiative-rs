//! The gallery's gestures never wait on the library index: no row written, no row read and no sidecar read again on the
//! interface thread, while every gesture still lands in the index in the order the hand gave it.

use oni_app::fields::Field;
use oni_app::{App, Library, Navigator, PanelState, Store};
use oni_library::index::LibraryIndex;
use oni_settings::Medal;
use slint::platform::Key;
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;
use crate::freshness::{disk, gpu, rig, row_titles};

/// The index's and the rows' waits the interface thread made, by flow.
fn index_waits() -> Vec<oni_settings::waits::Hit> {
    oni_settings::waits::hits().into_iter().filter(|h| h.wait.starts_with("index::") || h.wait.starts_with("library::")).collect()
}

/// `item` of the navigator's menu on the row `title`.
fn menu(rig: &common::Rig, shell: &oni_app::app::Shell, title: &str, item: &str) {
    let n = shell.window.global::<Navigator>();
    let at = row_titles(shell).iter().position(|t| t == title).unwrap_or_else(|| panic!("{title} not among {:?}", row_titles(shell)));
    assert!(n.invoke_row_menu(at as i32));
    let lines = n.get_menu_lines();
    let chosen = (0..lines.row_count()).filter_map(|i| lines.row_data(i)).position(|l| l.text == item).unwrap_or_else(|| panic!("{item} in the menu"));
    n.invoke_menu_chosen(chosen as i32);
    rig.pump();
}

pub(crate) fn the_gallery_s_gestures_wait_on_no_index() {
    let Some(gpu) = gpu("the gallery's gestures") else { return };
    let d = disk("index-off", &["Home/Scans/Roll 3/A.tif", "Home/Scans/Roll 3/B.tif", "Home/Scans/Roll 3/C.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let lib = w.global::<Library>();
    // The check reads the index on a thread of its own, so its reads are not the window's.
    let caches = d.root.join("Caches");
    let row = |p: &str| {
        let (at, p) = (LibraryIndex::default_path(&caches), p.to_owned());
        std::thread::spawn(move || LibraryIndex::open(&at).unwrap().row(&p)).join().unwrap()
    };
    shell.add(&d.root.join("Home/Scans/Roll 3"));
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().photos() == 3);
    let (a, b, c) = (d.path("Home/Scans/Roll 3/A.tif"), d.path("Home/Scans/Roll 3/B.tif"), d.path("Home/Scans/Roll 3/C.tif"));

    // A medal, then C to the ONI Trash, its undo and redo: each lands in the index.
    lib.invoke_tile_clicked(0, false, false);
    rig.key("1");
    rig.landed(&ctl);
    assert_eq!(row(&a).unwrap().label, Medal::Gold);
    lib.invoke_tile_clicked(2, false, false);
    rig.pump();
    let backspace: slint::SharedString = Key::Backspace.into();
    rig.chord(Key::Control, &backspace);
    rig.landed(&ctl);
    assert!(row(&c).unwrap().trashed_at.is_some());
    rig.chord(Key::Control, "z");
    rig.landed(&ctl);
    assert!(row(&c).unwrap().trashed_at.is_none(), "the undo restores the row");
    rig.chord_with(&[Key::Control, Key::Shift], "z");
    rig.landed(&ctl);
    assert!(row(&c).unwrap().trashed_at.is_some(), "the redo marks it again");
    rig.chord(Key::Control, "z");
    rig.landed(&ctl);

    // The editor on A: a film type and an exposure, undone and done again, its row read again off the window.
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    lib.invoke_tile_clicked(0, false, false);
    rig.pump();
    rig.key("\r");
    assert_eq!(ctl.state.borrow().open_path(), Some(a.as_str()));
    rig.until("the frame decoded", Duration::from_secs(60), || ctl.state.borrow().renders() >= 1);
    w.global::<PanelState>().invoke_film_type_picked(1);
    rig.pump();
    w.global::<Store>().invoke_step(Field::Exposure.index(), 2);
    rig.pump();
    rig.chord(Key::Control, "z");
    rig.chord(Key::Control, "z");
    rig.landed(&ctl);
    rig.chord_with(&[Key::Control, Key::Shift], "z");
    rig.landed(&ctl);
    assert_eq!(row(&a).unwrap().label, Medal::Gold, "the open photo's row keeps its medal through its steps");
    ctl.act(oni_app::Act::ToggleMode);
    rig.pump();
    assert!(w.global::<App>().get_gallery());

    // New Roll moves B and C, its undo puts them back: their rows follow.
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    lib.invoke_tile_clicked(1, false, false);
    lib.invoke_tile_clicked(2, true, false);
    rig.pump();
    rig.chord_with(&[Key::Control, Key::Shift], "g");
    rig.roll_confirmed(&ctl, w);
    let roll = oni_library::paths::join(&d.path("Home/Scans/Roll 3"), &oni_library::roll_folder::dated(oni_settings::Date::now()));
    rig.until("the roll read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    assert!(row(&oni_library::paths::join(&roll, "B.tif")).is_some() && row(&b).is_none(), "B's row followed it into the roll");
    rig.chord(Key::Control, "z");
    rig.landed(&ctl);
    rig.until("the folder read again", Duration::from_secs(30), || ctl.state.borrow().read_done() && row(&b).is_some());
    assert!(row(&oni_library::paths::join(&roll, "B.tif")).is_none(), "the undo carries B's row back");

    // The folder made a roll by its marker, then renamed: its rows take the marker, then the new name.
    menu(&rig, &shell, "Roll 3", "Make a Roll");
    rig.landed(&ctl);
    assert_eq!(row(&a).unwrap().marker_body.as_deref(), Some(""), "the marker reaches the rows of its folder");
    menu(&rig, &shell, "Roll 3", "Rename…");
    let at = row_titles(&shell).iter().position(|t| t == "Roll 3").unwrap();
    w.global::<Navigator>().invoke_rename_committed(at as i32, "Roll 4".into());
    rig.landed(&ctl);
    let renamed = d.path("Home/Scans/Roll 4/A.tif");
    rig.until("the renamed folder read", Duration::from_secs(30), || ctl.state.borrow().read_done() && row(&renamed).is_some());
    assert!(row(&a).is_none() && row(&renamed).unwrap().label == Medal::Gold, "A's row followed the rename, its medal kept");

    // WRAPPED's year read, its rows read off the window too.
    ctl.ready_wrapped(oni_library::wrapped::today().0);
    rig.settle();

    let waits = index_waits();
    for line in oni_settings::waits::said() {
        println!("{line}");
    }
    assert!(waits.is_empty(), "the interface thread waited on the index: {waits:?}");
    assert!(Path::new(&renamed).exists());
    // Twin: a row read on the window's own thread is a wait the trap counts.
    let _ = LibraryIndex::open(&LibraryIndex::default_path(&caches)).unwrap().row(&renamed);
    assert!(!index_waits().is_empty(), "twin: the trap sees a read of the index on the interface thread");
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}

/// How long another hand holds the index's write lock: well under the index's `BUSY`, well over a frame.
const HELD: Duration = Duration::from_millis(1000);

/// The index's write lock held on a thread of its own from the call until `HELD` has passed.
fn hold(at: std::path::PathBuf) -> std::thread::JoinHandle<()> {
    let (taken, held) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let index = LibraryIndex::open(&at).unwrap();
        let _held = index.held().unwrap();
        taken.send(()).unwrap();
        std::thread::sleep(HELD);
    });
    held.recv().unwrap();
    holder
}

pub(crate) fn the_window_answers_while_another_holds_the_index() {
    let Some(gpu) = gpu("a held index") else { return };
    let d = disk("index-held", &["Home/Scans/Roll 5/A.tif", "Home/Scans/Roll 5/B.tif"]);
    let rig = rig();
    let shell = d.launch(&gpu);
    let ctl = shell.ctl.clone();
    let at = LibraryIndex::default_path(&d.root.join("Caches"));
    let row = |p: &str| {
        let (at, p) = (at.clone(), p.to_owned());
        std::thread::spawn(move || LibraryIndex::open(&at).unwrap().row(&p)).join().unwrap()
    };
    shell.add(&d.root.join("Home/Scans/Roll 5"));
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().photos() == 2);
    let a = d.path("Home/Scans/Roll 5/A.tif");

    // A medal, then the folder made a roll, each while another hand holds the index: the window answers meanwhile and
    // each lands once the index is let go.
    let gestures: [(&str, Box<dyn Fn()>); 2] = [
        ("a medal", Box::new(|| {
            shell.window.global::<Library>().invoke_tile_clicked(0, false, false);
            rig.key("1");
        })),
        ("Make a Roll", Box::new(|| menu(&rig, &shell, "Roll 5", "Make a Roll"))),
    ];
    for (name, gesture) in gestures {
        let prior = row(&a).unwrap();
        let holder = hold(at.clone());
        let waits = rig.writing.borrow_mut().take();
        let asked = std::time::Instant::now();
        gesture();
        let mut longest = asked.elapsed();
        while asked.elapsed() < HELD / 2 {
            let pumped = std::time::Instant::now();
            rig.pump();
            longest = longest.max(pumped.elapsed());
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("{name}: the window's longest turn while another held the index, {longest:?}");
        assert!(longest < Duration::from_millis(250), "{name}: the window waited on the held index, {longest:?}");
        let still = row(&a).unwrap();
        assert_eq!((still.label, still.marker_body), (prior.label, prior.marker_body), "{name}: nothing lands while the index is held");
        holder.join().unwrap();
        *rig.writing.borrow_mut() = waits;
        rig.landed(&ctl);
    }
    let before_twin = row(&a).unwrap();
    assert!(before_twin.label == Medal::Gold && before_twin.marker_body.is_some(), "both land once the index is let go");

    // Twin: the same write made on the window's own thread waits for the lock to be let go.
    let holder = hold(at.clone());
    let asked = std::time::Instant::now();
    LibraryIndex::open(&at).unwrap().set_label(Medal::Silver, &a).unwrap();
    let waited = asked.elapsed();
    holder.join().unwrap();
    println!("twin: a write on the window's thread waited {waited:?}");
    assert!(waited >= HELD / 2, "twin: a write on the window's thread waits for the held index, {waited:?}");
    drop((ctl, shell));
    let _ = std::fs::remove_dir_all(&d.root);
}
