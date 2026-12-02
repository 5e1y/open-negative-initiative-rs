//! The greyscale switch: offered on black and white photos each in a file of its own, its note saying why not on a mixed
//! batch or a contact sheet, absent on colour photos, remembered, and laid inside the panel in English, French and Spanish.

use i_slint_backend_testing::{AccessibleRole as Role, ElementRoot};
use oni_app::app::export_card;
use oni_app::export::Target;
use oni_app::{Exporting, Library};
use oni_i18n::{Language, tr};
use oni_settings::{ConversionMode, PipelineSettings};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

const LONG: Duration = Duration::from_secs(120);

/// The export panel where the layout put it.
fn panel(w: &oni_app::MainWindow) -> common::Placed {
    let found = w.root_element().query_descendants().match_inherits("ExportPanel").find_all();
    let e = found.first().expect("the export panel");
    common::Placed { x: e.absolute_position().x, y: e.absolute_position().y, width: e.size().width, height: e.size().height }
}

pub(crate) fn the_greyscale_switch_is_offered_for_black_and_white_photos_alone() {
    let root = common::Root::new("export-grey");
    let (folder, support) = (root.scans(), root.support());
    for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
        common::graded_tiff(&folder.join(n), 600, 400, 0.7 - 0.2 * i as f32);
    }
    let folder = PathBuf::from(oni_library::paths::canonical(&folder));
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    rig.window.set_size(slint::PhysicalSize::new(1280, 900));
    app.read(&folder);
    let lib = w.global::<Library>();
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("A open", LONG, || ctl.state.borrow().open_path().is_some());
    let e = w.global::<Exporting>();
    let photo = |n: &str, mode| Target { path: folder.join(n), settings: PipelineSettings::rest(mode, false) };
    let (silver, colour) = (ConversionMode::Monochrome, ConversionMode::Negative);
    let enter = |targets: Vec<Target>| {
        ctl.leave_export();
        rig.settle();
        ctl.enter_export(targets);
        rig.settle();
    };
    let stored = || export_card::card(&ctl).settings.greyscale;
    let switch = || common::the(w, Role::Checkbox, tr("One grey channel"));
    // The note's whole room stands over the presets' title: a block shown on a condition sizes its wrapped words.
    let clear = |what: &str| {
        let (note, presets) = (common::the(w, Role::Text, &e.get_grey_note()), common::the(w, Role::Text, tr("Presets")));
        assert!(note.height > 0.0 && note.y + note.height < presets.y, "{what}: the note {note:?} over the presets {presets:?}");
    };

    // One black and white photo: offered, off at first, above the presets, which leave it as it is.
    enter(vec![photo("A.tif", silver)]);
    assert!(e.get_grey_offered() && !e.get_greyscale() && !stored());
    assert_eq!(e.get_grey_note(), "For black and white photos: a smaller file, grey to every reader.");
    assert!(switch().y < common::the(w, Role::Text, "Presets").y, "the switch above the presets");
    common::click(rig, w, switch().middle());
    rig.settle();
    assert!(stored() && e.get_greyscale(), "the click turns it on");
    let kept = || std::fs::read_to_string(support.join("preferences.json")).unwrap_or_default().contains(r#"\"greyscale\":true"#);
    rig.until("the choice kept with the export's settings", Duration::from_secs(10), kept);
    // In each language the switch, its words and its note lie inside the panel; the compiled interface reads them.
    for language in [Language::English, Language::French, Language::Spanish] {
        common::speak(w, language);
        rig.settle();
        let found = common::placed(w, Role::Checkbox, tr("One grey channel"));
        assert!(!found.is_empty() || language != Language::English, "no switch read: a compiled interface needs SLINT_EMIT_DEBUG_INFO=1");
        if found.is_empty() {
            println!("{language:?}: the live interface reads English, judged on the app profile");
            continue;
        }
        let (note, key, room) = (common::the(w, Role::Text, &e.get_grey_note()), found[0], panel(w));
        let words = common::the(w, Role::Text, tr("One grey channel"));
        println!("{language:?}: the switch {key:?}, its words {words:?}, the note {note:?} in the panel {room:?}");
        for part in [note, key, words] {
            assert!(part.x >= room.x && part.x + part.width <= room.x + room.width + 0.5, "{language:?}: {part:?} past the panel {room:?}");
        }
        clear(&format!("{language:?}"));
        // Twin: the words measured are this language's, never English's again.
        let english = "For black and white photos: a smaller file, grey to every reader.";
        assert!((language == Language::English) == (e.get_grey_note() == english), "{language:?}: {}", e.get_grey_note());
        println!("shot {}", rig.shot(&format!("export-grey-{}", language.key())).display());
    }
    common::speak(w, Language::English);
    rig.settle();

    // A colour photo shows no switch, as the Colour tab shows a black and white photo no colour control.
    enter(vec![photo("B.tif", colour)]);
    assert!(!e.get_grey_shown() && !e.get_grey_offered() && common::placed(w, Role::Checkbox, "One grey channel").is_empty());
    println!("shot {}", rig.shot("export-grey-colour").display());
    // A batch mixing both is written in colour, every file: the choice kept and shown, a click on it changes nothing.
    enter(vec![photo("A.tif", silver), photo("B.tif", colour)]);
    assert!(e.get_grey_shown() && !e.get_grey_offered() && e.get_greyscale());
    assert_eq!(e.get_grey_note(), "Some of these photos are in colour, so every file is written in colour.");
    clear("a mixed batch");
    common::click(rig, w, switch().middle());
    rig.settle();
    assert!(stored(), "a switch not offered is not flipped");
    println!("shot {}", rig.shot("export-grey-mixed").display());
    // Two black and white photos are offered it each in a file, never on one contact sheet.
    enter(vec![photo("A.tif", silver), photo("B.tif", silver)]);
    assert!(e.get_grey_offered(), "twin: a batch of black and white photos alone is offered it");
    e.invoke_sheet_set(true);
    rig.settle();
    assert!(!e.get_grey_offered());
    assert_eq!(e.get_grey_note(), "A contact sheet is written in colour, its frame numbers orange.");
    clear("a contact sheet");
    println!("shot {}", rig.shot("export-grey-sheet").display());
    e.invoke_sheet_set(false);
    rig.settle();
    assert!(e.get_grey_offered(), "separate photos again");
    // Twin: a click there turns the choice off.
    common::click(rig, w, switch().middle());
    rig.settle();
    assert!(!stored());
    ctl.leave_export();
    rig.settle();
}
