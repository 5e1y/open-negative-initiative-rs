use super::*;

/// A request unanswered past the floor is one block written once, its end written once; the twin, a request
/// answered within the floor, is none, however long no timer ran. One test, as the store is the process's own.
#[test]
fn a_request_unanswered_past_the_floor_counts_one_block() {
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    answer(t0, "the gallery".into());
    let before = blocks();
    // Asked and answered at once, ten seconds apart: a thread at rest answers, it is not blocked.
    for second in 0..10 {
        assert_eq!(check(at(1000 * second), || answer(at(1000 * second + 5), "the gallery".into())), None, "twin: an answer in time");
    }
    assert_eq!(blocks(), before, "an answering thread is no block");
    let asked = at(20_000);
    assert_eq!(check(asked, || {}), None, "asked, not yet late");
    assert!(check(asked + Duration::from_millis(500), || panic!("one request at a time")).is_some());
    assert!(check(asked + Duration::from_millis(900), || {}).is_some(), "still the same block");
    assert_eq!(blocks(), before + 1, "one block, however long it lasts");
    answer(asked + Duration::from_millis(950), "the editor".into());
    assert_eq!(check(asked + Duration::from_millis(1000), || {}), None, "recovered");
    // A thread resting in its event loop that the system wakes late, as App Nap does, is no block; woken, its
    // request is timed from the wake, and a busy thread past the floor is one again.
    let napping = at(30_000);
    answer(at(21_005), "the editor".into());
    assert_eq!(check(napping, || {}), None);
    rest(false, napping);
    RESTING.store(true, Ordering::SeqCst);
    assert_eq!(check(napping + Duration::from_secs(30), || {}), None, "a thread at rest is not blocked");
    assert_eq!(blocks(), before + 1);
    let woke = napping + Duration::from_secs(31);
    rest(false, woke);
    assert_eq!(check(woke + Duration::from_millis(100), || {}), None, "its wait so far was the system's");
    assert!(check(woke + Duration::from_millis(500), || {}).is_some(), "twin: busy past the floor once woken");
    assert_eq!(blocks(), before + 2);
    rest(true, woke + Duration::from_millis(600));
    assert_eq!(check(woke + Duration::from_millis(700), || {}), None, "about to wait, it answers");
    assert!(footprint().is_none_or(|b| b > 1_000_000), "a footprint in bytes");
    // A run-loop turn past `SLOW_TURN` is a hitch, timed whole; the twin, a turn of 50 ms, is none.
    let turn = woke + Duration::from_secs(10);
    rest(false, turn);
    assert_eq!(rest(true, turn + Duration::from_millis(150)), Some(Duration::from_millis(150)));
    rest(false, turn + Duration::from_millis(200));
    assert_eq!(rest(true, turn + Duration::from_millis(250)), None, "twin: a short turn");
    // A turn a block was written for is that block, written once.
    let held = turn + Duration::from_secs(1);
    rest(false, held);
    assert_eq!(check(held, || {}), None);
    assert!(check(held + Duration::from_millis(500), || {}).is_some());
    assert_eq!(rest(true, held + Duration::from_millis(600)), None, "its block's lines say it");
    assert_eq!(check(held + Duration::from_millis(700), || {}), None);
    assert_eq!(blocks(), before + 3);
}

/// The main thread's heaviest path, innermost first, its lighter branch and the next thread left out;
/// the twin, a report whose call graph holds no thread, as a process gone before its sample, reads none.
#[test]
fn a_sample_report_gives_the_main_threads_heaviest_path() {
    let report = concat!(
        "Call graph:\n    2290 Thread_1   DispatchQueue_1: com.apple.main-thread  (serial)\n",
        "    + 2290 start  (in dyld) + 6992  [0x1]\n    +   2290 main  (in oni) + 52  [0x2]\n",
        "    +     2288 mach_msg  (in libsystem_kernel.dylib) + 24  [0x3]\n    +     2 other_branch  (in oni) + 1  [0x4]\n",
        "    2290 Thread_2: log\n    + 2290 thread_start  (in libsystem_pthread.dylib) + 8  [0x5]\n",
    );
    assert_eq!(main_thread_frames(report), ["mach_msg (libsystem_kernel.dylib)", "main (oni)", "start (dyld)"]);
    let gone = "Call graph:\n\nTotal number in stack (recursive counted multiple, when >=5):\n";
    assert!(main_thread_frames(gone).is_empty(), "twin: no thread, no frames");
}

/// Two real captures cut short, the main thread named `main` in one and by the main queue in the other: both give
/// its path down to AppKit's loop. The twin, the main queue's name looked for, finds no thread in the first.
#[test]
fn a_sample_report_names_the_main_thread_either_way() {
    let named = include_str!("../../../tests/fixtures/sample-main-named.txt");
    let queued = include_str!("../../../tests/fixtures/sample-main-queue.txt");
    for report in [named, queued] {
        let frames = main_thread_frames(report);
        assert_eq!(frames.len(), 12, "{frames:?}");
        assert_eq!(frames[0], "-[NSApplication run] (AppKit)");
        assert_eq!(frames[10..], ["main (oni)", "start (dyld)"]);
    }
    let by_queue = |report: &str| heaviest_path(report.lines().skip_while(|l| !l.contains("com.apple.main-thread")).skip(1));
    assert_eq!(by_queue(queued), main_thread_frames(queued));
    assert!(by_queue(named).is_empty(), "twin: the main queue's name alone misses a main thread named `main`");
}
