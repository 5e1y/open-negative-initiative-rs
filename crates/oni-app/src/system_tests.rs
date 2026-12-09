//! The app's folders: a check's are its own, the platform's named in the system's two routes alone.

use oni_engine::system::caches;
use std::path::{Path, PathBuf};

/// A check's folders are stand-ins named after its run, and the
/// platform's own folders are named in the two routes alone.
#[test]
fn a_checks_folders_are_its_own_and_the_platforms_have_one_route() {
    let options = crate::app::Options::default();
    let run = std::process::id().to_string();
    let temp = std::env::temp_dir();
    for folder in [&options.support, &options.caches] {
        assert!(folder.starts_with(&temp) && folder.to_string_lossy().contains(&run), "{}", folder.display());
    }
    // Twin: the folder the app itself hands is not a stand-in.
    if std::env::var_os("ONI_CACHES").is_none() {
        assert!(!caches().starts_with(&temp), "{}", caches().display());
    }
    let platform = ["Library/Caches", "Library/Application Support", "LOCALAPPDATA", "\"APPDATA", "XDG_CACHE_HOME", "XDG_DATA_HOME"];
    let names = |text: &str| platform.iter().any(|p| text.contains(p));
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() { walk(&path, out) } else if path.extension().is_some_and(|e| e == "rs") { out.push(path) }
        }
    }
    let mut files = Vec::new();
    for app in ["oni-engine", "oni-app"] {
        walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(app).join("src"), &mut files);
    }
    let offenders: Vec<String> = files
        .iter()
        .filter(|f| !["system.rs", "system/tests.rs", "system_tests.rs", "timing.rs"].iter().any(|r| f.ends_with(r)))
        .filter(|f| names(&std::fs::read_to_string(f).unwrap()))
        .map(|f| f.display().to_string())
        .collect();
    assert!(files.len() > 50 && offenders.is_empty(), "{offenders:?}");
    // Twin: a hand-built caches path is refused.
    assert!(names("home().join(\"Library/Caches\")"));
}
