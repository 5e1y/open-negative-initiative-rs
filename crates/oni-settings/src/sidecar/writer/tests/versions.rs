//! The versions a photo keeps travel with its sidecar's writes: a newer write naming none keeps them, a read meanwhile
//! serves them, and they land over the original they were kept on alone.

use super::*;
use crate::{Date, Version};

fn kept(name: &str, density: f32) -> Version {
    Version { name: name.into(), kept_at: Date::from_unix_seconds(10.0), settings: edited(density) }
}

fn names(original: &Path) -> Vec<String> {
    read(original, false).unwrap().versions.into_iter().map(|v| v.name).collect()
}

/// A version kept, then an edit posted before it lands: a read meanwhile and the file after hold both. Twin: a write
/// naming no version left forgets them.
#[test]
fn a_newer_write_naming_no_version_keeps_those_posted_before_it() {
    let dir = folder("versions-newest");
    let a = photo(&dir, "A.tif");
    crate::sidecar::write(&edited(0.3), &a, WriteOptions::default()).unwrap();
    let (disk, open, laid) = gated();
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    laying(&writer, None);
    // Both wait behind the write held at the gate, the edit replacing the version's write.
    writer.post(Snapshot::new(a.clone(), edited(0.4)).keeping(vec![kept("Version 1", 0.4)]));
    writer.post(Snapshot::new(a.clone(), edited(0.6)));
    assert_eq!((names(&a), density(&a)), (vec!["Version 1".to_string()], 0.6), "a read meanwhile serves both");
    (0..3).for_each(|_| open.send(()).unwrap());
    writer.settle(&[&a]);
    assert_eq!(laid.try_iter().collect::<Vec<_>>(), [0.4, 0.6]);
    assert_eq!((names(&a), filed(&a)), (vec!["Version 1".to_string()], 0.6), "the file holds both");
    let writer = Writer::new(|_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.6)).keeping(Vec::new()));
    writer.settle(&[&a]);
    assert!(names(&a).is_empty(), "twin: none left, none kept");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A version kept over one original never lands beside another file at its path, as a card of the same name. Twin: over
/// the original it was kept on, it lands.
#[test]
fn a_version_lands_over_the_original_it_was_kept_on_alone() {
    let dir = folder("versions-another");
    let a = photo(&dir, "A.tif");
    let was = stamp(&a);
    std::fs::write(&a, b"another file at the same path").unwrap();
    let snapshot = Snapshot::new(a.clone(), edited(0.5)).made_over(was).keeping(vec![kept("Version 1", 0.5)]);
    assert_eq!(land(&snapshot), Outcome::Another);
    assert!(!url_for(&a).exists(), "nothing written beside the other file");
    assert_eq!(land(&Snapshot { stamp: stamp(&a), ..snapshot }), Outcome::Saved);
    assert_eq!(names(&a), ["Version 1"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A photo at rest keeping a version seeds its sidecar. Twin: at rest and keeping none, it seeds none.
#[test]
fn a_photo_at_rest_keeping_a_version_seeds_its_sidecar() {
    let dir = folder("versions-rest");
    let (a, b) = (photo(&dir, "A.tif"), photo(&dir, "B.tif"));
    let rest = PipelineSettings::rest(ConversionMode::Negative, false);
    assert_eq!(land(&Snapshot::new(a.clone(), rest.clone()).keeping(vec![kept("Version 1", 0.2)])), Outcome::Saved);
    assert_eq!(names(&a), ["Version 1"]);
    assert_eq!(land(&Snapshot::new(b.clone(), rest).keeping(Vec::new())), Outcome::Untouched);
    assert!(!url_for(&b).exists(), "twin: no sidecar seeded");
    let _ = std::fs::remove_dir_all(&dir);
}
