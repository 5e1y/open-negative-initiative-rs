//! The export's ISO field as a combobox: a film scan's line opens on its roll's stock's speed, never the digitiser's;
//! a press drops the film speeds slowest first, a speed picked lands in the line, and any speed typed is taken.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::Exporting;
use oni_app::app::export_card;
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;
use crate::stock_hero::dropped;

/// The speed the digitising camera wrote in the scan.
const DIGITISER: &str = "100";

/// A 16-bit scan whose EXIF states ISO `DIGITISER`.
fn scan(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut export = oni_export::Settings::default();
    export.set_format(oni_export::Format::Tiff16);
    export.set_space(oni_colour::Space::Srgb);
    let grey = oni_export::Image { width: 96, height: 64, pixels: [0.3, 0.3, 0.3, 1.0].repeat(96 * 64) };
    let stated = oni_export::ExifMetadata { iso: DIGITISER.into(), ..Default::default() };
    let file = oni_export::encoded(&oni_export::converted(&grey, &export).unwrap(), &export, &stated).unwrap();
    std::fs::write(path, file).unwrap();
}

/// The ISO the card holds for its line, which the export writes.
fn held(ctl: &oni_app::app::Ctl) -> String {
    export_card::card(ctl).rows[0].as_ref().map(|r| r.row.metadata.iso.clone()).unwrap_or_default()
}

pub(crate) fn the_iso_field_opens_on_the_film_s_speed_drops_the_speeds_and_takes_any_typed() {
    let root = common::Root::new("export-iso");
    let folder = root.join("Scans");
    scan(&folder.join("A.tif"));
    let portra = oni_settings::Film { stock: Some("kodak-portra800".into()), ..oni_settings::Film::new("Portra") };
    oni_settings::roll_folder::set_roll(Some(&portra), &folder).unwrap();
    let Some(app) = common::launch(root).size(1280, 1000).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&folder);
    w.global::<oni_app::Library>().invoke_tile_clicked(0, false, false);
    ctl.act(oni_app::Act::Export);
    rig.until("the line", Duration::from_secs(120), || export_card::lines(w).first().is_some_and(|l| l.ready));
    rig.settle();
    assert_eq!(export_card::lines(w)[0].iso, "800", "the line opens on Portra 800's speed");
    // Twin: the scan itself states the digitiser's.
    assert_eq!(oni_export::scan_metadata(&folder.join("A.tif")).iso, DIGITISER);

    // The list: the film speeds slowest first, every box speed among them.
    let offered = w.global::<Exporting>().get_iso_speeds();
    let speeds: Vec<String> = (0..offered.row_count()).filter_map(|i| offered.row_data(i)).map(|s| s.to_string()).collect();
    println!("speeds offered: {speeds:?}");
    let numbers: Vec<u32> = speeds.iter().map(|s| s.parse().unwrap()).collect();
    assert!(numbers.windows(2).all(|p| p[0] < p[1]), "slowest first, each once: {speeds:?}");
    for speed in [25, 50, 64, 100, 125, 160, 200, 400, 800, 1600, 3200] {
        assert!(numbers.contains(&speed), "{speed} offered: {speeds:?}");
    }
    assert!(!dropped(w), "twin: no list before the field is pressed");
    common::click(rig, w, common::the(w, Role::TextInput, "ISO").middle());
    rig.settle();
    assert!(dropped(w), "a press in the field drops its list");
    for speed in &speeds {
        common::in_popup(w, Role::Button, speed);
    }
    println!("shot {}", rig.shot("export-iso-list").display());
    common::click(rig, w, common::in_popup(w, Role::Button, "1600").middle());
    rig.settle();
    assert!(!dropped(w), "a speed picked closes the list");
    assert_eq!(held(&ctl), "1600", "the speed picked lands in the line");

    // Any speed typed is taken, one the list does not offer included.
    common::click(rig, w, common::the(w, Role::TextInput, "ISO").middle());
    rig.key("1000");
    rig.key(&slint::SharedString::from(slint::platform::Key::Return));
    rig.settle();
    assert!(!dropped(w), "Return closes the list");
    assert_eq!(held(&ctl), "1000", "a speed typed replaces the one picked");
    assert!(!speeds.iter().any(|s| s == "1000"), "twin: the list does not offer it");
    println!("shot {}", rig.shot("export-iso-typed").display());
}
