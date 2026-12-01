//! Sheets are modal, as Swift's: Escape closes one from inside its own field, a stray click on the
//! scrim keeps what was typed, nothing behind a sheet moves, and each sheet's keys reach its answer.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::app::export_card;
use oni_app::app::{Options, Shell};
use oni_app::{Confirm, Exporting, Help, Library, Menus};
use oni_core::{Archive, EditorStore};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use crate::common;

fn click(rig: &common::Rig, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position });
    rig.window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    rig.window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    rig.pump();
}

fn shell(rig: &common::Rig, root: &std::path::Path, gpu: &oni_app::render::Device, reporter: oni_app::app::Reporter) -> Shell {
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let options = Options { support: root.join("Support"), caches: root.join("Caches"), picker: Box::new(|| None), reporter, ..Options::default() };
    let shell = Shell::new(store, oni_app::render::Engine::shared(gpu), options).unwrap();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(slint::PhysicalSize::new(1280, 800));
    shell.window.show().unwrap();
    shell
}

pub(crate) fn a_sheet_is_modal_and_escape_closes_it_from_its_own_field() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the sheets are not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-sheets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("Scans");
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.5);
    common::plain_tiff(&folder.join("B.tif"), 96, 64, 0.6);
    let rig = common::rig();
    // The post waits while `hold` is set, so a sheet can close and open again before it answers.
    let (hold, posted) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
    let (h, p) = (hold.clone(), posted.clone());
    let reporter: oni_app::app::Reporter = Arc::new(move |_: &str, _: Option<String>| {
        while h.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        p.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    let shell = shell(&rig, &root, &gpu, reporter);
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, menus, help) = (w.global::<Library>(), w.global::<Menus>(), w.global::<Help>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    lib.invoke_tile_clicked(0, false, false);
    rig.settle();
    let live = menus.get_live();
    assert!(live.remove && live.medal && live.export, "twin: with no sheet, the selection's items are live");
    assert_eq!(help.get_release().as_str(), "2.0", "the menu and the welcome's heading name one release");

    // Report a Bug: its field takes the keys, the menus go dark behind it.
    ctl.act(oni_app::Act::Report);
    rig.pump();
    println!("shot {}", rig.shot("report-sheet").display());
    assert!(help.get_report_shown());
    assert!(!w.get_keys_focused() && !w.get_keys_held(), "the message field holds the keys");
    let live = menus.get_live();
    assert!(!live.remove && !live.medal && !live.export && !live.open && !live.undo, "nothing behind the sheet is live");
    rig.key("x");
    assert_eq!(help.get_report_message().as_str(), "x", "typing reaches the field");

    // A stray click beside the card keeps the typed report; Escape from the field closes the sheet.
    click(&rig, 12.0, 400.0);
    assert!(help.get_report_shown() && help.get_report_message() == "x", "a modal sheet ignores a click beside it");
    rig.key("\u{1b}");
    assert!(!help.get_report_shown(), "Escape from the field reaches the sheet");
    rig.pump();
    assert!(w.get_keys_focused() && menus.get_live().remove, "closed, the keys and the menus come back");

    // Another window active leaves the menus' guard as it is: Windows blanks the window at each rebuild.
    rig.window.dispatch_event(WindowEvent::WindowActiveChanged(false));
    rig.pump();
    assert!(!w.get_keys_focused() && w.get_keys_held(), "the focus leaves with the window, the guard stays");
    rig.window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    rig.pump();
    assert!(w.get_keys_focused() && w.get_keys_held(), "back, the key monitor holds the keyboard again");

    // The welcome is modal: a click beside it leaves it, Return goes on through it and closes it on the last page.
    // With nothing moving, no scene plays between two pages: Return turns them.
    shell.window.global::<oni_app::Motion>().set_reduced(true);
    ctl.act(oni_app::Act::Welcome);
    rig.pump();
    assert!(help.get_welcome_shown());
    click(&rig, 12.0, 400.0);
    assert!(help.get_welcome_shown(), "a click beside the welcome leaves it open");
    // The welcome's clock held and stepped past each screen's travel: Return acts on a screen that has come, however fast the runner.
    let clock = std::cell::Cell::new(0.0);
    let ret = || {
        clock.set(clock.get() + 1.0);
        ctl.welcome_hold(Some(clock.get()));
        rig.key("\n");
    };
    ret();
    assert!(help.get_welcome_shown() && help.get_welcome_page() != 0, "Return on a page before the last turns it");
    let mut presses = 0;
    while help.get_welcome_page() != 5 && presses < 24 {
        ret();
        presses += 1;
    }
    assert!(help.get_welcome_shown(), "twin: the last page reached, still open");
    ret();
    assert!(!help.get_welcome_shown(), "Return on the last page closes it");

    // A post answered after its sheet closed and opened again does not thank the new report.
    hold.store(true, Ordering::Relaxed);
    ctl.act(oni_app::Act::Report);
    rig.pump();
    help.set_report_message("The first report.".into());
    help.invoke_report_send();
    assert!(help.get_report_sending());
    help.invoke_report_closed();
    ctl.act(oni_app::Act::Report);
    rig.pump();
    hold.store(false, Ordering::Relaxed);
    rig.until("the first post", Duration::from_secs(10), || posted.load(Ordering::Relaxed) == 1);
    rig.settle();
    assert!(!help.get_report_sent() && !help.get_report_sending(), "the stale answer lands nowhere");
    help.set_report_message("The second report.".into());
    help.invoke_report_send();
    rig.until("the second post", Duration::from_secs(10), || help.get_report_sent());
    assert_eq!(posted.load(Ordering::Relaxed), 2, "twin: the open sheet's own post is thanked");
    help.invoke_report_closed();
    rig.settle();

    // A Confirm over the gallery: ⌘⌫ and a medal key reach nothing behind it; Escape cancels.
    let tiles = || oni_app::app::tiles(w);
    ctl.act(oni_app::Act::ResetToDefault);
    rig.until("the confirm", Duration::from_secs(10), || w.global::<Confirm>().get_shown());
    // Built as a frame draws it, the sheet holds the keyboard.
    rig.drawn();
    rig.pump();
    assert!(!w.get_keys_focused(), "the sheet holds the keyboard");
    let backspace: SharedString = Key::Backspace.into();
    rig.chord(Key::Control, &backspace);
    rig.key("1");
    rig.pump();
    assert_eq!(tiles().len(), 2, "nothing went to the ONI Trash behind the sheet");
    assert!(tiles().iter().all(|t| t.medal == 0), "no medal was laid behind the sheet");
    rig.key("\u{1b}");
    assert!(!w.global::<Confirm>().get_shown());
    rig.pump();
    rig.key("1");
    rig.settle();
    assert!(tiles().iter().any(|t| t.medal == 1), "twin: with the sheet gone, the key lays the medal");
    rig.chord(Key::Control, &backspace);
    rig.until("the photo trashed", Duration::from_secs(10), || tiles().len() == 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// The export's clash asks with its own sheet, whose Replace reaches `Exporting.confirmed` and
/// writes the batch, never through the generic confirm's answer.
pub(crate) fn the_exports_replace_prompt_answers_the_export() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the export's prompt is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-replace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("Scans");
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.5);
    common::plain_tiff(&folder.join("B.tif"), 96, 64, 0.6);
    let rig = common::rig();
    let shell = shell(&rig, &root, &gpu, Arc::new(|_: &str, _: Option<String>| Ok(())));
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, e) = (w.global::<Library>(), w.global::<Exporting>());
    let generic = Rc::new(RefCell::new(Vec::new()));
    let heard = generic.clone();
    w.global::<Confirm>().on_answered(move |go| heard.borrow_mut().push(go));
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(1, true, false);
    ctl.act(oni_app::Act::Export);
    assert!(e.get_shown());
    rig.until("the batch's lines", Duration::from_secs(120), || export_card::lines(w).iter().all(|l| l.ready));
    let names: Vec<String> = export_card::lines(w).iter().map(|l| l.name.to_string()).collect();
    let batch = root.join("batch");
    std::fs::create_dir_all(&batch).unwrap();
    // Earlier exports of ONI's, so the clash offers Replace.
    let mut ledger = oni_export::file::Ledger::in_support(&root.join("Support"));
    for extension in ["tiff", "tif", "jpg", "png"] {
        let earlier = batch.join(format!("{}.{extension}", names[0]));
        std::fs::write(&earlier, b"kept").unwrap();
        ledger.note(&earlier).unwrap();
    }
    let answer = batch.clone();
    export_card::answer_with(&ctl, Rc::new(move |_| vec![answer.clone()]));
    e.invoke_export();
    rig.pump();
    assert!(e.get_confirm_shown(), "the clash asks");
    rig.settle();
    println!("shot {}", rig.shot("export-replace").display());
    // The prompt is centred in the window, Cancel at its left and Replace at its right, each pressed
    // where it is drawn; Return replaces nothing, as the key is destructive.
    rig.key("\n");
    assert!(e.get_confirm_shown(), "Return does not replace files");
    // The prompt's own Cancel, on Replace's row: the export's card behind it has one too.
    let press = |label: &str| {
        let replace = common::the(w, Role::Button, "Replace");
        let key = common::placed(w, Role::Button, label).into_iter().find(|k| k.level_with(&replace)).unwrap_or_else(|| panic!("{label} on the prompt"));
        assert!((key.middle().0 < 640.0) == (label == "Cancel"), "{label} on its side of the prompt: {key:?}");
        click(&rig, key.middle().0, key.middle().1);
    };
    press("Cancel");
    assert!(!e.get_confirm_shown() && e.get_shown() && !export_card::card(&ctl).exporting, "Cancel closes the prompt and writes nothing");
    e.invoke_export();
    rig.pump();
    assert!(e.get_confirm_shown(), "the clash asks again");
    rig.settle();
    press("Replace");
    assert!(export_card::card(&ctl).exporting || !e.get_shown(), "Replace reaches the export");
    assert!(generic.borrow().is_empty(), "twin: the generic confirm's answer is never the export's");
    rig.until("the batch written", Duration::from_secs(120), || !export_card::card(&ctl).exporting && !e.get_shown());
    assert!(names.iter().all(|n| std::fs::read_dir(&batch).unwrap().filter_map(Result::ok).any(|f| {
        let name = f.file_name().to_string_lossy().to_string();
        name.starts_with(n.as_str()) && std::fs::read(f.path()).unwrap() != b"kept"
    })), "each photo written over the clash");
    let _ = std::fs::remove_dir_all(&root);
}

/// A clash with a file ONI did not export offers Rename alone: Return renames, the original stays
/// byte for byte, and a single photo saved over an original is asked the same.
pub(crate) fn a_clash_with_an_original_offers_rename_and_keeps_it() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the rename prompt is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("Scans");
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.5);
    common::plain_tiff(&folder.join("B.tif"), 96, 64, 0.6);
    let rig = common::rig();
    let shell = shell(&rig, &root, &gpu, Arc::new(|_: &str, _: Option<String>| Ok(())));
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, e) = (w.global::<Library>(), w.global::<Exporting>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(1, true, false);
    ctl.act(oni_app::Act::Export);
    rig.until("the batch's lines", Duration::from_secs(120), || export_card::lines(w).iter().all(|l| l.ready));
    let names: Vec<String> = export_card::lines(w).iter().map(|l| l.name.to_string()).collect();
    let batch = root.join("batch");
    std::fs::create_dir_all(&batch).unwrap();
    // An original in the other case, as a camera names its JPEG.
    let original = batch.join(format!("{}.JPG", names[0]));
    std::fs::write(&original, b"the camera's own").unwrap();
    let ignores_case = batch.join(format!("{}.jpg", names[0])).exists();
    let answer = batch.clone();
    export_card::answer_with(&ctl, Rc::new(move |_| vec![answer.clone()]));
    e.invoke_export();
    rig.pump();
    if !ignores_case {
        eprintln!("this volume tells case apart: P1.jpg lands beside P1.JPG");
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    assert!(e.get_confirm_shown(), "the clash asks");
    assert!(!e.get_confirm_replaces(), "an original is never offered for Replace");
    assert_eq!(e.get_confirm_title(), "1 Name Is Already Taken in That Folder");
    let renamed = format!("{} 2.jpg", names[0]);
    assert!(e.get_confirm_message().contains(&renamed), "{}", e.get_confirm_message());
    rig.settle();
    println!("shot {}", rig.shot("export-rename").display());
    // Twin: Cancel writes nothing.
    e.invoke_confirmed(false);
    rig.settle();
    assert_eq!(std::fs::read_dir(&batch).unwrap().count(), 1);
    e.invoke_export();
    rig.pump();
    rig.key("\n");
    assert!(!e.get_confirm_shown(), "Return renames, as Rename replaces nothing");
    rig.until("the batch written", Duration::from_secs(120), || !export_card::card(&ctl).exporting && !e.get_shown());
    assert_eq!(std::fs::read(&original).unwrap(), b"the camera's own", "the original kept byte for byte");
    for name in [renamed.clone(), format!("{}.jpg", names[1])] {
        let file = std::fs::read(batch.join(&name)).unwrap_or_default();
        assert!(file.starts_with(&[0xFF, 0xD8]), "{name} written as a JPEG");
    }

    // One photo saved over the original through the save panel is asked the same.
    lib.invoke_tile_clicked(0, false, false);
    ctl.act(oni_app::Act::Export);
    rig.until("the line", Duration::from_secs(120), || export_card::lines(w).iter().all(|l| l.ready));
    let over = original.clone();
    export_card::answer_with(&ctl, Rc::new(move |_| vec![over.clone()]));
    e.invoke_export();
    rig.pump();
    assert!(e.get_confirm_shown() && !e.get_confirm_replaces());
    assert!(e.get_confirm_message().contains(&format!("{} 3.JPG", names[0])), "{}", e.get_confirm_message());
    e.invoke_confirmed(false);
    rig.settle();
    assert_eq!(std::fs::read(&original).unwrap(), b"the camera's own");
    let _ = std::fs::remove_dir_all(&root);
}

/// The preset name sheet over the export: its field holds the keys, a click beside it keeps what was
/// typed, Escape keeps nothing, Return saves the name typed.
pub(crate) fn the_preset_name_sheet_holds_the_keys_and_answers_them() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the preset name sheet is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-preset-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("Scans");
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.5);
    let rig = common::rig();
    let shell = shell(&rig, &root, &gpu, Arc::new(|_: &str, _: Option<String>| Ok(())));
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let e = w.global::<Exporting>();
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    w.global::<Library>().invoke_tile_clicked(0, false, false);
    ctl.act(oni_app::Act::Export);
    rig.until("the line", Duration::from_secs(120), || export_card::lines(w).iter().all(|l| l.ready));
    rig.settle();
    // Save as Preset… ends the picker's list.
    let save = || slint::Model::row_count(&e.get_preset_lines()) as i32 - 1;
    assert!(!w.get_sheet_shown(), "twin: no sheet before the line is chosen");
    assert!(w.get_keys_focused(), "the key monitor holds the keys over the export");
    e.invoke_preset(save());
    rig.pump();
    println!("shot {}", rig.shot("preset-name-sheet").display());
    assert!(e.get_naming_shown() && w.get_sheet_shown(), "the name sheet covers the window");
    assert!(!w.get_keys_focused(), "its field holds the keys");
    rig.key("Lab");
    assert_eq!(e.get_naming_name().as_str(), "Lab", "typing reaches the field");
    click(&rig, 12.0, 400.0);
    assert!(e.get_naming_shown() && e.get_naming_name() == "Lab", "a click beside the sheet keeps the name typed");
    rig.key("\u{1b}");
    rig.pump();
    assert!(!e.get_naming_shown() && export_card::kept(&ctl).is_empty(), "Escape from the field keeps nothing");
    assert!(w.get_keys_focused(), "closed, the keys come back");
    e.invoke_preset(save());
    rig.pump();
    rig.drawn();
    assert_eq!(e.get_naming_name().as_str(), "", "the sheet opens on no name");
    rig.key("Lab");
    rig.key("\n");
    rig.pump();
    assert!(!e.get_naming_shown(), "Return commits");
    assert_eq!(export_card::kept(&ctl).iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Lab"], "twin of Escape: Return keeps the name typed");
    let _ = std::fs::remove_dir_all(&root);
}
