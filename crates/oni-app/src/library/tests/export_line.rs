//! An export's line as the library's rows read it.

use oni_engine::export::{Defaults, keep_line, opening_line};
use oni_export::ExifMetadata;
use oni_settings::film::{Film, roll_folder, stocks};
use std::path::{Path, PathBuf};

fn frame(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oni-library-line-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("frame.RW2");
    std::fs::write(&path, b"raw").unwrap();
    path
}

/// The scratch folder `frame` made, gone.
fn cleared(frame: &Path) {
    let folder = frame.parent().unwrap();
    let _ = std::fs::remove_dir_all(folder);
}

fn defaults(body: &str, lens: &str) -> Defaults {
    Defaults { body: Some(body.into()), lens: Some(lens.into()) }
}

fn roll(stock: usize, body: &str) -> Film {
    Film { stock: Some(stocks()[stock].id.into()), camera_body: Some(body.into()), ..Film::new("roll") }
}

/// The camera and the lens `path`'s line shows under `d`.
fn gear(path: &Path, roll: Option<&Film>, d: &Defaults) -> (String, String) {
    let m = opening_line(path, roll, "", "", d).row.metadata;
    (m.camera, m.lens)
}

/// The line an export keeps reaches the Kit's counts once the landed frame's row is read again.
#[test]
fn a_kept_line_reaches_the_kit_s_counts() {
    let path = frame("counted");
    let index = oni_library::index::LibraryIndex::open(Path::new(":memory:")).unwrap();
    let member = [oni_library::paths::canonical(&path)];
    crate::library::refresh(&index, &member);
    keep_line(&path, &opening_line(&path, None, "", "", &defaults("Nikon FM2", "Nikkor 50")).typed("", "", false));
    // Twin: until its row is read again, the index counts the lens nowhere.
    assert_eq!(index.gear_counts().unwrap().lens("Nikkor 50"), 0);
    crate::library::refresh(&index, &member);
    let counts = index.gear_counts().unwrap();
    assert_eq!((counts.body("nikon fm2"), counts.lens("Nikkor 50")), (1, 1));
    cleared(&path);
}

/// A line 1.4.0 to 1.5.6 kept whole names the digitising camera; once its sidecar comes to format 23
/// against the scan's facts, the folder's roll names the body and the Kit the lens, in the line and the counts.
#[test]
fn a_line_kept_whole_by_an_older_build_yields_to_the_roll_once_migrated() {
    use oni_settings::migrate::{self, Facts};
    let path = frame("scan-camera");
    let whole = concat!(
        r#"{"version":20,"settings":{},"exif":{"artist":"","camera":"NIKON CORPORATION NIKON Z f","copyright":"","#,
        r#""date":"2026:09:14 10:21:03","film":"","iso":"100","lens":"COLOR SKOPAR 28MM"}}"#
    );
    std::fs::write(oni_settings::sidecar::url_for(&path), whole).unwrap();
    roll_folder::set_roll(Some(&roll(2, "Leica M6")), path.parent().unwrap()).unwrap();
    let kit = defaults("Nikon FM2", "Nikkor 50");
    let index = oni_library::index::LibraryIndex::open(Path::new(":memory:")).unwrap();
    let member = [oni_library::paths::canonical(&path)];
    // Twin: before the step the scan's camera wins over the roll's body, in the line and in the counts.
    assert_eq!(gear(&path, None, &kit), ("NIKON CORPORATION NIKON Z f".into(), "COLOR SKOPAR 28MM".into()));
    crate::library::refresh(&index, &member);
    assert_eq!(index.gear_counts().unwrap().body("leica m6"), 0);
    let scan = ExifMetadata { camera: "NIKON CORPORATION NIKON Z f".into(), lens: "COLOR SKOPAR 28MM".into(), iso: "100".into(), date: "2026:09:14 10:21:03".into(), ..ExifMetadata::default() };
    let facts = Facts { exif: &|| Some(scan.clone()), ..Facts::bare(true) };
    assert!(matches!(migrate::file_with(&path, &facts), Ok(migrate::Outcome::Migrated { from: 20 })));
    assert_eq!(gear(&path, None, &kit), ("Leica M6".into(), "Nikkor 50".into()));
    assert_eq!(opening_line(&path, None, "", "", &kit).row.metadata.film, "", "the film kept empty stays a clear");
    crate::library::refresh(&index, &member);
    assert_eq!(index.gear_counts().unwrap().body("leica m6"), 1);
    cleared(&path);
}
