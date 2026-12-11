use super::*;
use oni_settings::{Date, Medal};
use std::path::Path;

mod export_line;

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn a_rolls_row_shows_the_stock_picked_else_its_modes_generic_one() {
    use oni_settings::ConversionMode;
    let mut entry = Entry::new("/R/A.NEF", oni_library::distant_past(), "A");
    entry.mode = Some(ConversionMode::Positive);
    let mut film = oni_settings::film::Film::new("Roll 1");
    assert_eq!(roll_stock(Some(&film), Some(&entry)), "generic-color-positive");
    film.stock = Some("kodak-portra".into());
    assert_eq!(roll_stock(Some(&film), Some(&entry)), "kodak-portra");
    assert!(oni_settings::stocks::current().film(roll_stock(Some(&film), Some(&entry))).and_then(|k| k.canister).is_some(), "the picked stock has artwork");
    // Twin: an unknown key falls back on the mode's generic stock, never on a name nobody can draw.
    film.stock = Some("nobody-film".into());
    entry.mode = Some(ConversionMode::Monochrome);
    assert_eq!(roll_stock(Some(&film), Some(&entry)), "generic-black-and-white");
}

#[test]
fn a_row_whose_sidecar_cannot_be_seen_is_kept_as_it_was() {
    let root = std::env::temp_dir().join(format!("oni-app-refreshed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut row = Entry::new(&root.join("T7").join("P1.RW2").to_string_lossy(), Date::since_reference_date(8e8), "f");
    row.label = Medal::Gold;
    row.trashed_at = Some(Date::since_reference_date(9e8));
    assert_eq!(refreshed(&row), row, "a disk away clears no mark, medal or roll");
    let side = oni_settings::sidecar::url_for(Path::new(&row.path));
    write(Path::new(&row.path), b"raw");
    write(&side, b"{ trunc");
    assert_eq!(refreshed(&row), row, "an unreadable sidecar leaves the cached row");
    // Twin: beside its present original, an absent sidecar is a photo back at rest.
    std::fs::remove_file(&side).unwrap();
    let rest = refreshed(&row);
    assert_eq!((rest.label, rest.trashed_at), (Medal::None, None));
    let _ = std::fs::remove_dir_all(&root);
}
