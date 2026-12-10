//! What a launch does before the window, as the app's: the studio's own folders, the log, the support folder brought up
//! to date, then off this thread the decodes' disk and the sweep of sidecars of an earlier format.

use crate::instance::{self, Held, Instance};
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

/// The support and caches folders, the lock held on the support folder, and what its migration left; none when another
/// launch holds the folder, which is told.
pub fn folders() -> Option<(PathBuf, PathBuf, Option<Instance>, Brought)> {
    let (support, caches) = (folder("ONI_SUPPORT", oni_engine::system::support), folder("ONI_CACHES", oni_engine::system::caches));
    // Before any write, the log included: a second launch on the same folder leaves it as it is.
    let instance = match instance::hold(&support) {
        Held::Mine(instance) => Some(instance),
        Held::Elsewhere => {
            instance::refused(&support);
            return None;
        }
        Held::Unknown(e) => {
            oni_engine::timing::line(&format!("no instance lock in the support folder ({e})"));
            None
        }
    };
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
    Some((support, caches, instance, brought))
}

/// A scripted run shows no icon in the Dock: the flows launch a dozen at once behind the person's work.
pub fn unseen() {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        NSApplication::sharedApplication(mtm).setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}
