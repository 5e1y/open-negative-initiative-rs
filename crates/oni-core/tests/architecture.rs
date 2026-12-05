//! The workspace's shape: no source file past `LIMIT` lines, so each stays one part an agent reads
//! whole, no more wide lines than today, and no wait for the engine in the interface's controller.

use std::path::{Path, PathBuf};

const LIMIT: usize = 400;

/// A Rust line past this many characters is hard to read whole.
const WIDE: usize = 200;

/// Rust lines past `WIDE` today: a count that only falls, never a target.
const WIDE_LINES: usize = 34;

/// Every source file under `crates/`, as its path from `root` and its text.
fn sources(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root.join("crates")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                // The 2.5D lab is a sandbox of specimen sheets, never built into the app.
                if name != "target" && name != "libraw" && !path.ends_with("oni-ui/lab") {
                    stack.push(path);
                }
                continue;
            }
            if !["rs", "slint", "wgsl"].iter().any(|e| path.extension().is_some_and(|x| x == *e)) {
                continue;
            }
            let rel = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push((rel, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
    out
}

/// Each source file under `crates/` past `LIMIT`, with its line count.
fn breaches(root: &Path) -> Vec<(String, usize)> {
    let mut out: Vec<_> = sources(root)
        .into_iter()
        .map(|(rel, text)| (rel, text.lines().count()))
        .filter(|(_, lines)| *lines > LIMIT)
        .collect();
    out.sort();
    out
}

/// The Rust lines under `crates/` past `WIDE` characters.
fn wide_lines(root: &Path) -> usize {
    sources(root).iter().filter(|(rel, _)| rel.ends_with(".rs")).flat_map(|(_, text)| text.lines()).filter(|l| l.chars().count() > WIDE).count()
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn no_source_file_runs_past_the_limit() {
    let found = breaches(&workspace());
    assert!(found.is_empty(), "split these into one file per part: {found:?}");
}

#[test]
fn twin_a_file_past_the_limit_is_caught() {
    let root = std::env::temp_dir().join(format!("oni-architecture-{}", std::process::id()));
    let dir = root.join("crates/demo/src");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("long.rs"), "// line\n".repeat(LIMIT + 1)).unwrap();
    std::fs::write(dir.join("short.rs"), "// line\n".repeat(LIMIT)).unwrap();
    assert_eq!(breaches(&root), [("crates/demo/src/long.rs".to_string(), LIMIT + 1)]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn no_more_lines_run_past_the_width_than_today() {
    let found = wide_lines(&workspace());
    assert!(found <= WIDE_LINES, "{found} lines past {WIDE} characters, {WIDE_LINES} at most: break the new ones");
    assert!(found >= WIDE_LINES, "{found} lines past {WIDE} characters: lower WIDE_LINES to it");
}

#[test]
fn twin_a_line_past_the_width_is_counted() {
    let root = std::env::temp_dir().join(format!("oni-architecture-wide-{}", std::process::id()));
    let dir = root.join("crates/demo/src");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("wide.rs"), format!("{}\n{}\n", "x".repeat(WIDE + 1), "x".repeat(WIDE))).unwrap();
    assert_eq!(wide_lines(&root), 1);
    let _ = std::fs::remove_dir_all(&root);
}

/// Each line of the controller, outside its tests, that uses its engine other than to hand a clone away: the
/// interface thread would wait for a render that may wait, the engine in hand, at the door a resize keeps it holding.
fn engine_waits(root: &Path) -> Vec<(String, usize)> {
    let mut out: Vec<_> = sources(root)
        .into_iter()
        .filter(|(rel, _)| rel.starts_with("crates/oni-app/src/app/") && rel.ends_with(".rs") && !rel.ends_with("tests.rs"))
        .flat_map(|(rel, text)| {
            let waits = |l: &str| l.split(".engine.").skip(1).any(|after| !after.starts_with("clone()") || after["clone()".len()..].starts_with('.'));
            text.lines().enumerate().filter(|(_, l)| waits(l)).map(|(i, _)| (rel.clone(), i + 1)).collect::<Vec<_>>()
        })
        .collect();
    out.sort();
    out
}

#[test]
fn the_controller_hands_its_engine_to_other_threads_alone() {
    let found = engine_waits(&workspace());
    assert!(found.is_empty(), "the interface thread waits for the engine here: hand a clone to a thread: {found:?}");
}

#[test]
fn twin_a_wait_on_the_controllers_engine_is_caught() {
    let root = std::env::temp_dir().join(format!("oni-architecture-engine-{}", std::process::id()));
    let dir = root.join("crates/oni-app/src/app");
    std::fs::create_dir_all(&dir).unwrap();
    let lines = ["self.engine.lock();", "c.engine.apart();", "let e = self.engine.clone().lock();", "let e = self.engine.clone();"];
    std::fs::write(dir.join("gestures.rs"), lines.join("\n")).unwrap();
    std::fs::write(dir.join("gestures_tests.rs"), lines.join("\n")).unwrap();
    let file = "crates/oni-app/src/app/gestures.rs".to_string();
    assert_eq!(engine_waits(&root), [(file.clone(), 1), (file.clone(), 2), (file, 3)]);
    let _ = std::fs::remove_dir_all(&root);
}
