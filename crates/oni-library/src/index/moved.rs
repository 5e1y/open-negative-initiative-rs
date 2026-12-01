//! Rows carried where the disk moved their files, each move one ranged update: the library is never read whole for it.

use super::LibraryIndex;
use crate::paths::normal;
use rusqlite::params;

impl LibraryIndex {
    /// Each row at or under `from` carried under `to`, its stamp forgotten so the next read stamps it again; one
    /// transaction for every move.
    pub fn moved(&self, moves: &[(String, String)]) -> rusqlite::Result<()> {
        self.in_one(|| {
            for (from, to) in moves {
                let (from, to) = (normal(from), normal(to));
                // Under `from` lies between `from/` and `from0`, '0' the byte after '/'.
                let (inside, past) = (format!("{from}/"), format!("{from}0"));
                self.connection.prepare_cached(
                    "UPDATE OR REPLACE photos SET path = ?2 || substr(path, length(?1) + 1) WHERE path = ?1 OR (path >= ?3 AND path < ?4)",
                )?
                .execute(params![from, to, inside, past])?;
                self.connection
                    .prepare_cached("DELETE FROM stamps WHERE path = ?1 OR (path >= ?2 AND path < ?3)")?
                    .execute(params![from, inside, past])?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Entry;
    use oni_settings::Date;

    #[test]
    fn a_folder_moved_carries_its_rows_and_no_row_beside_it() {
        let index = LibraryIndex::open(std::path::Path::new(":memory:")).unwrap();
        for path in ["/r/A/a.tif", "/r/A/sub/b.tif", "/r/AB/c.tif", "/r/A.tif"] {
            index.upsert(&Entry::new(path, Date::since_reference_date(8e8), path)).unwrap();
        }
        index.moved(&[("/r/A".into(), "/r/Z".into())]).unwrap();
        let mut paths: Vec<String> = index.all().into_iter().map(|e| e.path).collect();
        paths.sort();
        assert_eq!(paths, ["/r/A.tif", "/r/AB/c.tif", "/r/Z/a.tif", "/r/Z/sub/b.tif"], "twin: a name sharing the prefix stays");
    }
}
