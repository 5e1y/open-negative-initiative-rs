//! A roll's frames told off the host's rows: Paste Settings' check and the roll's frames read no sidecar once the
//! host gave each path its roll. Twin: with paths alone, each sidecar is read.

use super::*;
use oni_settings::frame::RollReference;

fn on(id: Id) -> PipelineSettings {
    let reference = RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::default() }
}

#[test]
fn a_rolls_frames_are_told_off_the_rows_with_no_sidecar_read() {
    let dir = std::env::temp_dir().join(format!("oni-core-rows-roll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (roll, elsewhere) = (Id::new(), Id::new());
    let paths: Vec<String> = (0..6).map(|i| dir.join(format!("f{i}.tif")).to_string_lossy().into_owned()).collect();
    for (i, path) in paths.iter().enumerate() {
        std::fs::write(path, b"").unwrap();
        // The disk says another roll for every frame but the open one: only a sidecar read can see it.
        let settings = on(if i == 0 { roll } else { elsewhere });
        sidecar::write(&settings, Path::new(path), WriteOptions::default()).unwrap();
    }
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    store.open(&paths[0]).unwrap();
    store.copy_settings(None, &crate::preset_parameters::pasted_rows());
    let targets = paths[1..].to_vec();

    store.set_archive_rows(paths.iter().map(|p| (p.clone(), Some(RollKey::Measured(roll)))).collect());
    assert_eq!(store.paste_check(&targets), PasteCheck::Ready, "the rows name the copy's roll on every target");
    assert_eq!(store.measured_with(roll).len(), paths.len(), "the roll's frames told off the rows");

    // Twin: paths alone, each sidecar is read and names the other roll.
    store.set_archive_paths(paths.clone());
    assert_eq!(store.paste_check(&targets), PasteCheck::AnotherRoll);
    assert_eq!(store.measured_with(roll).len(), 1, "the open frame alone, read off its settings");
    let _ = std::fs::remove_dir_all(&dir);
}
