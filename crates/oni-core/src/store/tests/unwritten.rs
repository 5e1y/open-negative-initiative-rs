use super::*;

/// A frame edited while its disk is away keeps its edits, nothing written beside an original out of sight, and writes
/// them once it is back.
#[test]
fn edits_a_refused_write_left_are_written_once_the_original_is_back() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-unwritten-{}", std::process::id()));
    let (folder, away) = (dir.join("Roll"), dir.join("Roll away"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&folder).unwrap();
    let photo = folder.join("P1.RW2").to_string_lossy().into_owned();
    std::fs::write(&photo, b"raw").unwrap();
    let filed = || sidecar::read(Path::new(&photo), true).map(|l| Knob::Vignette.get(&l.settings)).ok();
    let mut store = EditorStore::new(Archive::new(vec![photo.clone()], |_: &Path| true));
    store.open(&photo).unwrap();
    std::fs::rename(&folder, &away).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    assert!(store.flush().is_some(), "the write is refused while the disk is away");
    // Twin: the folder put back where the original was not, it stays out of sight and takes nothing.
    std::fs::create_dir_all(&folder).unwrap();
    assert!(store.flush().is_some() && !sidecar::url_for(Path::new(&photo)).exists(), "nothing beside an original out of sight");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::rename(&away, &folder).unwrap();
    assert_eq!(store.flush(), None);
    assert_eq!(filed(), Some(0.5), "back, the edit is written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Edits kept while their card is away never land on another card of the same name: a retry over the other photo at
/// their path leaves its sidecar as it is, the edits kept and said as another file's, and that photo opens on its own
/// settings; the same card back takes them.
#[test]
fn edits_kept_for_a_card_away_never_land_on_another_card_of_the_same_name() {
    use super::super::opening::{ANOTHER, UNSEEN};
    let dir = std::env::temp_dir().join(format!("oni-core-store-another-card-{}", std::process::id()));
    let (card, away) = (dir.join("LUMIX"), dir.join("LUMIX away"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&card).unwrap();
    let a = card.join("P1.RW2").to_string_lossy().into_owned();
    let other = dir.join("P2.RW2").to_string_lossy().into_owned();
    std::fs::write(&a, b"card one's photo").unwrap();
    std::fs::write(&other, b"raw").unwrap();
    let vignette = |p: &str| sidecar::read(Path::new(p), true).map(|l| Knob::Vignette.get(&l.settings)).ok();
    let kept = |store: &EditorStore| store.unsaved().into_iter().map(|u| (u.message, Knob::Vignette.get(&u.settings))).collect::<Vec<_>>();
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), other.clone()], |_: &Path| true));
    let writer = oni_settings::sidecar::writer::Writer::new(|_| None, || {});
    store.attach_writer(writer.clone());
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    std::fs::rename(&card, &away).unwrap();
    store.open(&other).unwrap();
    writer.settle(&[Path::new(&a)]);
    assert_eq!(kept(&store), [(tr(UNSEEN).to_string(), 0.5)], "kept while the card is away");
    // Another card of the same name, its own P1.RW2 beside its own sidecar.
    std::fs::create_dir_all(&card).unwrap();
    std::fs::write(&a, b"card two's photo, another").unwrap();
    let theirs = Knob::Vignette.set(&PipelineSettings::rest(ConversionMode::Negative, true), 0.2);
    sidecar::write(&theirs, Path::new(&a), WriteOptions::default()).unwrap();
    store.retry_unsaved(None);
    writer.settle(&[Path::new(&a)]);
    assert_eq!(vignette(&a), Some(0.2), "the other card's sidecar stands");
    assert_eq!(kept(&store), [(tr(ANOTHER).to_string(), 0.5)], "the edits stay kept, said as another file's");
    store.open(&a).unwrap();
    assert_eq!(Knob::Vignette.get(store.settings()), 0.2, "the other card's photo opens on its own settings");
    store.open(&other).unwrap();
    writer.settle(&[Path::new(&a)]);
    assert_eq!((vignette(&a), kept(&store).len()), (Some(0.2), 1));
    // Twin: the same card back, the retry lays the kept edits.
    std::fs::remove_dir_all(&card).unwrap();
    std::fs::rename(&away, &card).unwrap();
    store.retry_unsaved(None);
    writer.settle(&[Path::new(&a)]);
    assert!(store.unsaved().is_empty());
    assert_eq!(vignette(&a), Some(0.5));
    let _ = std::fs::remove_dir_all(&dir);
}
