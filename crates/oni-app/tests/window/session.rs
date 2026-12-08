//! What one session leaves the next on the headless window: the gallery's tile size and the key
//! clicks, under Swift's `@AppStorage` keys, set from the menu or from the Settings sheet.

use oni_app::app::{Options, Shell};
use oni_app::preferences::{self, Preferences};
use oni_app::{App, AppSettings, Bar, DS, Menus};
use oni_core::{Archive, EditorStore};
use slint::ComponentHandle;
use slint::platform::WindowEvent;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn the_tile_size_and_the_muted_clicks_outlast_the_session() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the session is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-session-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (folder, support) = (root.join("Scans"), root.join("Support"));
    common::linear_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    let rig = common::rig();
    let shell = |support: &PathBuf| {
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let options = Options { support: support.clone(), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
        let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
        rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
        rig.window.set_size(slint::PhysicalSize::new(1280, 800));
        shell.window.show().unwrap();
        shell.open_folder(&folder);
        rig.until("the folder read", Duration::from_secs(30), || shell.ctl.state.borrow().read_done());
        shell
    };

    let first = shell(&support);
    assert!(first.window.global::<App>().get_gallery());
    assert!(first.window.global::<Menus>().get_live().smaller, "the largest rung has a denser one");
    first.ctl.act(oni_app::Act::Smaller);
    first.ctl.act(oni_app::Act::Smaller);
    // The header's gear opens the sheet; its switches are the menu's own preferences.
    first.window.global::<Bar>().invoke_act(oni_app::Act::Settings);
    rig.pump();
    let sheet = first.window.global::<AppSettings>();
    assert!(sheet.get_shown() && first.window.get_sheet_shown());
    // Each section's page, which the shots show.
    for (i, name) in [(0, "general"), (1, "editor"), (2, "frontier"), (4, "about")] {
        sheet.set_section(i);
        rig.pump();
        rig.shot(&format!("settings-{name}"));
    }
    // French from the General page: the interface's words and those the Rust side lays change together.
    sheet.set_section(0);
    sheet.invoke_language_picked(2);
    rig.pump();
    rig.shot("settings-general-fr");
    assert_eq!(first.window.global::<Menus>().get_titles().sound.as_str(), "Rétablir les clics des touches");
    sheet.invoke_language_picked(1);
    rig.pump();
    assert_eq!(first.window.global::<Menus>().get_titles().sound.as_str(), "Unmute Key Clicks", "twin: English again");
    // The light appearance from the same page, laid at once; the dark one, ONI's own, until then.
    assert_eq!((sheet.get_appearance(), first.window.global::<DS>().get_light()), (1, false));
    sheet.invoke_appearance_picked(0);
    rig.pump();
    rig.shot("settings-general-light");
    assert_eq!((sheet.get_appearance(), first.window.global::<DS>().get_light()), (0, true));
    sheet.set_section(1);
    assert_eq!((sheet.get_clicks(), sheet.get_keep_zoom()), (false, false), "silent and fitted by default");
    sheet.invoke_flip(oni_app::Act::ToggleSound);
    sheet.invoke_flip(oni_app::Act::KeepZoom);
    rig.pump();
    assert_eq!((sheet.get_clicks(), sheet.get_keep_zoom()), (true, true));
    assert_eq!(first.window.global::<Menus>().get_titles().sound.as_str(), "Mute Key Clicks");
    rig.key("\u{1b}");
    assert!(!sheet.get_shown(), "Escape closes the sheet");
    let kept = Preferences::load(&support);
    assert_eq!((kept.int(preferences::GALLERY_COLUMNS), kept.bool(preferences::SOUND_MUTED)), (Some(12), Some(false)));
    assert_eq!(kept.bool(preferences::KEEP_ZOOM), Some(true));
    assert_eq!(kept.string(preferences::APPEARANCE), Some("light"));
    drop(first);

    let second = shell(&support);
    let menus = second.window.global::<Menus>();
    assert!(!menus.get_live().smaller, "the next session opens on the dense rung");
    assert_eq!(menus.get_titles().sound.as_str(), "Mute Key Clicks");
    second.ctl.act(oni_app::Act::Settings);
    assert!(second.window.global::<AppSettings>().get_clicks(), "the sheet reads the kept choice");
    assert!(second.window.global::<DS>().get_light(), "the next session opens light");
    second.window.global::<AppSettings>().invoke_appearance_picked(1);
    assert!(!second.window.global::<DS>().get_light(), "twin: dark again");
    drop(second);

    // Twin: a fresh support folder opens silent, the owner's default where Swift clicks.
    let fresh = shell(&root.join("Fresh"));
    assert!(!fresh.window.global::<DS>().get_light(), "a fresh support folder opens dark");
    let menus = fresh.window.global::<Menus>();
    assert!(menus.get_live().smaller);
    assert_eq!(menus.get_titles().sound.as_str(), "Unmute Key Clicks");
    let _ = std::fs::remove_dir_all(&root);
}
