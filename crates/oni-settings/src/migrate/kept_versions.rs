//! A version kept in a sidecar is the photo's settings of the same format: a migration brings it where it
//! brings them, so an older file's versions read as the photo does.

use super::corpus::{corpus, facts, laid};
use super::file_with;
use crate::sidecar;
use oni_fixtures::scratch;
use serde_json::{Value, json};

#[test]
fn a_kept_version_takes_every_step_its_photos_settings_take() {
    let dir = scratch("kept-versions");
    let path = corpus().join("37-digital/001-P1070001.RW2.json");
    let mut stored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let settings = stored["settings"].clone();
    stored["versions"] = json!([{ "name": "Kept", "keptAt": "2026-12-08T10:00:00Z", "settings": settings }]);
    let original = laid(&dir, &path, &serde_json::to_vec_pretty(&stored).unwrap());
    let kept = facts(&path);
    kept.facts(|f| file_with(&original, f)).unwrap();
    let loaded = sidecar::read(&original, kept.mosaic).unwrap();
    assert_eq!(loaded.versions.len(), 1);
    assert_eq!(loaded.versions[0].settings, loaded.settings, "the version reads as the photo it copied");
    // Twin: the steps moved the photo's settings, so a version read as stored would differ.
    let as_stored = serde_json::from_value::<crate::PipelineSettings>(settings).expect("format 37's settings read as they are");
    assert_ne!(as_stored, loaded.settings, "the format's steps move this file's settings");
    let _ = std::fs::remove_dir_all(&dir);
}
