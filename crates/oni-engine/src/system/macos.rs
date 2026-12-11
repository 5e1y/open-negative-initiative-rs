//! The system's calls on macOS: the file dialogs, the Finder, NSWorkspace and the Trash.

use std::io;
use std::path::{Path, PathBuf};

pub fn reveal(path: &Path) {
    let mut open = std::process::Command::new("/usr/bin/open");
    open.arg("-R").arg(path);
    let _ = super::launched(open);
}

pub fn reveal_all(paths: &[PathBuf]) {
    use objc2_foundation::{NSArray, NSString, NSURL};
    let urls: Vec<_> = paths.iter().map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()))).collect();
    objc2_app_kit::NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&urls));
}

pub fn open_url(url: &str) {
    let mut open = std::process::Command::new("/usr/bin/open");
    open.arg(url);
    let _ = super::launched(open);
}

pub fn show_folder(path: &Path) {
    let mut open = std::process::Command::new("/usr/bin/open");
    open.arg(path);
    let _ = super::launched(open);
}

pub fn trash(path: &Path) -> io::Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| io::Error::other(e.localizedDescription().to_string()))
}
