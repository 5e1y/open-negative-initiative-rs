use super::*;

#[test]
fn work_spread_over_the_cores_keeps_the_items_order_and_drops_what_gives_nothing() {
    let items: Vec<usize> = (0..1_000).collect();
    let odd = spread(&items, |n| (n % 2 == 1).then_some(n * 10));
    assert_eq!(odd.len(), 500);
    assert!(odd.windows(2).all(|w| w[0] < w[1]) && odd[0] == 10 && odd[499] == 9_990);
    assert_eq!(spread(&[] as &[usize], |n| Some(*n)), Vec::<usize>::new());
    // Twin: work that gives nothing gives no result, whatever the items.
    assert!(spread(&items, |_| None::<usize>).is_empty());
}

#[test]
fn a_generic_stock_names_no_film_and_a_roll_s_typed_date_dates_its_frames() {
    assert_eq!(named("generic-color-negative"), None);
    assert_eq!(named("kodak-portra400").as_deref(), Some("kodak-portra400"));
    assert_eq!(named("a-film-no-file-defines").as_deref(), Some("a-film-no-file-defines"), "kept by its key until its file is back");
    let imported = oni_settings::Date::from_unix_seconds(1_800_000_000.0);
    let mut entry = Entry::new("/roll/a.tif", imported, "fp");
    assert_eq!(shot(&entry, None), 1_800_000_000.0);
    entry.captured_at = Some(oni_settings::Date::from_unix_seconds(1_700_000_000.0));
    assert_eq!(shot(&entry, None), 1_700_000_000.0);
    let roll = Film { shot_date: Some(oni_settings::Date::from_unix_seconds(1_600_000_000.0)), ..Film::new("Lisbon") };
    assert_eq!(shot(&entry, Some(&roll)), 1_600_000_000.0);
    // Twin: a roll with no date typed leaves the file's.
    assert_eq!(shot(&entry, Some(&Film::new("Lisbon"))), 1_700_000_000.0);
}

/// A scratch folder of its own, empty.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-gather-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Each of `names` under `folder` an original of its own bytes with a sidecar, and its index row.
fn originals(folder: &Path, names: &[String]) -> Vec<Entry> {
    spread(names, |name| {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, format!("the original {name}")).ok()?;
        sidecar::write(&oni_settings::PipelineSettings::default(), &path, sidecar::WriteOptions::default()).ok()?;
        oni_library::library::indexed(&path.to_string_lossy())
    })
}

/// `entry`'s sidecar written again, cropped.
fn cropped(entry: &Entry) {
    // Linux dates a file to its clock's last tick, 4 ms apart: a second write within one would look unmoved.
    std::thread::sleep(std::time::Duration::from_millis(10));
    let mut settings = oni_settings::PipelineSettings::default();
    settings.geometry.crop = Rect::new(0.1, 0.1, 0.8, 0.8);
    sidecar::write(&settings, Path::new(&entry.path), sidecar::WriteOptions::default()).unwrap();
}

#[test]
fn a_year_read_again_reads_only_the_sidecars_that_moved() {
    let dir = scratch("frames");
    let mut entries = originals(&dir, &["A.tif".into(), "B.tif".into(), "C.tif".into()]);
    assert_eq!(entries.len(), 3);
    let none = HashMap::new();
    let mut gathered = Gathered::default();
    let first = gathered.frames(&entries, &none, None);
    assert_eq!((first.len(), gathered.again.sidecars), (3, 3));
    assert_eq!((gathered.frames(&entries, &none, None), gathered.again.sidecars), (first.clone(), 0), "nothing moved, nothing read");
    let blind = gathered.clone();
    cropped(&entries[1]);
    let after = gathered.frames(&entries, &none, None);
    assert_eq!(gathered.again.sidecars, 1);
    assert!(after[1].cropped && !after[0].cropped && !after[2].cropped);
    assert_eq!(after, Gathered::default().frames(&entries, &none, None), "the same frames as a whole read");
    // A row moved in the index reads its sidecar again, the others kept.
    entries[2].label = oni_settings::Medal::Gold;
    let after = gathered.frames(&entries, &none, None);
    assert_eq!((gathered.again.sidecars, after[2].medal), (1, oni_settings::Medal::Gold));
    // A roll laid on their folder reads every frame again, each under its name.
    let markers = HashMap::from([(oni_library::folders::parent(&entries[0].path), Film::new("Lisbon"))]);
    let rolled = gathered.frames(&entries, &markers, None);
    assert_eq!(gathered.again.sidecars, 3);
    assert!(rolled.iter().all(|f| f.roll.as_ref().is_some_and(|(_, name)| name == "Lisbon")));
    // Twin: B's new witness laid on the frame read before keeps it uncropped, unread: the witness keys the read.
    let mut blind = blind;
    blind.frames.get_mut(&entries[1].path).unwrap().sidecar = witness(&sidecar::url_for(Path::new(&entries[1].path)));
    entries[2].label = oni_settings::Medal::None;
    let stale = blind.frames(&entries, &none, None);
    assert_eq!((stale[1].cropped, blind.again.sidecars), (false, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_marker_is_read_again_only_once_it_moved() {
    let dir = scratch("rolls");
    let photo = dir.join("A.tif");
    std::fs::write(&photo, b"the original").unwrap();
    let holding = vec![photo.to_string_lossy().into_owned()];
    let folder = oni_library::folders::parent(&holding[0]);
    let mut gathered = Gathered::default();
    let named = |gathered: &mut Gathered| (gathered.rolls(&holding).get(&folder).map(|f| f.name.clone()), gathered.again.rolls);
    oni_library::folders::set_roll(Some(&Film::new("Lisbon")), &folder).unwrap();
    assert_eq!(named(&mut gathered), (Some("Lisbon".into()), 1));
    assert_eq!(named(&mut gathered), (Some("Lisbon".into()), 0), "unmoved, unread");
    let mut blind = gathered.clone();
    oni_library::folders::set_roll(Some(&Film::new("Porto")), &folder).unwrap();
    assert_eq!(named(&mut gathered), (Some("Porto".into()), 1));
    oni_library::folders::set_roll(None, &folder).unwrap();
    assert_eq!(named(&mut gathered), (None, 0), "a marker gone needs no read");
    // Twin: Porto's witness laid on the roll read before keeps Lisbon, unread.
    oni_library::folders::set_roll(Some(&Film::new("Porto")), &folder).unwrap();
    blind.rolls.get_mut(&folder).unwrap().0 = witness(&oni_library::folders::marker(&folder));
    assert_eq!(named(&mut blind), (Some("Lisbon".into()), 0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_thumbnail_is_read_again_only_once_it_moved() {
    let support = scratch("tones");
    let thumbnail = |rgb: [u8; 3], width: usize| {
        let rgba = [rgb[0], rgb[1], rgb[2], 255].repeat(width * 8);
        crate::thumbnails::persist(&support, "fp-a", &crate::thumbnails::jpeg(&rgba, width, 8).unwrap()).unwrap();
    };
    let paths = vec![("/roll/A.tif".to_string(), "fp-a".to_string())];
    thumbnail([200, 30, 30], 8);
    let mut gathered = Gathered::default();
    let (read, red) = gathered.tones(&support, &paths);
    assert_eq!((read, gathered.again.thumbnails), (vec![paths[0].0.clone()], 1));
    assert_eq!((gathered.tones(&support, &paths).1, gathered.again.thumbnails), (red.clone(), 0), "unmoved, unread");
    let mut blind = gathered.clone();
    // Another size, so its length moves even where the file system dates in coarse ticks.
    thumbnail([30, 30, 200], 16);
    let (_, blue) = gathered.tones(&support, &paths);
    assert_eq!(gathered.again.thumbnails, 1);
    assert!(blue[0][2] < 0.0 && red[0][2] > 0.0, "blue on the b* axis's blue side, red on its yellow side: {blue:?} {red:?}");
    assert_eq!(blue, Gathered::default().tones(&support, &paths).1, "the same tones as a whole read");
    // Twin: the new thumbnail's witness laid on the tone read before keeps red, unread.
    blind.tones.get_mut("fp-a").unwrap().0 = witness(&crate::thumbnails::file(&support, "fp-a"));
    assert_eq!((blind.tones(&support, &paths).1, blind.again.thumbnails), (red, 0));
    let _ = std::fs::remove_dir_all(&support);
}

/// `cargo test --release -p oni-engine --lib wrapped_gather_bench -- --ignored --nocapture`: a year of 10,000 photos in
/// 400 rolls read whole, then again with nothing moved, then with one sidecar moved.
#[test]
#[ignore]
fn wrapped_gather_bench() {
    let dir = scratch("bench");
    let names: Vec<String> = (0..10_000).map(|i| format!("roll {:03}/F{i:05}.tif", i / 25)).collect();
    let entries = originals(&dir, &names);
    let paths: Vec<String> = entries.iter().map(|e| e.path.clone()).collect();
    for (i, entry) in entries.iter().enumerate().step_by(25) {
        oni_library::folders::set_roll(Some(&Film::new(&format!("Roll {i}"))), &oni_library::folders::parent(&entry.path)).unwrap();
    }
    let tile = crate::thumbnails::jpeg(&[120, 90, 60, 255].repeat(256 * 170), 256, 170).unwrap();
    let prints: Vec<(String, String)> = entries.iter().map(|e| (e.path.clone(), e.fingerprint.clone())).collect();
    for (_, fingerprint) in prints.iter().step_by(prints.len().div_ceil(TONES)) {
        crate::thumbnails::persist(&dir, fingerprint, &tile).unwrap();
    }
    let read = |gathered: &mut Gathered| {
        let began = std::time::Instant::now();
        let markers = gathered.rolls(&paths);
        let frames = gathered.frames(&entries, &markers, None);
        gathered.tones(&dir, &prints);
        (frames.len(), began.elapsed().as_secs_f64() * 1e3)
    };
    let mut gathered = Gathered::default();
    let (count, whole) = (0..3).map(|_| read(&mut Gathered::default())).fold((0, f64::MAX), |(_, best), (n, ms)| (n, best.min(ms)));
    read(&mut gathered);
    let unmoved = (0..3).map(|_| read(&mut gathered).1).fold(f64::MAX, f64::min);
    assert_eq!(gathered.again, Again::default(), "nothing moved, nothing read");
    cropped(&entries[5_000]);
    let (_, moved) = read(&mut gathered);
    assert_eq!(gathered.again, Again { rolls: 0, sidecars: 1, thumbnails: 0 }, "twin: one sidecar moved, one read");
    println!("{count} frames: whole {whole:.1} ms, nothing moved {unmoved:.1} ms, one sidecar moved {moved:.1} ms");
    assert!(unmoved * 10.0 < whole, "nothing moved reads in a tenth of a whole read at most: {unmoved:.1} against {whole:.1} ms");
    let _ = std::fs::remove_dir_all(&dir);
}
