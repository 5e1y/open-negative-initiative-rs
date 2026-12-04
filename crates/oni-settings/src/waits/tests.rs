//! The trap counts the waits of the marked thread alone, once however deep each goes, under the flow running; a check
//! runs on a thread of its own, so the thread it marks is its own.

use super::*;
use crate::modes::ConversionMode;
use crate::settings::PipelineSettings;
use crate::sidecar;
use std::path::PathBuf;

/// A photo with no sidecar yet, in a folder of the check's own.
fn photo(check: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-waits-{check}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let photo = dir.join("A.tif");
    std::fs::write(&photo, b"a photo").unwrap();
    photo
}

/// A sidecar read on the marked thread is counted under its flow, and a flush once, its write, print and atomic file
/// inside it; the twin, the same read on another thread, is counted by neither. A release build counts nothing.
#[test]
fn a_sidecar_read_on_the_marked_thread_is_counted_and_one_on_another_thread_is_not() {
    let photo = photo("read");
    mark(Mode::Count);
    {
        let _flow = flow("open");
        sidecar::read(&photo, false).unwrap();
    }
    let mut edited = PipelineSettings::rest(ConversionMode::Negative, false);
    edited.geometry.angle = 1.5;
    assert_eq!(sidecar::flush(&edited, Some(&photo), None, true), None, "written");
    let counted = [Hit { flow: "open", wait: "sidecar::read", count: 1 }, Hit { flow: UNNAMED, wait: "sidecar::flush", count: 1 }];
    let expected = if cfg!(debug_assertions) { counted.to_vec() } else { Vec::new() };
    assert_eq!(hits(), expected);
    let elsewhere = photo.clone();
    let there = std::thread::spawn(move || {
        let _flow = flow("open");
        sidecar::read(&elsewhere, false).unwrap();
        hits()
    });
    assert_eq!(there.join().unwrap(), [], "twin: a thread never marked counts nothing");
    assert_eq!(hits(), expected, "twin: nor does its read reach the marked thread's count");
    if cfg!(debug_assertions) {
        assert_eq!(said(), ["interface thread waits · open: sidecar::read 1", "interface thread waits · no flow named: sidecar::flush 1"]);
    }
    let _ = std::fs::remove_dir_all(photo.parent().unwrap());
}

/// Marked strict, the thread's first wait panics naming it and its flow; the twin, marked to count, counts it.
#[test]
fn a_strict_thread_panics_on_a_wait_and_a_counting_one_counts_it() {
    mark(Mode::Strict);
    let caught = std::panic::catch_unwind(|| {
        let _flow = flow("quit");
        drop(wait("sidecar::flush"));
    });
    let said = caught.as_ref().err().and_then(|p| p.downcast_ref::<String>().cloned());
    if cfg!(debug_assertions) {
        assert_eq!(said.as_deref(), Some("the interface thread waits on sidecar::flush in quit"));
    } else {
        assert!(caught.is_ok(), "a release build has no trap");
    }
    mark(Mode::Count);
    drop(wait("sidecar::flush"));
    assert_eq!(hits().len(), usize::from(cfg!(debug_assertions)), "twin: counted, after the panic left no wait under way");
}
