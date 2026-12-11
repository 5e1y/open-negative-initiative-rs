use super::*;
use crate::scratch::Scratch;
use std::collections::HashSet;

fn day1() -> Date {
    Date::since_reference_date(800_000_000.0)
}

fn at(base: Date, seconds: f64) -> Date {
    crate::later(base, seconds)
}

fn roll_entries() -> Vec<Entry> {
    let day1 = day1();
    let batch = at(day1, 10_800.0);
    let day2 = at(day1, 86_400.0);
    let mut b = Entry::new("/negs/b.RW2", batch, "b-100-x");
    b.captured_at = Some(at(day1, 7200.0));
    let mut a = Entry::new("/negs/a.RW2", batch, "a-100-x");
    a.captured_at = Some(at(day1, 3600.0));
    let undated = Entry::new("/negs/sansdate.RW2", batch, "s-100-x");
    let mut c = Entry::new("/negs/c.RW2", day2, "c-100-x");
    c.captured_at = Some(at(day2, 60.0));
    let mut relinked = Entry::new("/negs/relinked.RW2", at(day2, 3600.0), "r-100-x");
    relinked.captured_at = Some(at(day1, 1800.0));
    vec![b, a, undated, c, relinked]
}

fn names(index: &LibraryIndex) -> Vec<String> {
    index.all().iter().map(|e| crate::paths::name(&e.path)).collect()
}

#[test]
fn the_index_orders_on_capture_and_rebuilds_whole() {
    let scratch = Scratch::new("index");
    let index = LibraryIndex::open(&scratch.path().join("index.sqlite")).unwrap();
    assert_eq!(index.count(), 0);
    let entries = roll_entries();
    for e in &entries {
        index.upsert(e).unwrap();
    }
    for e in &entries {
        index.upsert(e).unwrap();
    }
    assert_eq!(index.count(), 5, "a second import duplicates nothing");
    assert_eq!(names(&index), ["relinked.RW2", "a.RW2", "b.RW2", "sansdate.RW2", "c.RW2"]);
    index.remove("/negs/b.RW2").unwrap();
    assert_eq!(index.count(), 4);
    index.rebuild(&entries).unwrap();
    assert_eq!(index.all(), {
        let mut sorted = entries.clone();
        let key = |e: &Entry| crate::seconds(e.captured_at.unwrap_or(e.imported_at));
        sorted.sort_by(|a, b| key(a).total_cmp(&key(b)).then_with(|| a.path.cmp(&b.path)));
        sorted
    });

    index.set_label(Medal::Gold, "/negs/a.RW2").unwrap();
    let all = index.all();
    assert!(all.iter().all(|e| (e.label == Medal::Gold) == (e.path == "/negs/a.RW2")));

    let mut roll = Film::new("Portra 400");
    roll.stock = Some("kodak-portra".into());
    roll.shot_date = Some(Date::since_reference_date(700_000_000.0));
    index.set_film(Some(&roll), "/negs/a.RW2").unwrap();
    let joined = index.all().into_iter().find(|e| e.path == "/negs/a.RW2").unwrap();
    assert_eq!(joined.film.as_ref(), Some(&roll));
    // Twin: a namesake is another roll, so the id is what came back.
    assert_ne!(Some(&Film::new("Portra 400")), joined.film.as_ref());
    index.set_film(None, "/negs/a.RW2").unwrap();
    assert!(index.all().iter().all(|e| e.film.is_none()));

    let mut moded = entries.clone();
    moded[0].mode = Some(ConversionMode::Positive);
    moded[1].mode = Some(ConversionMode::Monochrome);
    index.rebuild(&moded).unwrap();
    let mode = |p: &str| index.all().into_iter().find(|e| e.path == p).unwrap().mode;
    assert_eq!(mode("/negs/b.RW2"), Some(ConversionMode::Positive));
    assert_eq!(mode("/negs/a.RW2"), Some(ConversionMode::Monochrome));
    assert_eq!(mode("/negs/c.RW2"), None);
}

#[test]
fn a_triplet_draws_as_its_lead_and_its_passes_show_once_it_is_gone() {
    let index = LibraryIndex::open(Path::new(":memory:")).unwrap();
    let mut lead = Entry::new("/rgb/0821.ARW", day1(), "a");
    lead.leads_passes = true;
    let pass = |p: &str, f: &str| {
        let mut e = Entry::new(p, day1(), f);
        e.pass_of = Some("0821.ARW".into());
        e
    };
    for e in [lead, pass("/rgb/0822.ARW", "b"), pass("/rgb/0823.ARW", "c"), pass("/other/0821-like.ARW", "d")] {
        index.upsert(&e).unwrap();
    }
    let drawn: HashSet<String> = index.shown().into_iter().map(|e| e.path).collect();
    assert_eq!(drawn, HashSet::from(["/other/0821-like.ARW".to_owned(), "/rgb/0821.ARW".to_owned()]));
    index.remove("/rgb/0821.ARW").unwrap();
    // Twin: with the lead gone, the passes show again.
    let drawn: HashSet<String> = index.shown().into_iter().map(|e| e.path).collect();
    assert_eq!(drawn.len(), 3);
}

/// A row with every column set to a value no other column holds.
fn full_row() -> Entry {
    let mut film = Film::new("Roll #8");
    film.manual_order = Some(-4.5);
    film.stock = Some("fujifilm-fujicolor".into());
    film.shot_date = Some(Date::since_reference_date(700_000_001.0));
    film.camera_body = Some("Nikon F3".into());
    film.lens = Some("Nikkor 50mm f/1.8".into());
    Entry {
        path: "/negs/DSC_6432.NEF".into(),
        imported_at: Date::since_reference_date(812_000_002.0),
        captured_at: Some(Date::since_reference_date(811_000_003.0)),
        fingerprint: "30005388-2026:09:14 16:46:19-58c5f1206c22f7cb".into(),
        label: Medal::Silver,
        film: Some(film),
        manual_order: Some(7.25),
        mode: Some(ConversionMode::Monochrome),
        pass_of: Some("DSC_6431.NEF".into()),
        leads_passes: true,
        trashed_at: Some(Date::since_reference_date(813_000_004.0)),
        sheet: true,
        kept_camera: Some("Leica M6".into()),
        kept_lens: Some("Summicron 35".into()),
        marker_body: Some("Pentax MX".into()),
        marker_lens: Some("Takumar 50mm".into()),
        sidecar_format: Some(22),
        roll_reference: Id::parse("6F9619FF-8B86-D011-B42D-00C04FC964FF"),
    }
}

#[test]
fn every_column_reads_back_into_its_own_field() {
    let index = LibraryIndex::open(Path::new(":memory:")).unwrap();
    let row = full_row();
    index.upsert(&row).unwrap();
    assert_eq!(index.all(), std::slice::from_ref(&row));
    // Twin: the same row with two same-typed columns crossed is another row, so a crossed read fails above.
    let mut crossed = row.clone();
    crossed.manual_order = row.film.as_ref().and_then(|f| f.manual_order);
    crossed.film.as_mut().unwrap().manual_order = row.manual_order;
    assert_ne!(crossed, row);
    let mut swapped = row.clone();
    swapped.film.as_mut().unwrap().stock = row.film.as_ref().unwrap().camera_body.clone();
    swapped.film.as_mut().unwrap().camera_body = row.film.as_ref().unwrap().stock.clone();
    assert_ne!(swapped, row);

    // Dates are stored as seconds since 2001, as the Swift index stores them.
    let (imported, trashed): (f64, f64) = index
        .connection
        .query_row("SELECT imported_at, trashed_at FROM photos", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((imported, trashed), (812_000_002.0, 813_000_004.0));
    // Twin: the same instant in seconds since 1970 is not what the column holds.
    assert_ne!(imported, row.imported_at.unix_seconds());

    assert_eq!(index.all().iter().filter(|e| e.trashed_at.is_some()).count(), 1, "a trashed row is the ONI Trash's");
    index.set_passes(None, false, &row.path).unwrap();
    index.set_trashed(None, &row.path).unwrap();
    assert!(index.all().iter().all(|e| e.trashed_at.is_none()), "twin: restored, it leaves the ONI Trash's rows");
    let cleared = index.all().remove(0);
    assert_eq!((cleared.pass_of, cleared.leads_passes, cleared.trashed_at), (None, false, None));
    assert_eq!(cleared.film, row.film, "a write to one column leaves the roll alone");
}

#[test]
fn a_file_of_another_schema_is_never_opened_nor_written() {
    let scratch = Scratch::new("index-version");
    let path = scratch.path().join("index.sqlite");
    {
        let index = LibraryIndex::open(&path).unwrap();
        index.upsert(&Entry::new("/a", day1(), "a")).unwrap();
    }
    // Twin: reopened at the same version, the row is still there.
    assert_eq!(LibraryIndex::open(&path).unwrap().count(), 1);
    Connection::open(&path).unwrap().execute_batch("PRAGMA user_version = 99").unwrap();
    let written = std::fs::read(&path).unwrap();
    assert!(LibraryIndex::open(&path).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), written, "left as its build wrote it");
    let rows: i64 = Connection::open(&path).unwrap().query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1);
}

/// Another process of this schema may write the file: a write of ours meeting its lock waits.
#[test]
fn a_write_waits_for_the_other_apps_write() {
    let scratch = Scratch::new("index-busy");
    let path = scratch.path().join("index.sqlite");
    let index = LibraryIndex::open(&path).unwrap();
    let hold = |raw: Connection, held: std::sync::mpsc::Sender<()>| {
        std::thread::spawn(move || {
            raw.execute_batch("BEGIN IMMEDIATE; INSERT INTO photos (path, imported_at, fingerprint) VALUES ('/swift', 0, 's')").unwrap();
            held.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            raw.execute_batch("COMMIT").unwrap();
        })
    };
    let (held, taken) = std::sync::mpsc::channel();
    let other = hold(Connection::open(&path).unwrap(), held);
    taken.recv().unwrap();
    index.upsert(&Entry::new("/ours", day1(), "o")).unwrap();
    other.join().unwrap();
    assert_eq!(index.count(), 2);
    let check: String = Connection::open(&path).unwrap().query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(check, "ok");
    // Twin: with no busy handler, the same write is refused at once.
    let (held, taken) = std::sync::mpsc::channel();
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("DELETE FROM photos").unwrap();
    let other = hold(raw, held);
    taken.recv().unwrap();
    let bare = Connection::open(&path).unwrap();
    bare.busy_timeout(std::time::Duration::ZERO).unwrap();
    let refused = bare.execute("INSERT INTO photos (path, imported_at, fingerprint) VALUES ('/bare', 0, 'b')", []);
    other.join().unwrap();
    assert!(refused.is_err());
}

#[test]
fn the_trash_lists_a_triplet_once_whichever_folder_holds_it() {
    let index = LibraryIndex::open(Path::new(":memory:")).unwrap();
    let when = at(day1(), 1e7);
    let mut lead = Entry::new("/A/t-r.ARW", day1(), "r");
    lead.leads_passes = true;
    index.upsert(&lead).unwrap();
    for (path, print) in [("/A/t-g.ARW", "g"), ("/A/t-b.ARW", "b")] {
        let mut pass = Entry::new(path, day1(), print);
        pass.pass_of = Some("t-r.ARW".into());
        index.upsert(&pass).unwrap();
    }
    index.upsert(&Entry::new("/B/kept.RW2", day1(), "k")).unwrap();
    for path in ["/A/t-r.ARW", "/A/t-g.ARW", "/A/t-b.ARW"] {
        index.set_trashed(Some(when), path).unwrap();
    }
    let listed: Vec<String> = trashed(&index.all()).into_iter().map(|e| e.path).collect();
    assert_eq!(listed, ["/A/t-r.ARW"], "a triplet as its lead");

    // The lead restored while its passes' rows still carry the mark: no pass is listed alone.
    index.set_trashed(None, "/A/t-r.ARW").unwrap();
    assert!(trashed(&index.all()).is_empty());
    // Twin: cut on the trashed rows alone, the passes would stand in the trash without their lead.
    let alone: Vec<String> = trashed(&index.all().into_iter().filter(|e| e.trashed_at.is_some()).collect::<Vec<_>>()).into_iter().map(|e| e.path).collect();
    assert_eq!(alone.len(), 2, "{alone:?}");
}

#[test]
fn a_file_made_anew_dates_the_rebuild_and_a_plain_open_keeps_its_date() {
    let scratch = Scratch::new("rebuilt");
    let at = scratch.path().join("index.sqlite");
    let index = LibraryIndex::open(&at).unwrap();
    let made = index.rebuilt().expect("a file made here is dated");
    assert!(made.elapsed().unwrap() < std::time::Duration::from_secs(60));
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
    index.note_rebuilt(long_ago).unwrap();
    drop(index);
    // Twin: an open at the same version throws nothing away and keeps the date.
    let index = LibraryIndex::open(&at).unwrap();
    let kept = index.rebuilt().unwrap();
    assert!(kept.duration_since(long_ago).unwrap_or_default() < std::time::Duration::from_secs(1), "{kept:?}");
}
