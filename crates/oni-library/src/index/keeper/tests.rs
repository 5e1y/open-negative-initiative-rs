use super::*;
use crate::Entry;
use crate::scratch::Scratch;
use oni_settings::{Date, Medal};
use rusqlite::Connection;
use std::time::{Duration, Instant};

/// How long another hand holds the file's write lock: well under the index's `BUSY`, well over a post.
const HELD: Duration = Duration::from_millis(400);

fn label(keeper: &Keeper, path: &'static str) -> Option<Medal> {
    keeper.run(move |index| index.and_then(|i| i.row(path)).map(|r| r.label)).flatten()
}

#[test]
fn a_write_handed_while_another_holds_the_file_returns_at_once_and_lands_once_it_is_let_go() {
    let scratch = Scratch::new("keeper-held");
    let at = scratch.path().join("index.sqlite");
    let own = LibraryIndex::open(&at).unwrap();
    own.upsert(&Entry::new("/r/A.tif", Date::since_reference_date(8e8), "a")).unwrap();
    let keeper = Keeper::open(at.clone());
    assert_eq!(label(&keeper, "/r/A.tif"), Some(Medal::None), "the keeper reads the file");

    // Another hand holds the file's write lock, as a folder's read inside its transaction does.
    let holder = Connection::open(&at).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let asked = Instant::now();
    keeper.post(|index| index.unwrap().set_label(Medal::Gold, "/r/A.tif").unwrap());
    let handed = asked.elapsed();
    assert!(handed < Duration::from_millis(50), "the hand-over waits on nothing: {handed:?}");
    std::thread::sleep(HELD);
    assert!(keeper.busy(Duration::MAX), "the write waits for the file");
    assert_eq!(own.row("/r/A.tif").unwrap().label, Medal::None);
    holder.execute_batch("COMMIT").unwrap();
    keeper.settled();
    assert!(!keeper.busy(Duration::MAX));
    assert_eq!(own.row("/r/A.tif").unwrap().label, Medal::Gold, "the write lands once the file is let go");

    // Twin: the same write made on the caller's own connection waits as long as the file is held.
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    let letting = std::thread::spawn(move || {
        std::thread::sleep(HELD);
        holder.execute_batch("COMMIT").unwrap();
    });
    let asked = Instant::now();
    own.set_label(Medal::Silver, "/r/A.tif").unwrap();
    let waited = asked.elapsed();
    letting.join().unwrap();
    assert!(waited >= HELD - Duration::from_millis(50), "twin: the write on the caller's thread waits for the file, {waited:?}");
}

#[test]
fn jobs_run_in_the_order_handed_and_a_read_answers_what_was_handed_before_it() {
    let keeper = Keeper::open(PathBuf::from(":memory:"));
    keeper.post(|index| index.unwrap().upsert(&Entry::new("/r/A.tif", Date::since_reference_date(8e8), "a")).unwrap());
    keeper.post(|index| index.unwrap().set_label(Medal::Gold, "/r/A.tif").unwrap());
    let between = label(&keeper, "/r/A.tif");
    keeper.post(|index| index.unwrap().set_label(Medal::Bronze, "/r/A.tif").unwrap());
    keeper.post(|index| index.unwrap().set_label(Medal::Silver, "/r/A.tif").unwrap());
    // Twin: a read handed between two writes reads the first alone, so the order is what the answers show.
    assert_eq!((between, label(&keeper, "/r/A.tif")), (Some(Medal::Gold), Some(Medal::Silver)));
}

#[test]
fn a_worker_settled_reads_every_write_handed_before_it() {
    let scratch = Scratch::new("keeper-settled");
    let at = scratch.path().join("index.sqlite");
    let own = LibraryIndex::open(&at).unwrap();
    let keeper = Keeper::open(at);
    keeper.post(|index| {
        std::thread::sleep(Duration::from_millis(150));
        index.unwrap().upsert(&Entry::new("/r/A.tif", Date::since_reference_date(8e8), "a")).unwrap();
    });
    // Twin: read at once, the write handed is not there yet.
    assert!(own.row("/r/A.tif").is_none());
    keeper.settled();
    assert!(own.row("/r/A.tif").is_some(), "settled, a worker's own connection reads what was handed before");
}

#[test]
fn a_job_that_panics_loses_its_own_work_alone() {
    let keeper = Keeper::open(PathBuf::from(":memory:"));
    keeper.post(|index| index.unwrap().upsert(&Entry::new("/r/A.tif", Date::since_reference_date(8e8), "a")).unwrap());
    keeper.post(|_| panic!("a job's own fault"));
    keeper.post(|index| index.unwrap().set_label(Medal::Gold, "/r/A.tif").unwrap());
    assert_eq!(label(&keeper, "/r/A.tif"), Some(Medal::Gold));
    assert!(keeper.run(|_| -> () { panic!("an answer never given") }).is_none(), "a job that panics answers nothing");
    keeper.settled();
    assert!(!keeper.busy(Duration::MAX));
}

#[test]
fn a_drain_lets_go_a_job_stuck_past_its_silence_and_waits_for_one_that_runs() {
    let line: Line<()> = Line::open("stuck", || ());
    let stuck = Duration::from_millis(600);
    line.post(move |_| std::thread::sleep(stuck));
    let silent = Duration::from_millis(150);
    let asked = Instant::now();
    line.drain(silent);
    let drained = asked.elapsed();
    assert!(drained >= silent && drained < stuck, "the drain lets go a job running past its silence: {drained:?}");
    assert!(!line.busy(silent) && line.busy(Duration::MAX), "a job past its silence is busy for none but an endless wait");
    // Twin: settled waits for the same job to end.
    line.settled();
    assert!(asked.elapsed() >= stuck, "twin: settled waits for the job, {:?}", asked.elapsed());
    assert!(!line.busy(Duration::MAX));
}
