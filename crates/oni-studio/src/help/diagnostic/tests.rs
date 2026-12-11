use super::*;
use std::fs::File;

#[test]
fn the_console_reads_only_what_came_and_keeps_the_last_lines() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("oni-console-tail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("oni.log");
    let mut file = File::create(&log).unwrap();
    for i in 0..LINES + 50 {
        writeln!(file, "line {i}").unwrap();
    }
    write!(file, "half").unwrap();
    let mut tail = Tail::default();
    assert!(tail.follow(&log));
    let text = tail.text();
    assert_eq!(text.lines().count(), LINES);
    assert!(text.starts_with("line 50\n") && text.ends_with(&format!("line {}", LINES + 49)), "a line half written waits");
    assert!(!tail.follow(&log), "nothing new, nothing to lay out again");
    writeln!(file, " done").unwrap();
    assert!(tail.follow(&log));
    assert!(tail.text().ends_with("\nhalf done"));
    // Twin: a log started again from nothing is read from its start, not from the old offset.
    std::fs::write(&log, "fresh\n").unwrap();
    assert!(tail.follow(&log));
    assert_eq!(tail.text(), "fresh");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_first_read_of_a_long_log_starts_near_its_end_on_a_whole_line() {
    let dir = std::env::temp_dir().join(format!("oni-console-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("oni.log");
    let line = format!("{}\n", "x".repeat(99));
    std::fs::write(&log, line.repeat((3 * FIRST_READ / 100) as usize)).unwrap();
    let mut tail = Tail::default();
    assert!(tail.follow(&log));
    assert_eq!(tail.lines.len(), LINES);
    assert!(tail.lines.iter().all(|l| l.len() == 99), "no line cut at the read's start");
    // Twin: the read started inside a line, whose cut end alone would be 75 characters.
    let start = std::fs::metadata(&log).unwrap().len() - FIRST_READ;
    assert_eq!(100 - start % 100, 76);
    let _ = std::fs::remove_dir_all(&dir);
}
