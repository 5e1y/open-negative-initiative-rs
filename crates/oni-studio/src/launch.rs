//! What a launch does before the window, as the app's: the studio's own folders, the log, the support folder brought up
//! to date, then off this thread the decodes' disk and the sweep of sidecars of an earlier format.

use oni_engine::migration::{self, Brought};
use std::path::PathBuf;

/// A folder the environment names, else the app's own; named back in the environment, so every engine call reading
/// `system::support` or `system::caches` reaches the same one.
fn folder(var: &str, own: fn() -> PathBuf) -> PathBuf {
    let dir = own();
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: at launch, before the studio starts any thread that reads the environment.
    unsafe { std::env::set_var(var, &dir) };
    dir
}

/// The support and caches folders, and what the support folder's migration left.
pub fn folders() -> (PathBuf, PathBuf, Brought) {
    let (support, caches) = (folder("ONI_SUPPORT", oni_engine::system::support), folder("ONI_CACHES", oni_engine::system::caches));
    let support = crate::diagnostic::logged(support);
    // Before anything reads a support file: those whose shape changed are brought up to date once.
    let brought = migration::support(&support);
    let swept = support.clone();
    std::thread::spawn(move || {
        oni_decode::cache::keep_in(oni_engine::system::caches().join("Decodes"), oni_engine::system::DECODES_KEPT);
        // A sidecar of an earlier format asks its original for the camera matrix and the scan size.
        migration::facts::install(&swept);
        migration::facts::sweep(&swept, &oni_library::index::LibraryIndex::default_path(&oni_engine::system::caches()));
    });
    (support, caches, brought)
}
