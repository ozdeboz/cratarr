//! What a data folder's stores say of the old upgrade steps (SRV-9), read before anything opens a store: each file read only,
//! so a folder refused is left as it was. The verdict is `cratarr_domain::upgrade::opening`'s; the start acts on it.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use cratarr_domain::upgrade::opening::Found;

/// The marks the folder's catalogue (`meta`'s keys) and user data (`migration_report`'s parts) hold, and whether either exists.
pub fn found(data: &Path) -> Result<Found> {
    let (catalogue, userdata) = (data.join("catalogue.sqlite"), data.join("userdata.sqlite"));
    Ok(Found {
        stores: catalogue.exists() || userdata.exists(),
        catalogue: keys(&catalogue, "meta", "key")?,
        userdata: keys(&userdata, "migration_report", "part")?,
    })
}

/// A table's keys in a file opened to read only; none where the file or the table is missing. SQLite may leave a WAL file's
/// `-shm` and `-wal` beside it; the database file itself is unchanged. Any failure names the file.
fn keys(file: &Path, table: &str, column: &str) -> Result<BTreeSet<String>> {
    if !file.exists() {
        return Ok(BTreeSet::new());
    }
    read_keys(file, table, column).with_context(|| format!("reading the upgrade marks in {}", file.display()))
}

fn read_keys(file: &Path, table: &str, column: &str) -> Result<BTreeSet<String>> {
    let db = cratarr_core::db::open_read_only(file)?;
    let has: i64 = db.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [table], |r| r.get(0))?;
    if has == 0 {
        return Ok(BTreeSet::new());
    }
    let mut q = db.prepare(&format!("SELECT \"{column}\" FROM \"{table}\""))?;
    let keys = q.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-opening-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(file: &Path, sql: &str) {
        rusqlite::Connection::open(file).unwrap().execute_batch(sql).unwrap();
    }

    #[test]
    fn an_empty_folder_holds_no_store() {
        let d = folder("empty");
        assert_eq!(found(&d).unwrap(), Found::default());
    }

    #[test]
    fn each_place_gives_its_own_marks_and_the_database_files_are_left_as_they_were() {
        let d = folder("marked");
        write(&d.join("catalogue.sqlite"), "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT); INSERT INTO meta VALUES ('018:facts', '{}'), ('017:fold', '[]');");
        write(&d.join("userdata.sqlite"), "CREATE TABLE migration_report (part TEXT PRIMARY KEY, report TEXT); INSERT INTO migration_report VALUES ('018:ghosts', '[]');");
        let before: Vec<Vec<u8>> = ["catalogue.sqlite", "userdata.sqlite"].iter().map(|f| std::fs::read(d.join(f)).unwrap()).collect();
        let got = found(&d).unwrap();
        assert!(got.stores);
        assert_eq!(got.catalogue, BTreeSet::from(["017:fold".to_string(), "018:facts".to_string()]));
        assert_eq!(got.userdata, BTreeSet::from(["018:ghosts".to_string()]));
        let after: Vec<Vec<u8>> = ["catalogue.sqlite", "userdata.sqlite"].iter().map(|f| std::fs::read(d.join(f)).unwrap()).collect();
        assert_eq!(after, before, "the database files' contents unchanged (a WAL's -shm and -wal beside them aside)");
    }

    #[test]
    fn a_wal_catalogue_closed_cleanly_opens() {
        let d = folder("wal");
        let file = d.join("catalogue.sqlite");
        write(&file, "PRAGMA journal_mode = WAL; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT); INSERT INTO meta VALUES ('018:facts', '{}');");
        assert!(!d.join("catalogue.sqlite-shm").exists() && !d.join("catalogue.sqlite-wal").exists(), "closed cleanly: no sidecars");
        let before = std::fs::read(&file).unwrap();
        assert_eq!(found(&d).unwrap().catalogue, BTreeSet::from(["018:facts".to_string()]));
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_answers_or_names_the_file_never_panics() {
        use std::os::unix::fs::PermissionsExt;
        let d = folder("read-only");
        write(&d.join("catalogue.sqlite"), "PRAGMA journal_mode = WAL; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT); INSERT INTO meta VALUES ('018:facts', '{}');");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let got = std::panic::catch_unwind(|| found(&d));
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        match got.expect("no panic") {
            Ok(f) => assert_eq!(f.catalogue, BTreeSet::from(["018:facts".to_string()])),
            Err(e) => assert!(format!("{e:#}").contains("reading the upgrade marks in") && format!("{e:#}").contains("catalogue.sqlite"), "{e:#}"),
        }
    }

    #[test]
    fn a_store_without_its_marks_table_holds_none() {
        let d = folder("bare");
        write(&d.join("catalogue.sqlite"), "CREATE TABLE tracks (id INTEGER);");
        let got = found(&d).unwrap();
        assert_eq!(got, Found { stores: true, ..Found::default() });
    }
}
