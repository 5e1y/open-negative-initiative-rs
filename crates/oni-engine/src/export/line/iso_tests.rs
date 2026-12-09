//! A line's ISO: a film scan's its stock's, a push's its own, none where the roll names no speed, never the
//! digitiser's; a digital photo's its own, never its virtual film's; a speed a hand set stays.

use super::*;
use oni_settings::sidecar::WriteOptions;
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
use std::path::PathBuf;

/// The speed the digitising camera, or a digital photo's own camera, wrote in the file.
const OWN: &str = "100";

/// A scan whose EXIF states ISO `OWN`, alone in a folder of its own.
fn scan(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oni-export-iso-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("scan.tif");
    let mut export = oni_export::Settings::default();
    export.set_format(oni_export::Format::Tiff16);
    export.set_space(oni_colour::Space::Srgb);
    let grey = oni_export::Image { width: 8, height: 8, pixels: [0.2, 0.2, 0.2, 1.0].repeat(64) };
    let stated = ExifMetadata { iso: OWN.into(), ..ExifMetadata::default() };
    let file = oni_export::encoded(&oni_export::converted(&grey, &export).unwrap(), &export, &stated).unwrap();
    std::fs::write(&path, file).unwrap();
    assert_eq!(oni_export::scan_metadata(&path).iso, OWN, "the scan states its own speed");
    path
}

fn cleared(path: &Path) {
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn on(stock: &str) -> Film {
    Film { stock: Some(stock.into()), ..Film::new("roll") }
}

/// The ISO `path`'s line opens on in `roll`.
fn iso(path: &Path, roll: Option<&Film>) -> String {
    opening_line(path, roll, "", "", &Defaults::default()).row.metadata.iso
}

/// `path` kept as a digital photo shot on Portra 800's virtual film.
fn digital(path: &Path) {
    let settings = PipelineSettings::rest(ConversionMode::Digital, false).picking(VirtualStock::of("kodak-portra-800"));
    oni_settings::sidecar::write(&settings, path, WriteOptions::default()).unwrap();
}

#[test]
fn a_film_scan_states_its_stock_s_speed_never_the_digitiser_s() {
    let path = scan("stock");
    assert_eq!(iso(&path, Some(&on("kodak-portra800"))), "800");
    assert_eq!(iso(&path, Some(&on("ilford-hp5"))), "400", "another stock, its own speed");
    // The roll's marker names it where the archive gives no roll.
    roll_folder::set_roll(Some(&on("kodak-portra800")), path.parent().unwrap()).unwrap();
    assert_eq!(iso(&path, None), "800");
    // Twin: what the line would read off the scan, the digitiser's, is another speed.
    assert_ne!(oni_export::scan_metadata(&path).iso, "800");
    cleared(&path);
}

#[test]
fn a_pushed_development_states_its_own_speed() {
    let path = scan("push");
    assert_eq!(iso(&path, Some(&on("kodak-portra800-push1"))), "1600");
    // Twin: the stock it develops is exposed a stop slower.
    assert_eq!(iso(&path, Some(&on("kodak-portra800"))), "800");
    cleared(&path);
}

#[test]
fn a_roll_naming_no_stock_or_no_speed_states_none() {
    let path = scan("none");
    assert_eq!(iso(&path, Some(&Film::new("roll"))), "", "a roll naming no stock");
    assert_eq!(iso(&path, None), "", "no roll at all");
    assert_eq!(iso(&path, Some(&on("generic-color-negative"))), "", "a generic stock names no speed");
    assert_eq!(iso(&path, Some(&on("agfaphoto-apx"))), "", "a stock naming no speed");
    // Twin: a stock naming one states it.
    assert_eq!(iso(&path, Some(&on("kodak-gold200"))), "200");
    cleared(&path);
}

#[test]
fn a_digital_photo_states_its_own_speed_never_its_virtual_film_s() {
    let path = scan("digital");
    let portra = on("kodak-portra800");
    digital(&path);
    assert_eq!(iso(&path, Some(&portra)), OWN);
    let mut line = opening_line(&path, Some(&portra), "", "", &Defaults::default());
    assert!(line.typed("", "", false).iso.is_none(), "its own speed is derived, never kept");
    line.pick_film(&film_stock(Some("ilford-hp5")).unwrap());
    assert_eq!(line.row.metadata.iso, OWN, "a film picked moves no digital photo's speed");
    // Twin: the same file read as a film scan states its film's.
    oni_settings::sidecar::write(&PipelineSettings::default(), &path, WriteOptions::default()).unwrap();
    assert_eq!(iso(&path, Some(&portra)), "800");
    cleared(&path);
}

#[test]
fn a_speed_kept_stays_and_a_line_kept_without_one_opens_on_its_stock_s() {
    let portra = on("kodak-portra800");
    let path = scan("kept");
    keep_line(&path, &ExifLine { iso: Some("400".into()), ..ExifLine::default() });
    assert_eq!(iso(&path, Some(&portra)), "400", "a speed typed and kept stays");
    keep_line(&path, &ExifLine { iso: Some(String::new()), ..ExifLine::default() });
    assert_eq!(iso(&path, Some(&portra)), "", "a speed cleared by hand stays cleared");
    // A line kept with an artist alone, by a build that derived the scan's speed, opens on the stock's.
    keep_line(&path, &ExifLine { artist: Some("A. Tester".into()), ..ExifLine::default() });
    assert_eq!(iso(&path, Some(&portra)), "800");
    let line = opening_line(&path, Some(&portra), "", "", &Defaults::default());
    assert!(line.typed("", "", false).iso.is_none(), "the stock's speed is derived, never kept");
    // Twin: the speed a hand typed over the stock's is kept.
    let mut typed = line.clone();
    typed.row.metadata.iso = "1600".into();
    assert_eq!(typed.typed("", "", false).iso.as_deref(), Some("1600"));
    cleared(&path);
}

/// A line 1.4.0 to 1.5.6 kept whole holds the digitiser's speed; once migrated, the stock's derives.
#[test]
fn a_line_kept_whole_by_an_older_build_opens_on_the_stock_s_speed_once_migrated() {
    use oni_settings::migrate::{self, Facts};
    let path = scan("older");
    let portra = on("kodak-portra800");
    let whole = r#"{"version":20,"settings":{},"exif":{"artist":"","camera":"","copyright":"","date":"","film":"","iso":"100","lens":""}}"#;
    std::fs::write(oni_settings::sidecar::url_for(&path), whole).unwrap();
    // Twin: before the step, the whole line's speed is the digitiser's.
    assert_eq!(iso(&path, Some(&portra)), OWN);
    let read = oni_export::scan_metadata(&path);
    let facts = Facts { exif: &|| Some(read.clone()), ..Facts::bare(false) };
    assert!(matches!(migrate::file_with(&path, &facts), Ok(migrate::Outcome::Migrated { from: 20 })));
    assert_eq!(iso(&path, Some(&portra)), "800");
    cleared(&path);
}

#[test]
fn a_film_picked_on_the_card_lays_its_speed_unless_one_was_set_apart() {
    let path = scan("picked");
    let stock = |key: &str| film_stock(Some(key)).unwrap();
    let mut line = opening_line(&path, Some(&on("kodak-portra800")), "", "", &Defaults::default());
    line.pick_film(&stock("kodak-portra400"));
    assert_eq!((line.row.metadata.film.as_str(), line.row.metadata.iso.as_str()), (stock("kodak-portra400").display_name, "400"));
    line.pick_film(&stock("kodak-portra800-push1"));
    assert_eq!(line.row.metadata.iso, "1600", "picked again, the speed follows the film");
    // Twin: a speed set apart from the film's stays through a pick.
    line.row.metadata.iso = "3200".into();
    line.pick_film(&stock("kodak-portra160"));
    assert_eq!((line.row.metadata.film.as_str(), line.row.metadata.iso.as_str()), (stock("kodak-portra160").display_name, "3200"));
    let mut bare = opening_line(&path, Some(&Film::new("roll")), "", "", &Defaults::default());
    bare.pick_film(&stock("ilford-hp5"));
    assert_eq!(bare.row.metadata.iso, "400", "a roll naming no stock takes the picked film's");
    cleared(&path);
}

#[test]
fn the_speeds_offered_hold_every_box_speed_and_every_stock_s_slowest_first() {
    let speeds = film_speeds();
    let numbers: Vec<u16> = speeds.iter().map(|s| s.parse().unwrap()).collect();
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "sorted by number, each once: {speeds:?}");
    for box_speed in BOX_SPEEDS {
        assert!(numbers.contains(&box_speed), "{box_speed} offered: {speeds:?}");
    }
    for kind in stocks().iter() {
        assert!(kind.iso.is_none_or(|iso| numbers.contains(&iso)), "{}'s speed offered: {speeds:?}", kind.id);
    }
    assert!(numbers.contains(&1600) && !numbers.contains(&0), "a push's speed offered: {speeds:?}");
    // Twin: sorted as words, 100 would come before 25.
    let mut words = speeds.clone();
    words.sort();
    assert_ne!(words, speeds);
}
