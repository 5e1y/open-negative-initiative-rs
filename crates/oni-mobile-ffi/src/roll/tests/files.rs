//! The roll's files: what a folder that refuses, or a photo that cannot be read, leaves behind.

use super::*;

#[test]
fn the_open_roll_s_folder_says_when_it_refuses_a_sidecar() {
    let Some((root, core)) = roll("refusal", 1, None) else {
        return crate::skipped("SKIPPED the refusal: no device");
    };
    assert_eq!(core.refusal(), None, "a folder that takes a sidecar");
    // A file where the folder stood refuses every write, root or not.
    let folder = root.join("roll");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, b"in the way").unwrap();
    assert!(core.refusal().is_some());
    let _ = std::fs::remove_dir_all(&root);
    // Twin: no roll open, nothing is probed.
    let Some((root, core)) = roll("refusal-none", 0, None) else {
        return;
    };
    core.lock().folder = None;
    assert_eq!(core.refusal(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_exports_folder_refused_is_an_export_that_wrote_nothing() {
    let Some((root, core)) = roll("refused", 1, None) else { return crate::skipped("SKIPPED the export: no device") };
    // A file where the folder should be refuses it, as a read-only roll would, root or not.
    std::fs::write(root.join("roll").join("exports"), b"in the way").unwrap();
    let exported = core.export(vec![0], true, None).expect("an export that says its failure");
    let failure = exported.failure.expect("a failure");
    assert_eq!((failure.photo, failure.writing), (None, true));
    assert!(exported.files.is_empty() && exported.photos.is_empty() && !exported.stopped);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_that_cannot_be_read_ends_the_export_its_files_before_kept() {
    let Some((root, core)) = roll("unread", 3, Some(1)) else { return crate::skipped("SKIPPED the export: no device") };
    let exported = core.export(vec![0, 1, 2], true, None).expect("an export that says its failure");
    let failure = exported.failure.clone().expect("a failure");
    assert_eq!((failure.photo, failure.writing), (Some(1), false), "{}", failure.reason);
    assert_eq!(exported.files.len(), exported.photos.len());
    assert_eq!(exported.photos.first(), Some(&0), "the first photo's file kept");
    assert!(Path::new(&exported.files[0]).exists());
    for (file, photo) in exported.files.iter().zip(&exported.photos) {
        assert!(file.contains(&format!("P{photo}")), "{file} is photo {photo}'s");
    }
    // Twin: the broken photo has no file.
    assert!(!exported.photos.contains(&1));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_export_runs_on_the_settings_it_read_first_the_roll_free_meanwhile() {
    let Some((root, core)) = prepared("snapshot") else { return crate::skipped("SKIPPED the snapshot: no device or nothing read") };
    let (tx, rx) = std::sync::mpsc::channel();
    let exporting = core.clone();
    std::thread::spawn(move || {
        let _ = tx.send(exporting.export(vec![0, 1, 2], true, None));
    });
    let since = std::time::Instant::now();
    while !core.counter.running.load(Ordering::Relaxed) {
        assert!(since.elapsed().as_secs() < 30, "the export began");
        std::thread::yield_now();
    }
    // The roll held throughout and the last frame's sidecar rewritten under its feet.
    let held = core.lock();
    let last = root.join("roll").join("N2.png");
    let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
    oni_settings::sidecar::update(&last, false, |s| exposure.set(s, exposure.get(s) + 1.0)).expect("a rewrite");
    let exported = rx.recv_timeout(std::time::Duration::from_secs(60)).expect("no frame waits on the roll").expect("an export");
    drop(held);
    assert_eq!(exported.files.len(), 3);
    let marks: Vec<Mark> = core.frames().iter().map(|m| m.export).collect();
    assert_eq!(marks, vec![Mark::Current, Mark::Current, Mark::Stale], "the last frame written as it stood first");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_roll_heals_once_its_folder_takes_its_writes_again() {
    let Some((root, core)) = roll("heal", 1, None) else { return crate::skipped("SKIPPED the heal: no device") };
    let path = opened(&core, &root);
    // A folder where the probe and the sidecar go refuses both, root or not.
    let (probe, sidecar) = (root.join("roll").join(".oni-write-check.json"), oni_settings::sidecar::url_for(Path::new(&path)));
    std::fs::create_dir_all(&probe).unwrap();
    std::fs::create_dir_all(&sidecar).unwrap();
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.flush();
    assert!(core.heal().is_some(), "the folder still refuses");
    assert!(sidecar.is_dir(), "nothing written");
    std::fs::remove_dir_all(&probe).unwrap();
    std::fs::remove_dir_all(&sidecar).unwrap();
    assert_eq!(core.heal(), None);
    let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
    // Twin: the edit the folder refused is the one written.
    assert_ne!(exposure.get(&kept(&path)), exposure.get(&PipelineSettings::default()));
    assert_eq!(exposure.get(&kept(&path)), exposure.get(core.lock().settings()));
    let _ = std::fs::remove_dir_all(&root);
}

/// A card written on a Mac holds a `._` twin of each photo and sidecar: neither they nor the sidecars are photos.
#[test]
fn a_roll_s_sidecars_and_a_mac_s_twins_are_no_photos() {
    let Some((root, core)) = roll("twins", 2, None) else { return crate::skipped("SKIPPED the twins: no device") };
    let folder = root.join("roll");
    for name in ["._P0.png", "._P1.png", "P0.png.json", "._P0.png.json", ".oni-roll.json", ".trashed-1-P2.png"] {
        std::fs::write(folder.join(name), b"no picture").unwrap();
    }
    let open = || core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll").photos.len();
    assert_eq!(open(), 2);
    // Twin: a file of a photo's name that holds none is still shown, so it can be said unreadable.
    std::fs::write(folder.join("P3.png"), b"no picture").unwrap();
    assert_eq!(open(), 3);
    let _ = std::fs::remove_dir_all(&root);
}

/// The files an export of `photos` to `to` wrote, by photo.
fn files(core: &Core, photos: &[u32], to: &Path) -> std::collections::BTreeMap<u32, PathBuf> {
    let e = core.export(photos.to_vec(), true, Some(to.to_string_lossy().into_owned())).expect("an export");
    assert!(e.failure.is_none(), "{:?}", e.failure);
    e.photos.into_iter().zip(e.files.into_iter().map(PathBuf::from)).collect()
}

#[cfg(unix)]
#[test]
fn an_export_carries_the_edits_the_disk_refused() {
    use std::os::unix::fs::PermissionsExt;
    let Some((root, core)) = prepared("refused-edits") else { return crate::skipped("SKIPPED the refused edits: no device or nothing read") };
    let folder = root.join("roll");
    let rights = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    core.ask_photo(0);
    core.open_photo(0).expect("a prepared photo");
    core.skip_base().expect("the roll goes on");
    core.flush();
    let read = |at: &str| files(&core, &[0, 1], &root.join(at)).into_values().map(|f| std::fs::read(f).unwrap()).collect::<Vec<_>>();
    let bare = read("bare");
    rights(0o555);
    if core.refusal().is_none() {
        rights(0o755);
        return crate::skipped("SKIPPED the refused edits: no folder refuses this account");
    }
    // One photo edited then left, the other still open: neither edit reaches the disk.
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.set_slider("lighting.exposure".into(), 0.2).expect("a slider");
    let refused = read("refused");
    let marks: Vec<Mark> = core.frames().iter().map(|m| m.export).collect();
    rights(0o755);
    assert_eq!(core.heal(), None);
    let kept_edits = read("kept");
    assert!(refused == kept_edits, "the files hold the edits as the screen shows them");
    assert_eq!(marks[..2], [Mark::Current; 2]);
    // Twin: the sidecars' own settings, the edits left out, print other files.
    assert!(refused[0] != bare[0] && refused[1] != bare[1]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_export_keeps_the_line_a_photo_was_given_and_writes_it() {
    let Some((root, core)) = roll("line", 2, None) else { return crate::skipped("SKIPPED the line: no device") };
    let photo = PathBuf::from(core.path_of(0).expect("a photo"));
    let line = oni_settings::ExifLine { artist: Some("Berenice Abbott".into()), date: Some("1936:05:01 10:00:00".into()), ..Default::default() };
    oni_settings::sidecar::set_exif(line, &photo, false).expect("a line");
    let line = oni_settings::sidecar::read(&photo, false).unwrap().exif;
    let to = root.join("out");
    let written = files(&core, &[0, 1], &to);
    assert_eq!(oni_settings::sidecar::read(&photo, false).unwrap().exif, line, "the line stays");
    let named = |i: u32| std::fs::read(&written[&i]).unwrap().windows(15).any(|w| w == b"Berenice Abbott");
    assert!(named(0));
    // Twin: a photo given no line writes none and gains no sidecar.
    assert!(!named(1) && !oni_settings::sidecar::url_for(Path::new(&core.path_of(1).unwrap())).exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_look_followed_while_an_export_runs_is_kept_with_its_files() {
    let Some((root, core)) = prepared("follow-export") else { return crate::skipped("SKIPPED the look followed: no device or nothing read") };
    let folder = root.join("roll");
    // The slot of the photo laid ahead held, the export waits before its first file lands.
    let slot = core.laid.lock().unwrap();
    let exporting = core.clone();
    let export = std::thread::spawn(move || exporting.export(vec![0, 1, 2], true, None));
    let since = std::time::Instant::now();
    while !core.progress().begun {
        assert!(since.elapsed().as_secs() < 30, "the export began");
        std::thread::yield_now();
    }
    let path = core.path_of(1).expect("a photo");
    let before = kept(&path);
    let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
    oni_settings::sidecar::update(Path::new(&path), false, |s| exposure.set(s, exposure.get(s) + 1.0)).expect("the roll's step");
    follow(&root.join("support"), &folder, &[(path, before)], |p| Some(kept(p)));
    drop(slot);
    assert_eq!(export.join().unwrap().expect("an export").files.len(), 3);
    let marks = core.frames();
    assert!(marks.iter().all(|m| !m.edited), "no hand moved a photo: {marks:?}");
    // Twin: the files landed are recorded beside the look.
    assert_eq!(marks.iter().map(|m| m.export).collect::<Vec<_>>(), [Mark::Current, Mark::Stale, Mark::Current]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A picture no other of the test's is, at `file`.
fn picture(file: &Path, shade: u8) {
    image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([(x * 3) as u8, (y * 5) as u8, shade])).save(file).unwrap();
}

#[test]
fn an_exported_file_is_written_over_by_its_own_photo_alone() {
    let Some((root, core)) = roll("names", 1, None) else { return crate::skipped("SKIPPED the names: no device") };
    let folder = root.join("roll");
    picture(&folder.join("P0.bmp"), 10);
    core.open_roll(folder.to_string_lossy().into_owned()).expect("two photos of one name");
    let to = root.join("out");
    let both = files(&core, &[0, 1], &to);
    assert_eq!(both.values().collect::<Vec<_>>(), [&to.join("P0.jpg"), &to.join("P0 2.jpg")]);
    let first = std::fs::read(&both[&0]).unwrap();
    assert_eq!(files(&core, &[1], &to)[&1], both[&1], "a photo exported again takes its own file");
    assert!(std::fs::read(&both[&0]).unwrap() == first);
    assert_eq!(files(&core, &[1, 0], &to), both, "and so does the whole roll");
    // Another photo under the first one's name, as a card shot again holds: the file of the photo gone stays.
    let gone = core.path_of(0).expect("a photo");
    std::fs::remove_file(&gone).unwrap();
    let again = Path::new(&gone).with_extension("tmp.png");
    picture(&again, 200);
    std::fs::rename(&again, &gone).unwrap();
    let now = files(&core, &[0], &to);
    assert_eq!(now[&0], to.join("P0 3.jpg"));
    assert!(std::fs::read(&both[&0]).unwrap() == first);
    let _ = std::fs::remove_dir_all(&root);
}

/// Two cards' rolls of one name are gathered in one folder of the phone: neither takes the other's files.
#[test]
fn two_rolls_of_one_name_share_an_export_folder() {
    let Some((root, core)) = roll("namesakes", 1, None) else { return crate::skipped("SKIPPED the namesakes: no device") };
    let (to, other) = (root.join("out"), root.join("card").join("roll"));
    let at = |p: &Path| Some(p.to_string_lossy().into_owned());
    let sheet = || core.export_sheet(vec![0], at(&to)).expect("a sheet").files.remove(0);
    let (file, printed) = (files(&core, &[0], &to).remove(&0).unwrap(), sheet());
    let held = (std::fs::read(&file).unwrap(), std::fs::read(&printed).unwrap());
    std::fs::create_dir_all(&other).unwrap();
    picture(&other.join("P0.png"), 200);
    core.open_roll(other.to_string_lossy().into_owned()).expect("the other roll");
    let (beside, second) = (files(&core, &[0], &to).remove(&0).unwrap(), sheet());
    assert!((std::fs::read(&file).unwrap(), std::fs::read(&printed).unwrap()) == held, "the first roll's files stay");
    assert!(beside != file && second != printed);
    // Twin: each roll's own exports are written over.
    assert_eq!((files(&core, &[0], &to).remove(&0).unwrap(), sheet()), (beside, second));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_export_waits_for_the_end_of_a_roll_s_reading() {
    let Some((root, core)) = roll("reading", 1, None) else { return crate::skipped("SKIPPED the refusal: no device") };
    let asks = || [core.export(vec![0], true, None).err(), core.export_sheet(vec![0], None).err()];
    {
        let _reading = core.preparing().expect("the counter");
        core.counter.begin(36);
        core.counter.done.store(7, Ordering::Relaxed);
        for refused in asks() {
            assert!(refused.is_some_and(|e| e.to_string().contains(tr("Prepare the Roll is already running."))));
        }
        let p = core.progress();
        assert_eq!((p.done, p.total, p.running), (7, 36, true), "the reading's count goes on");
        assert!(!root.join("roll").join("exports").exists());
    }
    // Twin: the reading ended, both run; and an export refused leaves the counter free to the next Prepare.
    assert!(core.preparing().is_ok());
    assert!(asks().iter().all(Option::is_none));
    let _ = std::fs::remove_dir_all(&root);
}

/// An opening hears each photo once, as the disk has given what it asks of it, so the screen's count ends with the wait.
#[test]
fn an_opening_hears_each_photo_the_disk_has_given() {
    let Some((root, core)) = roll("heard", 3, Some(1)) else { return crate::skipped("SKIPPED the opening heard: no device") };
    let photos: Vec<String> = (0..3).map(|i| core.path_of(i).unwrap()).collect();
    let heard = std::sync::atomic::AtomicUsize::new(0);
    let hear = || drop(heard.fetch_add(1, Ordering::Relaxed));
    core.opened_as_roll(root.join("roll"), photos, false, hear).expect("opened");
    // Photo 1, no picture at all, is one the wait is over for. Twin: once open, nothing is told any more.
    assert_eq!((heard.load(Ordering::Relaxed), core.doing()), (3, None));
    let _ = std::fs::remove_dir_all(&root);
}
