//! A label's id for life (decision 0100, C46): a number given once per name, as an artist's is, and served as `la-<id>`. A
//! row stays when nothing names the label any more, so it comes back to its id. Its records are `record_labels`, written by
//! the record pass from what the files name, and by a row of its page once opened (C56).
//!
//! A label About shows by its Discogs id or its MBID (F9) is the label holding that reference, else, when it is opened
//! (`open_label`), the one label of its name that holds none of that source's references (PB3: as an outside row joins the record the
//! house has of its names, F11.2), else one made with it: so two labels may share a name, as two artists may (two ids at one source,
//! or X8), and a label known by its name alone is the one of its name only where exactly one has it (`labels_shown`, X8).
//!
//! A label's lists at MusicBrainz and Discogs are a cache, not records (C56, Q33): their rows are kept in `label_rows` thirty days
//! from when they were read, then let go of by RT01's daily pass, and a record is made of one only when it is opened.

use anyhow::Result;
use rusqlite::{Connection, params};

pub(super) const SCHEMA: &str = "
-- C56 (Q33, the owner): a label's rows as MusicBrainz and Discogs list them, a cache and not records: no record is made of one
-- until it is opened. `source`, `ref_kind`, `ref_value`: the row's reference there (a release group; a master, or a release
-- with none). Kept thirty days from when it was read (`at`), then let go of by RT01's daily pass.
CREATE TABLE IF NOT EXISTS label_rows (
  label INTEGER NOT NULL, source TEXT NOT NULL, ref_kind TEXT NOT NULL, ref_value TEXT NOT NULL,
  title TEXT NOT NULL, artist TEXT NOT NULL DEFAULT '', year INTEGER, catno TEXT NOT NULL DEFAULT '', kind TEXT, cover TEXT, at INTEGER NOT NULL,
  also TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (label, source, ref_kind, ref_value)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS label_rows_by_ref ON label_rows (source, ref_kind, ref_value);
-- C56 (OQ10 (a): a hundred at a time): how far a label's list at a source was read: when its first hundred was (`at`), and where
-- the next starts (MusicBrainz's offset, Discogs' page), none at its end or where the source does not know the label. Let go of
-- with the rows, thirty days on.
CREATE TABLE IF NOT EXISTS label_reads (label INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, next INTEGER, PRIMARY KEY (label, source)) WITHOUT ROWID;
-- LBL.5 (OQ-DC3-3 (a), as C55's `artist_numbers`): each label's number among the labels of its bare key, given once and kept for life,
-- and every number a key gave, so none is given twice.
CREATE TABLE IF NOT EXISTS label_numbers (label INTEGER PRIMARY KEY, key TEXT NOT NULL, number INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS label_numbers_once ON label_numbers (key, number);
CREATE TABLE IF NOT EXISTS label_numbers_given (key TEXT NOT NULL, number INTEGER NOT NULL, label INTEGER NOT NULL, PRIMARY KEY (key, number)) WITHOUT ROWID;
-- LBL.9 (T-DC3-33): when a label's last tie went (its day's grace counts from then; a tie again lets it go).
CREATE TABLE IF NOT EXISTS labels_bare (label INTEGER PRIMARY KEY, since INTEGER NOT NULL);
-- A17.3 (T-DC3-13): what a source says a label is at another source where it differs from the one the label holds (MusicBrainz's link
-- naming another Discogs id), shown among its references and never chosen until a hand picks.
CREATE TABLE IF NOT EXISTS label_said (
  label INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, by TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (label, source, kind, value)) WITHOUT ROWID;
-- LVA.1 (the `label` kind): a label a write changed, owed to the change log until the library has it (as `artist_owed`).
CREATE TABLE IF NOT EXISTS label_owed (n INTEGER PRIMARY KEY AUTOINCREMENT, label INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS label_owed_one ON label_owed (label);
-- MATCH.8 (e): what a label join's Change moved, kept for its Undo (as `artist_joins`).
CREATE TABLE IF NOT EXISTS label_joins (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
";

/// The labels `select` names (as `item`), owed to the change log: each one's earlier row gone, a new `n` (`artists::owed`'s way).
fn owed(select: &str) -> String {
    format!(
        "DELETE FROM label_owed WHERE label IN (SELECT item FROM ({select}));
         INSERT INTO label_owed (label) SELECT DISTINCT item FROM ({select}) WHERE item IS NOT NULL;"
    )
}

/// The triggers a label's view and its keeping need (LVA.1, LBL.9): on the tables its view reads, whoever writes, in the writer's own
/// transaction; and when a label's last tie went.
fn triggers() -> String {
    let id = |at: &str| owed(&format!("SELECT {at}.id AS item"));
    let label = |at: &str| owed(&format!("SELECT {at}.label AS item"));
    let subject = |at: &str| owed(&format!("SELECT CAST(substr({at}.subject, 4) AS INTEGER) AS item WHERE {at}.subject GLOB 'la-[0-9]*' AND NOT substr({at}.subject, 4) GLOB '*[^0-9]*'"));
    let on = |name: &str, when: &str, table: &str, body: String| format!("DROP TRIGGER IF EXISTS label_owed_{name}; CREATE TRIGGER label_owed_{name} AFTER {when} ON {table} BEGIN {body} END;");
    let changed = |name: &str, table: &str, columns: &[&str], body: String| {
        let differ = crate::triggers::differ(columns);
        format!("DROP TRIGGER IF EXISTS label_owed_{name}; CREATE TRIGGER label_owed_{name} AFTER UPDATE ON {table} WHEN {differ} BEGIN {body} END;")
    };
    let bare = "INSERT OR REPLACE INTO labels_bare (label, since) SELECT OLD.label, CAST(strftime('%s', 'now') AS INTEGER)
                 WHERE NOT EXISTS (SELECT 1 FROM record_labels WHERE label = OLD.label);";
    let tied = "DELETE FROM labels_bare WHERE label = NEW.label;";
    [
        on("labels_insert", "INSERT", "labels", id("NEW")),
        on("labels_delete", "DELETE", "labels", id("OLD")),
        changed("labels_update", "labels", &["name", "key", "merged_into"], id("NEW")),
        changed("numbers_update", "label_numbers", &["key", "number"], label("NEW")),
        on("ties_insert", "INSERT", "record_labels", format!("{} {tied}", label("NEW"))),
        on("ties_delete", "DELETE", "record_labels", format!("{} {bare}", label("OLD"))),
        changed("ties_update", "record_labels", &["label", "record", "catno"], format!("{} {} {bare} {tied}", label("OLD"), label("NEW"))),
        on("rows_insert", "INSERT", "label_rows", label("NEW")),
        on("rows_delete", "DELETE", "label_rows", label("OLD")),
        on("reads_insert", "INSERT", "label_reads", label("NEW")),
        on("reads_delete", "DELETE", "label_reads", label("OLD")),
        changed("reads_update", "label_reads", &["at", "next"], label("NEW")),
        on("said_insert", "INSERT", "label_said", label("NEW")),
        on("references_insert", "INSERT", "\"references\"", subject("NEW")),
        on("references_delete", "DELETE", "\"references\"", subject("OLD")),
        changed("references_update", "\"references\"", &["subject", "value", "how"], format!("{} {}", subject("OLD"), subject("NEW"))),
    ]
    .join("\n")
}

/// The labels' tables, their triggers, and every label from before the numbers given its own (LBL.5, T-DC3-30), as the catalogue
/// opens, on a catalogue whose records' tables are there.
pub(super) fn start(conn: &Connection) -> Result<()> {
    conn.execute_batch(SCHEMA)?;
    // MATCH.8 (e): a label joined into another by hand, so its id stays good (as `artists.merged_into`); none: its own. Before the
    // triggers, which read it.
    if !conn.prepare("SELECT 1 FROM pragma_table_info('labels') WHERE name = 'merged_into'")?.exists([])? {
        conn.execute_batch("ALTER TABLE labels ADD COLUMN merged_into INTEGER")?;
    }
    add_also(conn)?;
    conn.execute_batch(&format!("BEGIN; {} COMMIT;", triggers()))?;
    number_labels(conn)?;
    Ok(())
}

/// A label given its number (LBL.5): the next its key ever gave, never one given before (`label_numbers_given`), as the domain's
/// `next_number` says.
pub fn number(db: &Connection, label: i64, key: &str) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let (given, held): (Option<i64>, Option<i64>) = db
        .prepare_cached("SELECT (SELECT max(number) FROM label_numbers_given WHERE key = ?1), (SELECT max(number) FROM label_numbers WHERE key = ?1)")?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let n = cratarr_domain::label::next_number(given, held);
    db.prepare_cached("INSERT INTO label_numbers (label, key, number) VALUES (?1, ?2, ?3)")?.execute(params![label, key, n])?;
    db.prepare_cached("INSERT OR IGNORE INTO label_numbers_given (key, number, label) VALUES (?1, ?2, ?3)")?.execute(params![key, n, label])?;
    Ok(())
}

/// Every label with no number given its own (LBL.5, T-DC3-30), in id order: as the catalogue opens, so those from before the numbers
/// (0.17 kept none) have theirs, and a bare key's first is 1. How many. Blocking.
pub fn number_labels(db: &Connection) -> Result<usize> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let tx = db.unchecked_transaction()?;
    let left: Vec<(i64, String)> = {
        let mut st = tx.prepare("SELECT id, key FROM labels WHERE id NOT IN (SELECT label FROM label_numbers) ORDER BY id")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
    };
    for (label, key) in &left {
        number(&tx, *label, key)?;
    }
    tx.commit()?;
    Ok(left.len())
}

/// A row's `also` added to a label's rows kept before it (A2.3: a preview's copy), once, as the catalogue opens.
pub(super) fn add_also(db: &Connection) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if !db.prepare("SELECT 1 FROM pragma_table_info('label_rows') WHERE name = 'also'")?.exists([])? {
        db.execute_batch("ALTER TABLE label_rows ADD COLUMN also TEXT NOT NULL DEFAULT ''")?;
    }
    Ok(())
}

/// The labels' kept rows, numbers, keeping and change-log triggers; the labels from before the numbers given theirs (LBL.5); as
/// the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "creating the labels' kept rows and numbers", run: start };
