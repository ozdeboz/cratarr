//! An artist's id for life (docs/explanation/records-and-copies.md, step 8): a number given once per name, as a track's and a record's
//! are, and served as `ar-<id>`. The hash of the name it replaces could only ever be one id per name; a number can be split
//! when references say two people share one. Until then one name is one artist, and a row stays when nothing credits them
//! any more, so they come back to their id, and to what the user data holds under it.
use cratarr_domain::ids::ArtistId;

use anyhow::Result;
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;
use rusqlite::Connection;

use super::Catalogue;
// SE2: an artist given, their number and the alias holder are the discography crate's.
use crate::artists::number;

pub(super) const SCHEMA: &str = "
-- C55 (the owner, 2026-11-16): each artist's number among the artists of their name (`key`), given once in the order they were
-- made, the first 1, and kept for life: a forgotten artist's row stays (RT01b), so their number is never given again. A view
-- that shows two artists of one name shows it: \"Rone (1)\", \"Rone (2)\".
CREATE TABLE IF NOT EXISTS artist_numbers (artist INTEGER PRIMARY KEY, key TEXT NOT NULL, number INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS artist_numbers_once ON artist_numbers (key, number);
-- C55 since an artist's key follows its name (T-NAMES-14): every number a key gave, and to whom, so none is given twice.
CREATE TABLE IF NOT EXISTS artist_numbers_given (key TEXT NOT NULL, number INTEGER NOT NULL, artist INTEGER NOT NULL, PRIMARY KEY (key, number)) WITHOUT ROWID;
-- NAMES (DC3a 3a-2): what a source says an artist is called, by its id: the hand's name (`hand`: who and its Change), each
-- service's kept answer (a NULL name: asked, none). `at`: since when it has said a name without a break; `read_at`: its last read.
-- Kept when its source is switched off (T-NAMES-4).
CREATE TABLE IF NOT EXISTS artist_said (
  artist INTEGER NOT NULL, source TEXT NOT NULL, name TEXT, at INTEGER NOT NULL, read_at INTEGER NOT NULL, who TEXT, change INTEGER,
  PRIMARY KEY (artist, source)) WITHOUT ROWID;
-- REL.1's shape (DC3a 3a-3 builds the `alias` kind; DC3b adds `performance_name` and `member_of` to this table unchanged): a relation
-- of an artist here (`artist`), a fact with its source, on ids. `ref`: what it relates to, `name:<key>` for an alias (identity's key
-- of its name), `ar-<n>` for another artist here or `<source>:<id>` for a Listed one (DC3b's members, groups, performance names);
-- `name` as its source writes it; `past` where the source ends it (DC3b's memberships); `source`: `files` (a spelling the files
-- give beside the artist's own id, written by the record pass), `hand` (a join's), DC3b's services.
CREATE TABLE IF NOT EXISTS artist_relations (
  artist INTEGER NOT NULL, kind TEXT NOT NULL, ref TEXT NOT NULL, name TEXT NOT NULL, past INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (artist, kind, ref, source)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS artist_relations_by_ref ON artist_relations (ref, kind);
-- MATCH.8: what each hand join moved (the catalogue's and the user data's, as JSON), by its Change, for its Undo; let go when undone.
CREATE TABLE IF NOT EXISTS artist_joins (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
-- Class 1 of the 0.19.1 artist audit (the owner, 2026-12-08: Keep apart): two artists whose names fold alike said by hand to be
-- two, each pair smaller first, by the Change that kept them apart (its Undo lets its pairs go).
CREATE TABLE IF NOT EXISTS artists_kept_apart (a INTEGER NOT NULL, b INTEGER NOT NULL, change INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (a, b)) WITHOUT ROWID;
-- LVA.1 (the `artist` kind): an artist a write changed, owed to the change log until the library has it (as `record_owed`).
CREATE TABLE IF NOT EXISTS artist_owed (n INTEGER PRIMARY KEY AUTOINCREMENT, artist INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS artist_owed_one ON artist_owed (artist);
";

/// The artists `select` names (as `item`), owed to the change log: each one's earlier row gone, a new `n` (`record_log::owed`'s way).
fn owed(select: &str) -> String {
    format!(
        "DELETE FROM artist_owed WHERE artist IN (SELECT item FROM ({select}));
         INSERT INTO artist_owed (artist) SELECT DISTINCT item FROM ({select}) WHERE item IS NOT NULL;"
    )
}

/// The triggers that owe an artist's view its changes (LVA.1): on the tables it reads, whoever writes, in the writer's own transaction.
fn triggers() -> String {
    let id = |at: &str| owed(&format!("SELECT {at}.id AS item"));
    let artist = |at: &str| owed(&format!("SELECT {at}.artist AS item"));
    let subject = |at: &str| owed(&format!("SELECT CAST(substr({at}.subject, 4) AS INTEGER) AS item WHERE {at}.subject GLOB 'ar-[0-9]*' AND NOT substr({at}.subject, 4) GLOB '*[^0-9]*'"));
    let on = |name: &str, when: &str, table: &str, body: String| format!("DROP TRIGGER IF EXISTS artist_owed_{name}; CREATE TRIGGER artist_owed_{name} AFTER {when} ON {table} BEGIN {body} END;");
    let changed = |name: &str, table: &str, columns: &[&str], body: String| {
        let differ = crate::triggers::differ(columns);
        format!("DROP TRIGGER IF EXISTS artist_owed_{name}; CREATE TRIGGER artist_owed_{name} AFTER UPDATE ON {table} WHEN {differ} BEGIN {body} END;")
    };
    [
        on("artists_insert", "INSERT", "artists", id("NEW")),
        on("artists_delete", "DELETE", "artists", id("OLD")),
        changed("artists_update", "artists", &["name", "key", "merged_into"], id("NEW")),
        changed("numbers_update", "artist_numbers", &["key", "number"], artist("NEW")),
        on("said_insert", "INSERT", "artist_said", artist("NEW")),
        on("said_delete", "DELETE", "artist_said", artist("OLD")),
        changed("said_update", "artist_said", &["name", "at"], artist("NEW")),
        on("credits_insert", "INSERT", "record_artists", artist("NEW")),
        on("credits_delete", "DELETE", "record_artists", artist("OLD")),
        changed("credits_update", "record_artists", &["artist", "record", "position"], format!("{} {}", artist("OLD"), artist("NEW"))),
        on("references_insert", "INSERT", "\"references\"", subject("NEW")),
        on("references_delete", "DELETE", "\"references\"", subject("OLD")),
        changed("references_update", "\"references\"", &["subject", "value", "how"], format!("{} {}", subject("OLD"), subject("NEW"))),
        on("relations_insert", "INSERT", "artist_relations", artist("NEW")),
        on("relations_delete", "DELETE", "artist_relations", artist("OLD")),
        changed("relations_update", "artist_relations", &["artist", "ref", "name", "past"], format!("{} {}", artist("OLD"), artist("NEW"))),
    ]
    .join("\n")
}

/// The artists' tables, their columns on tables older than them, and the triggers that owe an artist's view its changes, on a
/// catalogue whose records' tables are there.
pub(super) fn start(conn: &Connection) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    conn.execute_batch(SCHEMA)?;
    let has = |table: &str, column: &str| -> Result<bool> { Ok(conn.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?.exists([column])?) };
    // ENT.4: an artist joined into another answers as merged into it (the join is 3a-3's).
    if !has("artists", "merged_into")? {
        conn.execute_batch("ALTER TABLE artists ADD COLUMN merged_into INTEGER")?;
    }
    // NAMES.2 (T-NAMES-1): what the deciding copy's files call each artist they credit, its key, how many files say it, the copy's
    // folder and how its library ranks (`copies::keeping`: a main library 2, own music 1, Incoming 0). The record pass's.
    // MATCH.12: whether the files paired the name with an id (`by_id`): a record credited so is never offered a hand's change.
    // REL.1: Discogs' "(n)" on a member's, group's or alias's name, kept beside the clean name (M6).
    if !has("artist_relations", "namesake")? {
        conn.execute_batch("ALTER TABLE artist_relations ADD COLUMN namesake INTEGER NOT NULL DEFAULT 0")?;
    }
    for column in ["spelled TEXT", "spelled_key TEXT", "files INTEGER", "folder INTEGER", "rank INTEGER", "by_id INTEGER"] {
        if !has("record_artists", column.split_whitespace().next().unwrap_or(column))? {
            conn.execute_batch(&format!("ALTER TABLE record_artists ADD COLUMN {column}"))?;
        }
    }
    conn.execute_batch(&format!("BEGIN; {} COMMIT;", triggers()))?;
    Ok(())
}

/// Every artist with no number given theirs (C55), in the order they were made: as the catalogue opens, so those from before the
/// numbers have them and a key's first is 1. How many. Blocking.
pub fn number_all(db: &Connection) -> Result<usize> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let tx = db.unchecked_transaction()?;
    let left: Vec<(i64, String)> = {
        let mut st = tx.prepare("SELECT id, key FROM artists WHERE id NOT IN (SELECT artist FROM artist_numbers) ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
    };
    for (artist, key) in &left {
        number(&tx, ArtistId::from_raw(*artist), key)?;
    }
    // The numbers given before the ledger kept them: each its key's for good.
    tx.execute("INSERT OR IGNORE INTO artist_numbers_given (key, number, artist) SELECT key, number, artist FROM artist_numbers", [])?;
    tx.commit()?;
    Ok(left.len())
}

impl Catalogue {
    /// Tests elsewhere: an artist named `name` as 0.17 left it (its name and key, no number moved), as a copy of 0.17's data holds it
    /// before 0.18's step.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn as_named_for_tests(&self, artist: ArtistId, name: &str) {
        // SE2: the records' tables written here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        // A test's names are plain: their key is their lower case.
        self.db().execute("UPDATE artists SET name = ?2, key = lower(?2) WHERE id = ?1", params![artist.number(), name]).unwrap();
    }

    /// Tests elsewhere: a count the catalogue answers (`SELECT count(*) …`).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn count_for_tests(&self, sql: &str) -> i64 {
        self.db().query_row(sql, [], |r| r.get(0)).unwrap()
    }

}

fn open(conn: &Connection) -> Result<()> {
    start(conn)
}

/// C55: the artists from before the numbers given theirs, in the order they were made.
fn numbers(conn: &Connection) -> Result<()> {
    number_all(conn).map(|_| ())
}

/// The artists' start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "creating the artists' numbers and names", run: open };
/// The artists' numbers given, as the catalogue file's open steps list it (after the labels').
pub const NUMBERS: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "numbering the artists of one name", run: numbers };
