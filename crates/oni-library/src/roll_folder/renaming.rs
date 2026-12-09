//! A folder named anew on the disk, never over an item there, even one arriving after a look, as `rename(2)` replaces an
//! empty folder; a change of a letter's case alone renames the one item.

use super::carry::{rename_new, retried};
use crate::names::Platform;
use std::io;
use std::path::Path;

/// `from` named `to` on the disk: refused when an item lies at `to`, unless it is `from` under another case.
pub fn rename_folder(from: &str, to: &str) -> io::Result<()> {
    if same_item(from, to) {
        let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
        return retried(Path::new(from), Path::new(to), &rename, &std::thread::sleep, Platform::THIS);
    }
    rename_new(Path::new(from), Path::new(to))
}

/// Whether two paths name one item, as a rename changing only a letter's case finds on macOS; a link at `b` pointing
/// to `a` is an item of its own, never replaced.
fn same_item(a: &str, b: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (std::fs::symlink_metadata(a), std::fs::symlink_metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    // Off Unix both paths resolve to the one spelling on disk when they name one item.
    #[cfg(not(unix))]
    if let (Ok(x), Ok(y)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return x == y;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_never_replaces_a_folder_made_meanwhile() {
        let root = std::env::temp_dir().join(format!("oni-rename-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (from, to) = (root.join("Roll 3"), root.join("Portra"));
        let (a, b) = (from.to_string_lossy().into_owned(), to.to_string_lossy().into_owned());
        // Another app makes an empty folder of the name between the look and the rename.
        std::fs::create_dir_all(&from).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        let refused = rename_folder(&a, &b).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
        assert!(from.is_dir() && to.is_dir(), "both folders stay");
        // Twin: a plain rename takes the empty folder's place, which the guard exists to refuse.
        if cfg!(unix) {
            std::fs::rename(&from, &to).unwrap();
            assert!(!from.exists() && to.is_dir());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_named_as_the_target_is_never_replaced() {
        let root = std::env::temp_dir().join(format!("oni-rename-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (from, link) = (root.join("Scans"), root.join("Portra"));
        std::fs::create_dir_all(&from).unwrap();
        std::os::unix::fs::symlink(&from, &link).unwrap();
        let (a, b) = (from.to_string_lossy().into_owned(), link.to_string_lossy().into_owned());
        assert_eq!(rename_folder(&a, &b).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink() && from.is_dir(), "the link and the folder stay");
        // Twin: followed, the link reads as the folder's own inode, which took it for a change of case and replaced it.
        use std::os::unix::fs::MetadataExt;
        assert_eq!(std::fs::metadata(&a).unwrap().ino(), std::fs::metadata(&b).unwrap().ino());
        let _ = std::fs::remove_dir_all(&root);
    }
}
