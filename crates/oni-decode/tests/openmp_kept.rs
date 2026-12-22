//! OpenMP's runtime outlives the threads that read files: on a phone it frees LibRaw's locks when the last of them ends,
//! and the next file read crashes. A thread of ours, asleep, is what keeps it.
#![cfg(target_os = "linux")]

/// The threads of this process that hold the runtime standing.
fn keepers() -> usize {
    let tasks = std::fs::read_dir("/proc/self/task").expect("this process's threads");
    tasks.flatten().filter(|t| std::fs::read_to_string(t.path().join("comm")).is_ok_and(|n| n.trim() == "oni-openmp")).count()
}

#[test]
fn the_runtime_stands_once_every_reading_thread_has_ended() {
    let file = std::env::temp_dir().join(format!("oni-openmp-{}.nef", std::process::id()));
    std::fs::write(&file, [0u8; 64]).expect("a file no decoder reads");
    // Twin: nothing keeps it before a file is read.
    assert_eq!(keepers(), 0);
    for _ in 0..3 {
        let read = file.clone();
        assert_eq!(std::thread::spawn(move || oni_decode::full_size(&read)).join().expect("a reading thread"), None);
        assert_eq!(keepers(), 1);
    }
    let _ = std::fs::remove_file(&file);
}
