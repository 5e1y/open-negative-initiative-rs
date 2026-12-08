//! The navigator on the headless window over a disk of its own: the library's folders under their heading,
//! clicks, the folder menu on folders made for the check, the photo's folder revealed, a relaunch.

use oni_app::app::{Options, Shell};
use oni_app::preferences::Preferences;
use oni_app::{App, Confirm, FolderLine, Navigator, Told};
use oni_core::{Archive, EditorStore};
use oni_library::navigator::Computer;
use oni_library::paths::{self, canonical};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::common;

fn lines(w: &oni_app::MainWindow) -> Vec<FolderLine> {
    let rows = w.global::<Navigator>().get_rows();
    (0..rows.row_count()).filter_map(|i| rows.row_data(i)).collect()
}

fn titles(w: &oni_app::MainWindow) -> Vec<String> {
    lines(w).iter().map(|l| l.title.to_string()).collect()
}

fn at(w: &oni_app::MainWindow, title: &str) -> usize {
    titles(w).iter().position(|t| t == title).unwrap_or_else(|| panic!("{title} is not among {:?}", titles(w)))
}

/// The library's own folders, the rows at its heading's depth.
fn listed(w: &oni_app::MainWindow) -> Vec<String> {
    lines(w).iter().skip(1).filter(|l| l.depth == 0).map(|l| l.title.to_string()).collect()
}

/// The rows picked.
fn picked(w: &oni_app::MainWindow) -> Vec<usize> {
    lines(w).iter().enumerate().filter(|(_, l)| l.picked).map(|(i, _)| i).collect()
}

fn row(w: &oni_app::MainWindow, title: &str) -> FolderLine {
    lines(w)[at(w, title)].clone()
}

fn click(rig: &common::Rig, w: &oni_app::MainWindow, title: &str) {
    w.global::<Navigator>().invoke_row_clicked(at(w, title) as i32);
    rig.pump();
}

/// Lets the double-click interval pass, so the next click is a first one.
fn rest(rig: &common::Rig) {
    let start = Instant::now();
    while start.elapsed() < oni_app::system::double_click() + Duration::from_millis(50) {
        rig.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn menu(w: &oni_app::MainWindow, title: &str) -> Vec<(String, bool, bool)> {
    let n = w.global::<Navigator>();
    assert!(n.invoke_row_menu(at(w, title) as i32));
    let m = n.get_menu_lines();
    assert!(common::glyphed(m.iter()), "every line of {title}'s menu wears its glyph");
    (0..m.row_count()).filter_map(|i| m.row_data(i)).map(|l| (l.text.to_string(), l.enabled, l.rule)).collect()
}

fn choose(rig: &common::Rig, w: &oni_app::MainWindow, title: &str, item: &str) {
    let i = menu(w, title).iter().position(|(t, _, _)| t == item).unwrap_or_else(|| panic!("{item} is not in {title}'s menu"));
    w.global::<Navigator>().invoke_menu_chosen(i as i32);
    rig.pump();
}

pub(crate) fn the_navigator_lists_its_library_and_the_next_launch_finds_it_where_it_was_left() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the navigator is not exercised"),
    };
    let made = std::env::temp_dir().join(format!("oni-app-navigator-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&made);
    std::fs::create_dir_all(&made).unwrap();
    let root = PathBuf::from(canonical(&made));
    let (home, volumes, support, caches) = (root.join("Home"), root.join("Volumes"), root.join("Support"), root.join("Caches"));
    common::linear_tiff(&home.join("Scans/Roll 1/A.tif"), 64, 48, 1.0);
    common::linear_tiff(&home.join("Scans/Roll 2/B.tif"), 64, 48, 0.6);
    common::linear_tiff(&volumes.join("T7/Film/C.tif"), 64, 48, 0.8);
    for empty in ["Scans/Empty", "Other", "Old"] {
        std::fs::create_dir_all(home.join(empty)).unwrap();
    }
    let p = |path: &Path| oni_library::paths::normal(&path.to_string_lossy()).into_owned();
    // The folder picker answers Old.
    let old = home.join("Old");
    let computer = Computer { home: p(&home), volumes: p(&volumes) };
    let library = || oni_library::places::Places::load(&support).map(|l| l.paths()).unwrap_or_default();

    let rig = common::rig();
    rig.window.set_size(slint::PhysicalSize::new(1280, 800));
    let launch = || {
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let options = Options {
            support: support.clone(),
            caches: caches.clone(),
            picker: {
                let old = old.clone();
                Box::new(move || Some(old.clone()))
            },
            computer: computer.clone(),
            ..Options::default()
        };
        let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
        shell.window.show().unwrap();
        shell
    };
    let shell = launch();
    let w = &shell.window;
    let ctl = shell.ctl.clone();
    let n = w.global::<Navigator>();
    let opened = || ctl.state.borrow().opened().map(str::to_owned);

    // An empty library shows its heading alone: no disk is shown as it is.
    rig.until("the library's heading", Duration::from_secs(10), || titles(w) == ["Library"]);
    rig.settle();
    assert_eq!(titles(w), ["Library"], "twin: the home and the volumes stay out of it");
    // Add Folder… lists the folder picked and opens it.
    ctl.act(oni_app::Act::AddFolder);
    rig.until("Old opened", Duration::from_secs(30), || ctl.state.borrow().read_done() && opened().is_some());
    assert_eq!(opened().as_deref(), Some(p(&old).as_str()));
    rig.settle();
    assert_eq!(titles(w), ["Library", "Old"]);
    assert_eq!((row(w, "Library").kind, row(w, "Old").kind), (3, 2));
    assert!(row(w, "Old").picked);
    assert_eq!(library(), [p(&old)]);
    // The heading folds the library; twin: clicked again, its rows come back.
    click(&rig, w, "Library");
    assert_eq!((titles(w), row(w, "Library").unfolded), (vec!["Library".to_string()], false));
    click(&rig, w, "Library");
    assert_eq!(titles(w), ["Library", "Old"]);
    // Opened, a folder joins the library, listed by name.
    shell.add(&home.join("Scans"));
    rig.until("Scans opened", Duration::from_secs(30), || ctl.state.borrow().read_done() && opened().as_deref() == Some(p(&home.join("Scans")).as_str()));
    rig.until("Scans listed", Duration::from_secs(10), || listed(w) == ["Old", "Scans"]);
    assert!(!row(w, "Scans").unfolded && row(w, "Scans").opened && row(w, "Scans").picked, "an opening folds nothing");
    assert_eq!(library(), [p(&old), p(&home.join("Scans"))]);
    // The chevron alone unfolds it, and opens nothing.
    n.invoke_row_folded(at(w, "Scans") as i32);
    rig.until("Scans' folders", Duration::from_secs(10), || titles(w).contains(&"Roll 1".to_string()));
    let first = at(w, "Scans");
    assert_eq!(lines(w).iter().map(|l| (l.title.to_string(), l.depth)).collect::<Vec<_>>()[first..first + 4], [
        ("Scans".to_string(), 0),
        ("Empty".to_string(), 1),
        ("Roll 1".to_string(), 1),
        ("Roll 2".to_string(), 1)
    ]);
    assert_eq!(opened().as_deref(), Some(p(&home.join("Scans")).as_str()), "twin: the chevron opens nothing");
    // A folder holding none opens on the first click.
    rig.until("Empty listed bare", Duration::from_secs(10), || !row(w, "Empty").chevron && !row(w, "Roll 1").chevron);
    rest(&rig);
    click(&rig, w, "Empty");
    rig.until("Empty opened", Duration::from_secs(30), || opened().as_deref() == Some(p(&home.join("Scans/Empty")).as_str()));
    assert!(row(w, "Empty").picked && !row(w, "Scans").picked);
    assert_eq!(listed(w), ["Old", "Scans"], "a folder opened from its row is never listed twice");
    // A double click opens it as its first click does, and folds nothing.
    rest(&rig);
    click(&rig, w, "Scans");
    click(&rig, w, "Scans");
    rig.until("Scans opened again", Duration::from_secs(30), || opened().as_deref() == Some(p(&home.join("Scans")).as_str()));
    assert!(titles(w).contains(&"Roll 1".to_string()) && row(w, "Scans").opened);
    n.invoke_row_folded(at(w, "Scans") as i32);
    rig.pump();
    assert!(!titles(w).contains(&"Roll 1".to_string()), "the chevron folds it again");

    // Remove from Library takes a folder off the list, its files untouched, and the notice's Undo brings it back.
    choose(&rig, w, "Old", "Remove from Library");
    assert_eq!((listed(w), library()), (vec!["Scans".to_string()], vec![p(&home.join("Scans"))]));
    assert!(old.is_dir(), "no file touched");
    let told = w.global::<Told>();
    assert!(told.get_shown() && told.get_title() == "Removed from the Library" && told.get_action() == "Undo");
    assert_eq!(told.get_message().as_str(), "“Old” is no longer in the library. No file was touched.");
    told.invoke_acted();
    rig.pump();
    assert_eq!(listed(w), ["Old", "Scans"], "Undo lists it again");
    choose(&rig, w, "Old", "Remove from Library");
    told.invoke_closed();
    assert_eq!(listed(w), ["Scans"], "twin: closed without Undo, it stays out");

    // A whole disk asks before it is read; twin: cancelled, it is not listed.
    let confirm = w.global::<Confirm>();
    shell.add(&volumes.join("T7"));
    rig.until("the ask", Duration::from_secs(10), || confirm.get_shown());
    assert_eq!(confirm.get_title().as_str(), "Show Every Photo on “T7”?");
    confirm.invoke_answered(false);
    rig.pump();
    assert_eq!(listed(w), ["Scans"], "twin: the ask cancelled, nothing is listed");
    shell.add(&volumes.join("T7"));
    rig.until("the ask again", Duration::from_secs(10), || confirm.get_shown());
    confirm.invoke_answered(true);
    rig.until("T7 opened", Duration::from_secs(30), || ctl.state.borrow().read_done() && opened().as_deref() == Some(p(&volumes.join("T7")).as_str()));
    rig.until("T7 listed", Duration::from_secs(10), || listed(w) == ["Scans", "T7"]);
    // A folder inside one listed opens there, unfolded under it, never listed twice.
    shell.add(&volumes.join("T7/Film"));
    rig.until("Film opened", Duration::from_secs(30), || ctl.state.borrow().read_done() && opened().as_deref() == Some(p(&volumes.join("T7/Film")).as_str()));
    rig.until("Film shown", Duration::from_secs(10), || titles(w).contains(&"Film".to_string()));
    assert_eq!(listed(w), ["Scans", "T7"]);
    assert_eq!(library(), [p(&home.join("Scans")), p(&volumes.join("T7"))]);
    assert!(row(w, "T7").unfolded && row(w, "Film").opened && row(w, "Film").picked);
    shell.add(&home.join("Scans/Roll 2"));
    rig.until("Roll 2 opened", Duration::from_secs(30), || opened().as_deref() == Some(p(&home.join("Scans/Roll 2")).as_str()));
    rig.until("Roll 2 shown", Duration::from_secs(10), || titles(w).contains(&"Roll 2".to_string()));
    assert_eq!(titles(w).iter().filter(|t| *t == "Roll 2").count(), 1);
    assert_eq!(picked(w), [at(w, "Roll 2")]);
    assert!(row(w, "Scans").unfolded && row(w, "Roll 2").opened);
    // A volume gone fades; mounted again, it is there.
    std::fs::rename(volumes.join("T7"), root.join("T7 away")).unwrap();
    rig.until("T7 gone", Duration::from_secs(10), || !row(w, "T7").present);
    assert!(row(w, "Scans").present, "twin: a folder on the home stays");
    std::fs::rename(root.join("T7 away"), volumes.join("T7")).unwrap();
    rig.until("T7 back", Duration::from_secs(10), || row(w, "T7").present);

    // The folder menu, its rules above Rename…, Show in Finder and Remove from Library; a folder
    // inside one listed has none of the last.
    assert_eq!(menu(w, "Scans"), [
        ("Open".to_string(), true, false),
        ("Rename…".to_string(), true, true),
        ("Make a Roll".to_string(), true, false),
        ("New Folder Inside".to_string(), true, false),
        (common::reveal().to_string(), true, true),
        ("Remove from Library".to_string(), true, true),
    ]);
    assert_eq!(menu(w, "Roll 2").last().map(|l| l.0.clone()), Some(common::reveal().to_string()), "twin: Roll 2 is no library folder");
    // New Folder Inside, numbered once taken; the new row is named at once.
    choose(&rig, w, "Scans", "New Folder Inside");
    rig.until("the new folder listed", Duration::from_secs(10), || titles(w).contains(&"New Folder".to_string()));
    assert!(home.join("Scans/New Folder").is_dir() && row(w, "New Folder").renaming && row(w, "Scans").unfolded);
    n.invoke_rename_cancelled();
    rig.pump();
    choose(&rig, w, "Scans", "New Folder Inside");
    rig.until("the second new folder", Duration::from_secs(10), || titles(w).contains(&"New Folder 2".to_string()));
    assert!(home.join("Scans/New Folder 2").is_dir(), "twin: a taken name is numbered");
    n.invoke_rename_cancelled();
    rig.pump();
    // A double click renames nothing; the click gives the rows the keyboard, named, their arrows walk
    // them and Return renames the picked one, as in the Finder's sidebar.
    rest(&rig);
    let roll2 = common::the(w, i_slint_backend_testing::AccessibleRole::ListItem, "Roll 2").middle();
    common::click(&rig, w, roll2);
    common::click(&rig, w, roll2);
    assert!(lines(w).iter().all(|l| !l.renaming), "a double click renames nothing");
    assert_eq!(common::focused_label(w), "Folders", "the click gave the rows the keyboard");
    let up: slint::SharedString = slint::platform::Key::UpArrow.into();
    rig.key(&up);
    rig.key(&up);
    assert!(row(w, "New Folder 2").picked && !row(w, "Roll 2").picked, "↑ walks the pick up the rows");
    rig.key(&slint::SharedString::from(slint::platform::Key::Return));
    assert!(row(w, "New Folder 2").renaming, "Return types over the picked row");
    n.invoke_rename_cancelled();
    rig.pump();
    assert_eq!(opened().as_deref(), Some(p(&home.join("Scans/Roll 2")).as_str()), "twin: walking the rows opens nothing");
    // Rename… trims the name typed and renames the folder on the disk.
    choose(&rig, w, "New Folder", "Rename…");
    assert!(row(w, "New Folder").renaming);
    n.invoke_rename_committed(at(w, "New Folder") as i32, "  Roll 3 ".into());
    rig.until("Roll 3 listed", Duration::from_secs(10), || titles(w).contains(&"Roll 3".to_string()));
    assert!(home.join("Scans/Roll 3").is_dir() && !home.join("Scans/New Folder").exists());
    // Twin: a name taken is refused, both folders left as they were.
    choose(&rig, w, "New Folder 2", "Rename…");
    n.invoke_rename_committed(at(w, "New Folder 2") as i32, "Roll 3".into());
    rig.landed(&ctl);
    let told = w.global::<Told>();
    assert!(told.get_shown() && told.get_title() == "Rename");
    assert_eq!(told.get_message(), "The folder could not be renamed: an item of that name is already there");
    assert!(home.join("Scans/New Folder 2").is_dir() && home.join("Scans/Roll 3").is_dir());
    told.invoke_closed();
    // Make a Roll writes the folder's marker, Back to a Folder takes it away.
    choose(&rig, w, "Roll 3", "Make a Roll");
    rig.landed(&ctl);
    let roll3 = p(&home.join("Scans/Roll 3"));
    assert_eq!(oni_library::folders::roll(&roll3).map(|f| f.name), Some("Roll 3".to_string()));
    assert_eq!(row(w, "Roll 3").kind, 1);
    assert_eq!(menu(w, "Roll 3")[2].0, "Back to a Folder");
    choose(&rig, w, "Roll 3", "Back to a Folder");
    rig.landed(&ctl);
    assert!(oni_library::folders::roll(&roll3).is_none() && row(w, "Roll 3").kind == 0);
    assert_eq!(menu(w, "Roll 3")[2].0, "Make a Roll", "twin: a folder again");
    // A roll renamed carries its name into its marker.
    choose(&rig, w, "Roll 3", "Make a Roll");
    rig.landed(&ctl);
    choose(&rig, w, "Roll 3", "Rename…");
    n.invoke_rename_committed(at(w, "Roll 3") as i32, "Roll 4".into());
    rig.until("Roll 4 listed", Duration::from_secs(10), || titles(w).contains(&"Roll 4".to_string()));
    assert_eq!(oni_library::folders::roll(&p(&home.join("Scans/Roll 4"))).map(|f| f.name), Some("Roll 4".to_string()));
    // Renaming a library folder holding the opened folder carries both.
    choose(&rig, w, "Scans", "Rename…");
    n.invoke_rename_committed(at(w, "Scans") as i32, "Scans 2026".into());
    rig.until("Scans 2026 listed", Duration::from_secs(10), || titles(w).contains(&"Scans 2026".to_string()));
    let scans = p(&home.join("Scans 2026"));
    assert!(oni_library::places::Places::load(&support).unwrap().contains(&scans));
    assert_eq!(opened().as_deref(), Some(paths::join(&scans, "Roll 2").as_str()));
    assert_eq!(Preferences::load(&support).string("openedFolder"), Some(paths::join(&scans, "Roll 2").as_str()));
    rig.until("Roll 2 read again", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().photos() == 1);

    // Beside a photo, the navigator keeps its height over the tree and reveals the photo's folder.
    rig.until("Scans 2026's folders", Duration::from_secs(10), || titles(w).contains(&"Roll 1".to_string()));
    shell.add(&home.join("Scans 2026/Roll 1/A.tif"));
    rig.until("A in the editor", Duration::from_secs(60), || ctl.state.borrow().open_path().is_some());
    assert!(!w.global::<App>().get_gallery());
    rig.pump();
    assert!(row(w, "Roll 1").picked && row(w, "Scans 2026").unfolded);
    assert_eq!(n.get_reveal_row() as usize, at(w, "Roll 1"));
    assert_eq!(n.get_height(), 200.0);
    n.set_height(320.0);
    n.invoke_height_stored(320.0);
    rig.settle();
    println!("shot {}", rig.shot("navigator-beside-photo").display());
    w.global::<App>().set_gallery(true);
    rig.settle();
    println!("shot {}", rig.shot("navigator-gallery").display());
    assert_eq!(listed(w), ["Scans 2026", "T7"], "a photo opened from a listed folder lists nothing");

    // The next launch: the rows, the unfolded folders, the library and the height where they were.
    let rows_before = titles(w);
    drop(shell);
    let shell = launch();
    let w = &shell.window;
    let n = w.global::<Navigator>();
    rig.until("the rows listed again", Duration::from_secs(10), || titles(w) == rows_before);
    assert_eq!(n.get_height(), 320.0);
    let prefs = Preferences::load(&support);
    assert_eq!(prefs.value("navigatorEditorHeight").and_then(|v| v.as_f64()), Some(320.0));
    let set = |key: &str| -> Vec<String> { prefs.value(key).and_then(|v| v.as_array().cloned()).unwrap_or_default().iter().filter_map(|v| v.as_str().map(str::to_owned)).collect() };
    assert!(set("navigatorUnfolded").contains(&scans), "{:?}", set("navigatorUnfolded"));
    // Twin: a row never unfolded is not remembered so.
    assert!(!set("navigatorUnfolded").contains(&paths::join(&scans, "Roll 1")));
    // The heading folded stays folded at the next launch.
    click(&rig, w, "Library");
    assert_eq!(titles(w), ["Library"]);
    drop(shell);
    let shell = launch();
    let w = &shell.window;
    rig.until("the library folded again", Duration::from_secs(10), || titles(w) == ["Library"] && !row(w, "Library").unfolded);
    assert_eq!(Preferences::load(&support).value("navigatorFoldedSections"), Some(&serde_json::json!(["oni-library"])));
    click(&rig, w, "Library");
    rig.until("twin: unfolded, its rows are back", Duration::from_secs(10), || titles(w) == rows_before);

    // A folder holding listed ones takes their place, and they show under it.
    let ctl = shell.ctl.clone();
    let opened = || ctl.state.borrow().opened().map(str::to_owned);
    let confirm = w.global::<Confirm>();
    shell.add(&home);
    rig.until("the home asked", Duration::from_secs(10), || confirm.get_shown());
    confirm.invoke_answered(true);
    rig.until("the home opened", Duration::from_secs(30), || opened().as_deref() == Some(p(&home).as_str()));
    rig.until("the home listed", Duration::from_secs(10), || listed(w) == ["Home", "T7"]);
    assert_eq!(library(), [p(&volumes.join("T7")), p(&home)]);
    assert!(home.join("Scans 2026").is_dir() && home.join("Old").is_dir(), "no file touched");
    drop(shell);
    let _ = std::fs::remove_dir_all(&root);
}
