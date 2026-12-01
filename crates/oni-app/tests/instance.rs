//! A second launch on a support folder another process holds writes nothing there, and says so.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-instance-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("support")).unwrap();
    std::fs::create_dir_all(dir.join("caches")).unwrap();
    dir
}

/// The app as a hand would launch it, on the check's own folders, behind the other windows.
fn launch(root: &Path) -> Child {
    command(root).spawn().unwrap()
}

fn command(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oni"));
    command
        .env_remove("ONI_WGPU_BACKEND")
        .env("ONI_SUPPORT", root.join("support"))
        .env("ONI_CACHES", root.join("caches"))
        .env("ONI_INDEX", root.join("caches/index.sqlite"))
        .env("ONI_BACKGROUND", "1")
        .env("ONI_LANGUAGE", "en")
        .env_remove("ONI_RAW_DIR")
        .env_remove("ONI_BENCH")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// Every file under `dir` with its bytes and its modification date; the lock by its length alone, as
/// Windows refuses any read of a file another handle locks.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>, SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path.clone());
                out.push((path, Vec::new(), SystemTime::UNIX_EPOCH));
            } else {
                let metadata = entry.metadata().unwrap();
                let bytes = if path.file_name() == Some(std::ffi::OsStr::new(oni_app::instance::FILE)) {
                    metadata.len().to_le_bytes().to_vec()
                } else {
                    std::fs::read(&path).unwrap()
                };
                out.push((path.clone(), bytes, metadata.modified().unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// The launch's end, or none once `until` holds; past `limit`, its log and its stderr say where it stood.
fn waited(child: &mut Child, root: &Path, until: impl Fn() -> bool, limit: Duration) -> Option<std::process::ExitStatus> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        if until() {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    let mut said = String::new();
    let _ = child.stderr.take().map(|mut e| std::io::Read::read_to_string(&mut e, &mut said));
    let log = std::fs::read_to_string(root.join("support/Logs/oni.log")).unwrap_or_default();
    panic!("the launch neither ended nor went on within {limit:?}\n--- log\n{log}--- stderr\n{said}");
}

#[test]
fn a_second_instance_does_not_write() {
    let root = scratch("second");
    let support = root.join("support");
    std::fs::write(support.join("favourites.json"), br#"{"version":1,"paths":["\/Scans"]}"#).unwrap();
    std::fs::write(support.join("preferences.json"), br#"{"openedFolder": "/Scans"}"#).unwrap();
    std::fs::write(support.join("projects.json"), br#"{"projects":[],"version":1}"#).unwrap();
    let first = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(support.join("instance.lock")).unwrap();
    first.try_lock().unwrap();
    let (support_before, caches_before) = (snapshot(&support), snapshot(&root.join("caches")));
    let mut second = launch(&root);
    let status = waited(&mut second, &root, || false, Duration::from_secs(60)).unwrap();
    let mut said = String::new();
    std::io::Read::read_to_string(&mut second.stderr.take().unwrap(), &mut said).unwrap();
    assert_eq!(status.code(), Some(2), "{said}");
    assert!(said.contains("already open"), "{said}");
    assert!(!said.contains(&support.display().to_string()) && !said.contains("instance.lock"), "the line names the folder: {said}");
    assert_eq!(snapshot(&support), support_before, "the support folder is as it was");
    assert_eq!(snapshot(&root.join("caches")), caches_before, "the caches are as they were");
    // Twin: once the first lets go, the same launch goes on and writes its log.
    drop(first);
    let log = support.join("Logs/oni.log");
    let mut alone = launch(&root);
    let ended = waited(&mut alone, &root, || log.exists(), Duration::from_secs(60));
    let _ = alone.kill();
    let _ = alone.wait();
    assert!(ended.is_none() && log.exists(), "the launch alone went on: {ended:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_start_that_fails_writes_its_cause_to_the_log_and_ends() {
    let root = scratch("fatal");
    let log = root.join("support/Logs/oni.log");
    // A backend this system lacks: no adapter answers, as on a PC whose driver refuses the device.
    let mut failing = command(&root).env("ONI_WGPU_BACKEND", if cfg!(windows) { "metal" } else { "dx12" }).spawn().unwrap();
    let status = waited(&mut failing, &root, || false, Duration::from_secs(60)).unwrap();
    let written = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(status.code(), Some(1), "{written}");
    assert!(written.contains("fatal: no GPU adapter"), "{written}");
    // Twin: on the system's own backend the same launch passes the device and goes on.
    let _ = std::fs::remove_file(&log);
    let mut alone = command(&root).spawn().unwrap();
    let opened = || std::fs::read_to_string(&log).is_ok_and(|l| l.contains("GPU: "));
    let ended = waited(&mut alone, &root, opened, Duration::from_secs(60));
    let _ = alone.kill();
    let _ = alone.wait();
    let written = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(ended.is_none() && !written.contains("fatal:"), "{ended:?}: {written}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A person's `WGPU_BACKEND` and `SLINT_BACKEND`, set for another project, move neither engine: the app starts on its
/// system's own backend and on femtovg over wgpu; twin, `ONI_WGPU_BACKEND` alone moves the backend.
#[test]
fn a_persons_engine_variables_choose_neither_engine() {
    let root = scratch("engines");
    let log = root.join("support/Logs/oni.log");
    let own = if cfg!(windows) { "Dx12" } else { "Metal" };
    let mut started = command(&root).env("WGPU_BACKEND", "gl").env("SLINT_BACKEND", "qt").spawn().unwrap();
    let drawn = || std::fs::read_to_string(&log).is_ok_and(|l| l.contains("Slint backend:") || l.contains("no wgpu renderer"));
    let ended = waited(&mut started, &root, drawn, Duration::from_secs(60));
    let _ = started.kill();
    let _ = started.wait();
    let written = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(ended.is_none(), "{ended:?}: {written}");
    assert!(written.lines().any(|l| l.contains("GPU: ") && l.contains(&format!("({own},"))), "the system's own backend: {written}");
    // Slint keeps a software adapter (WARP, lavapipe) off its wgpu renderer unless `SLINT_WGPU_CPU` is set: there the
    // app asks femtovg over wgpu all the same and reads its canvas back, as on a PC with no GPU.
    let software = written.lines().any(|l| l.contains("GPU: ") && l.contains(", Cpu,"));
    let renderer = if software { "no wgpu renderer (WGPU 30.x rendering was required" } else { "Slint backend: femtovg-wgpu" };
    assert!(written.contains(renderer), "femtovg over wgpu, {renderer:?}: {written}");
    // Twin: ONI's own variable names another backend, one this system lacks, and no adapter answers.
    let _ = std::fs::remove_file(&log);
    let mut named = command(&root).env("ONI_WGPU_BACKEND", if cfg!(windows) { "metal" } else { "dx12" }).spawn().unwrap();
    let status = waited(&mut named, &root, || false, Duration::from_secs(60)).unwrap();
    assert_eq!(status.code(), Some(1), "{}", std::fs::read_to_string(&log).unwrap_or_default());
    let _ = std::fs::remove_dir_all(&root);
}
