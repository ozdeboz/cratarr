//! The old files still to go (CPY-8, docs/versions/0.20-new-files-first.md): a record moved while it plays has its new files in place
//! and its old ones waiting for whoever plays them. Kept in the journal's file, so the list is written with the move's own event, in
//! one transaction, and outlives a stop. An older version does not know the table and leaves it alone (0116 point 4).
//!
//! Every entry ends (`old_file_ended`): its file removed, or let go as an arrival.
use anyhow::Result;
use cratarr_core::db::file::JournalTx;
use cratarr_core::db::marks::Incoming;
use cratarr_core::db::owned::acting;
use cratarr_domain::ids::FolderKey;
use rusqlite::params;

use crate::journal::{EventId, Journal};

/// The table, made when missing: safe at every open.
pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS old_files (
  folder INTEGER NOT NULL, path TEXT NOT NULL, new_folder INTEGER NOT NULL, new_path TEXT NOT NULL, size INTEGER NOT NULL,
  modified INTEGER NOT NULL, copied INTEGER NOT NULL, event INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (folder, path)) WITHOUT ROWID;
";

/// A file by its folder and its path in it.
pub type Place = (FolderKey, String);

/// An old file that waits: where it is, where its new one stands, and what it was when that was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldFile {
    pub old: Place,
    pub new: Place,
    pub size: u64,
    /// Its modification time, nanoseconds since 1970.
    pub modified: i64,
    /// Whether the new one is a copy; else both names are one file.
    pub copied: bool,
    /// The move it belongs to.
    pub event: EventId,
    /// When it began to wait, epoch seconds.
    pub at: i64,
}

impl Journal {
    /// Old files begin to wait, in the transaction that writes their move down. One listed already takes what is said now.
    pub fn old_files_wait(&self, tx: &JournalTx, files: &[OldFile]) -> Result<()> {
        // SE2: the incoming's old_files written here, made as the incoming.
        let _incoming = acting::<Incoming>();
        let mut st = tx.prepare(
            "INSERT OR REPLACE INTO old_files (folder, path, new_folder, new_path, size, modified, copied, event, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for f in files {
            let size = i64::try_from(f.size)?;
            st.execute(params![f.old.0.number(), f.old.1, f.new.0.number(), f.new.1, size, f.modified, f.copied, f.event, f.at])?;
        }
        Ok(())
    }

    /// Every old file that waits, by folder and path.
    pub fn old_files(&self) -> Result<Vec<OldFile>> {
        // SE2: the incoming's old_files read here, made as the incoming.
        let _incoming = acting::<Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT folder, path, new_folder, new_path, size, modified, copied, event, at FROM old_files ORDER BY folder, path")?;
        let rows = st.query_map([], |r| {
            Ok(OldFile {
                old: (FolderKey::of_row(r.get(0)?), r.get(1)?),
                new: (FolderKey::of_row(r.get(2)?), r.get(3)?),
                size: r.get::<_, i64>(4)?.unsigned_abs(),
                modified: r.get(5)?,
                copied: r.get(6)?,
                event: r.get(7)?,
                at: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// New files moved on (from, to) while old ones wait: each entry goes on with its new file's new place.
    pub fn old_files_follow(&self, tx: &JournalTx, moved: &[(Place, Place)]) -> Result<()> {
        // SE2: the incoming's old_files written here, made as the incoming.
        let _incoming = acting::<Incoming>();
        // Each entry looked up before any is changed: two files that change places would else follow each other back.
        let mut goes: Vec<(Place, &Place)> = Vec::new();
        let mut st = tx.prepare("SELECT folder, path FROM old_files WHERE new_folder = ?1 AND new_path = ?2")?;
        for (from, to) in moved {
            for old in st.query_map(params![from.0.number(), from.1], |r| Ok((FolderKey::of_row(r.get(0)?), r.get(1)?)))? {
                goes.push((old?, to));
            }
        }
        for (old, to) in goes {
            tx.execute(
                "UPDATE old_files SET new_folder = ?3, new_path = ?4 WHERE folder = ?1 AND path = ?2",
                params![old.0.number(), old.1, to.0.number(), to.1],
            )?;
        }
        Ok(())
    }

    /// An old file's waiting is over: it was removed, or is an arrival of its own now.
    pub fn old_file_ended(&self, tx: &JournalTx, old: &Place) -> Result<()> {
        // SE2: the incoming's old_files written here, made as the incoming.
        let _incoming = acting::<Incoming>();
        tx.execute("DELETE FROM old_files WHERE folder = ?1 AND path = ?2", params![old.0.number(), old.1])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(folder: i64, path: &str) -> Place {
        (FolderKey::of_row(folder), path.into())
    }

    /// Track `n` of a record moved from folder 1 to folder 2.
    fn waits(n: u64) -> OldFile {
        OldFile { old: at(1, &format!("A/{n}.flac")), new: at(2, &format!("B/{n}.flac")), size: n, modified: 1_700_000_000_123_456_789, copied: n == 2, event: 7, at: 50 }
    }

    fn listed(files: &[OldFile]) -> Journal {
        let j = Journal::open(None).unwrap();
        j.write_blocking(|tx| j.old_files_wait(tx, files)).unwrap();
        j
    }

    #[test]
    fn old_files_wait_as_written_until_each_ends() {
        let j = listed(&[waits(2), waits(1)]);
        assert_eq!(j.old_files().unwrap(), [waits(1), waits(2)]);
        j.write_blocking(|tx| j.old_file_ended(tx, &waits(1).old)).unwrap();
        assert_eq!(j.old_files().unwrap(), [waits(2)]);
    }

    /// Table 7: the list outlives a stop, and only a move written down leaves one.
    #[test]
    fn old_files_wait_on_after_a_restart_and_only_with_their_move() {
        let dir = std::env::temp_dir().join(format!("cratarr-old-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("journal.sqlite");
        let j = Journal::open(Some(&file)).unwrap();
        j.write_blocking(|tx| j.old_files_wait(tx, &[waits(1)])).unwrap();
        let cut = j.write_blocking(|tx| {
            j.old_files_wait(tx, &[waits(2)])?;
            anyhow::bail!("its move was not kept") as Result<()>
        });
        assert!(cut.is_err());
        drop(j);
        let j = Journal::open(Some(&file)).unwrap();
        assert_eq!(j.old_files().unwrap(), [waits(1)]);
        drop(j);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Table 6: the record moved again while its old files wait, two of its files changing places.
    #[test]
    fn old_files_follow_their_new_ones_moved_on() {
        let j = listed(&[waits(1), waits(2), waits(3)]);
        let moved = [(at(2, "B/1.flac"), at(2, "B/2.flac")), (at(2, "B/2.flac"), at(2, "B/1.flac")), (at(1, "B/3.flac"), at(3, "C/3.flac"))];
        j.write_blocking(|tx| j.old_files_follow(tx, &moved)).unwrap();
        let new: Vec<Place> = j.old_files().unwrap().into_iter().map(|f| f.new).collect();
        assert_eq!(new, [at(2, "B/2.flac"), at(2, "B/1.flac"), at(2, "B/3.flac")], "another folder's file of that name is another");
    }

    #[test]
    fn an_old_file_listed_again_takes_what_is_said_now() {
        let again = OldFile { new: at(3, "C/1.flac"), event: 9, ..waits(1) };
        let j = listed(&[waits(1), again.clone()]);
        assert_eq!(j.old_files().unwrap(), [again]);
    }
}
