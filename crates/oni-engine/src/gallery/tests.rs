use super::*;

#[test]
fn a_narrow_grid_lays_fewer_columns_than_asked_and_no_tile_under_its_least() {
    // 500 pt, the grid of an 1100 pt window: twelve asked, six fit.
    let narrow = Layout::new(&roll(38), 12, 500.0, Metrics::GALLERY);
    assert_eq!(narrow.columns, 6);
    assert!(narrow.tile.0 >= Metrics::GALLERY.least, "{:?}", narrow.tile);
    // A wide grid takes the twelve asked, and a count under the fit is kept.
    assert_eq!(Layout::new(&roll(38), 12, 1600.0, Metrics::GALLERY).columns, 12);
    assert_eq!(Layout::new(&roll(38), 4, 500.0, Metrics::GALLERY).columns, 4);
    // Twin: with no least, the narrow grid's tiles fall to half the podium's width.
    let bare = Layout::new(&roll(38), 12, 500.0, Metrics { least: 0.0, ..Metrics::GALLERY });
    assert!(bare.columns == 12 && bare.tile.0 < Metrics::GALLERY.least / 1.5, "{:?}", bare.tile);
}

fn roll(count: usize) -> Vec<(String, String, usize)> {
    vec![("Roll #8".into(), String::new(), count)]
}

#[test]
fn a_launch_opens_on_the_columns_kept_on_their_nearest_rung() {
    let support = std::env::temp_dir().join(format!("oni-columns-{}", std::process::id()));
    std::fs::create_dir_all(&support).expect("a support folder");
    assert_eq!(kept_columns(&crate::preferences::Preferences::load(&support)), COLUMN_STEPS[2]);
    let mut kept = crate::preferences::Preferences::load(&support);
    kept.set(crate::preferences::GALLERY_COLUMNS, 7.into()).expect("kept");
    assert_eq!(kept_columns(&crate::preferences::Preferences::load(&support)), 6);
    // Twin: a count kept off the ladder is not laid as it is.
    assert_ne!(kept_columns(&crate::preferences::Preferences::load(&support)), 7);
    let _ = std::fs::remove_dir_all(&support);
}
