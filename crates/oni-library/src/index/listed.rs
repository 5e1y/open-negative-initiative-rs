//! The paths an index file lists, whatever its schema: the only list of a person's photos an older
//! build may have left, read without writing anything into it.

use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// Every `photos.path` of the index at `file`, opened read-only; none when it does not open.
pub fn listed(file: &Path) -> Vec<String> {
    let Ok(connection) = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { return Vec::new() };
    let Ok(mut statement) = connection.prepare("SELECT path FROM photos") else { return Vec::new() };
    statement.query_map([], |row| row.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// The folders of every index file in `caches` holding a photo with a sidecar, out of the ONI Trash:
/// those ONI converted, as each build recorded them; read-only, a file that does not open naming none.
pub fn converted(caches: &Path) -> Vec<String> {
    let query = "SELECT p.path FROM photos p JOIN stamps s ON s.path = p.path WHERE s.sidecar IS NOT NULL AND p.trashed_at IS NULL";
    let mut folders = std::collections::BTreeSet::new();
    for file in files(caches) {
        let Ok(connection) = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { continue };
        let Ok(mut statement) = connection.prepare(query) else { continue };
        let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else { continue };
        folders.extend(rows.flatten().map(|p| crate::paths::parent(&p)));
    }
    folders.into_iter().collect()
}

/// Every index file of the caches folder: `index.sqlite` and each `index-<schema>.sqlite`.
pub fn files(caches: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(caches) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("index") && n.ends_with(".sqlite")))
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_lists_its_paths_and_is_left_as_it_was() {
        let dir = std::env::temp_dir().join(format!("oni-index-listed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("index.sqlite");
        let c = Connection::open(&file).unwrap();
        c.execute_batch("CREATE TABLE photos (path TEXT); INSERT INTO photos VALUES ('/a/1.NEF'), ('/b/2.NEF');").unwrap();
        drop(c);
        let before = std::fs::read(&file).unwrap();
        assert_eq!(listed(&file), ["/a/1.NEF", "/b/2.NEF"]);
        assert_eq!(std::fs::read(&file).unwrap(), before, "read-only");
        std::fs::write(dir.join("index-10.sqlite"), b"").unwrap();
        std::fs::write(dir.join("thumbnails.db"), b"").unwrap();
        assert_eq!(files(&dir), [dir.join("index-10.sqlite"), file.clone()]);
        // Twin: a file that is no index lists nothing.
        assert!(listed(&dir.join("index-10.sqlite")).is_empty());
        assert!(converted(&dir).is_empty(), "an index of no stamps names no folder converted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_is_converted_where_a_photo_kept_a_sidecar_outside_the_trash() {
        let dir = std::env::temp_dir().join(format!("oni-index-converted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let c = Connection::open(dir.join("index-15.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE photos (path TEXT, trashed_at REAL); CREATE TABLE stamps (path TEXT, sidecar REAL);
            INSERT INTO photos VALUES ('/Scans/Roll 3/a.NEF', NULL), ('/Scans/Roll 3/b.NEF', NULL), ('/Downloads/c.jpg', NULL), ('/Old/d.NEF', 8e8);
            INSERT INTO stamps VALUES ('/Scans/Roll 3/a.NEF', 8e8), ('/Scans/Roll 3/b.NEF', NULL), ('/Downloads/c.jpg', NULL), ('/Old/d.NEF', 8e8);",
        )
        .unwrap();
        drop(c);
        assert_eq!(converted(&dir), ["/Scans/Roll 3"]);
        // Twin: every folder the index lists, the one merely opened and the trashed one too.
        let mut all: Vec<String> = listed(&dir.join("index-15.sqlite")).iter().map(|p| crate::paths::parent(p)).collect();
        all.dedup();
        assert_eq!(all, ["/Scans/Roll 3", "/Downloads", "/Old"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

}
