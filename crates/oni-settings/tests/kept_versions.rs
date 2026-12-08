//! The versions a photo keeps: a write naming them leaves the revision it is asked to keep, and a settings write naming
//! none leaves them.

use oni_fixtures::scratch;
use oni_settings::sidecar::{self, WriteOptions, url_for};
use oni_settings::{Date, PipelineSettings, Version};

fn exposed(stops: f32) -> PipelineSettings {
    let mut s = PipelineSettings::default();
    s.print.exposure = stops;
    s
}

fn version(name: &str, seconds: f64, stops: f32) -> Version {
    Version { name: name.into(), kept_at: Date::from_unix_seconds(seconds), settings: exposed(stops) }
}

#[test]
fn a_write_naming_versions_keeps_them_and_one_naming_none_leaves_them() {
    let dir = scratch("kept-versions-sidecar");
    let photo = dir.join("P1.NEF");
    std::fs::write(&photo, b"").unwrap();
    sidecar::write(&exposed(0.7), &photo, Default::default()).unwrap();
    let revision = std::fs::metadata(url_for(&photo)).unwrap().modified().unwrap();
    let kept = |versions| WriteOptions { versions: Some(versions), preserving_revision: true, ..WriteOptions::default() };
    sidecar::write(&exposed(0.7), &photo, kept(vec![version("Version 1", 10.0, -0.4), version("Version 2", 20.0, 0.3)])).unwrap();
    let read = sidecar::read(&photo, true).unwrap();
    assert_eq!(read.settings, exposed(0.7), "the settings as written");
    assert_eq!(read.versions.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["Version 1", "Version 2"]);
    assert_eq!(read.versions[0].settings, exposed(-0.4));
    assert_eq!(std::fs::metadata(url_for(&photo)).unwrap().modified().unwrap(), revision, "the revision kept");
    // A settings write, which names no version, keeps them.
    sidecar::write(&exposed(1.2), &photo, Default::default()).unwrap();
    let read = sidecar::read(&photo, true).unwrap();
    assert_eq!((read.settings, read.versions.len()), (exposed(1.2), 2));
    // Twin: a write naming one version keeps it alone.
    sidecar::write(&exposed(1.2), &photo, kept(vec![version("Version 2", 20.0, 0.3)])).unwrap();
    let read = sidecar::read(&photo, true).unwrap();
    assert_eq!(read.versions.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["Version 2"]);
    let _ = std::fs::remove_dir_all(&dir);
}
