//! What offline writes need kept (0.12, decision 0087): the plays counted, and the first answer to each change sent
//! with a key, each for 30 days, so a play or a change a device sends again (late, after a restart) is counted or made
//! once; when each favourite and rating last changed, so an older change sent late does not undo a newer one; and the
//! change log, so a device asks what changed since it last looked instead of reading everything again; and the
//! playlist operations applied, for playlist edits made offline (the entries' ids are the playlists' own:
//! `super::playlists`).

use cratarr_core::db::file::UserdataTx;
use cratarr_core::db::step::Step;
use cratarr_domain::ids::AccountId;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use super::UserData;

pub const SCHEMA: &str = "
-- The plays counted (decision 0087): the player's id for each, and when it came (epoch s).
CREATE TABLE IF NOT EXISTS play_seen (id TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS play_seen_at ON play_seen (at);
-- A change's first answer by its `Idempotency-Key` (crate::idempotent): whose key, the change it came with (method and
-- path), the answer's status, content type and body, and when (epoch s).
CREATE TABLE IF NOT EXISTS kept_answer (
  user TEXT NOT NULL, key TEXT NOT NULL, asked TEXT NOT NULL, status INTEGER NOT NULL, kind TEXT, body BLOB NOT NULL,
  at INTEGER NOT NULL, PRIMARY KEY (user, key)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS kept_answer_at ON kept_answer (at);
-- When an account's favourite or rating of an item last changed (epoch ms, the device's time of the change): a write
-- older than it changes nothing (the last change wins). `item` as the change log names it (`track:<source>/<id>`).
CREATE TABLE IF NOT EXISTS change_at (
  account TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (account, kind, item)) WITHOUT ROWID;
-- The change log: one counter per server, never handed out again (AUTOINCREMENT: not even once its newest rows are
-- pruned), and an item's latest change only (its earlier row goes). `account`: whose (a playlist's: its owner's
-- folder, '' the first administrator's); `shared`: a playlist others see (shared then, or its sharing changed); `at`:
-- when it was logged (epoch ms); `seen_by`: one other account's row alone ('' for the usual rows): a shared playlist
-- gone from its sight (unshared, deleted, renamed away). Its unique index is made in `migrate`.
CREATE TABLE IF NOT EXISTS change_log (
  rev INTEGER PRIMARY KEY AUTOINCREMENT, account TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, op TEXT NOT NULL,
  at INTEGER NOT NULL, shared INTEGER NOT NULL DEFAULT 0, seen_by TEXT NOT NULL DEFAULT '');
-- The highest rev pruned: asked for changes since before it, a device reads everything again.
CREATE TABLE IF NOT EXISTS change_log_floor (one INTEGER PRIMARY KEY CHECK (one = 1), rev INTEGER NOT NULL);
-- A kind pruned on its own (LV12: the records', so a burst of them prunes no other kind's rows): the highest of its revs pruned.
CREATE TABLE IF NOT EXISTS change_log_kind_floor (kind TEXT PRIMARY KEY, rev INTEGER NOT NULL) WITHOUT ROWID;
-- The playlist operations applied or refused, by the account and the operation's id: one sent again is not applied
-- again, and a refused one is refused again (`why`, none when applied). Kept as long as the change log (epoch ms).
CREATE TABLE IF NOT EXISTS playlist_op (account TEXT NOT NULL, op_id TEXT NOT NULL, at INTEGER NOT NULL, why TEXT,
  PRIMARY KEY (account, op_id)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS playlist_op_at ON playlist_op (at);
";

/// A change log made by an earlier build of 0.12 gets what came since: its rows for one account alone (`seen_by`, and its
/// unique index with it), and a merged record's (`into_item`). Safe to repeat.
pub(super) fn migrate(conn: &Connection) -> Result<()> {
    let has = |table: &str, column: &str| -> Result<bool> {
        Ok(conn.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?.exists([column])?)
    };
    if !has("change_log", "seen_by")? {
        conn.execute_batch("ALTER TABLE change_log ADD COLUMN seen_by TEXT NOT NULL DEFAULT ''")?;
    }
    conn.execute_batch(
        "DROP INDEX IF EXISTS change_log_item;
         CREATE UNIQUE INDEX IF NOT EXISTS change_log_one ON change_log (account, kind, item, seen_by);",
    )?;
    // A merged record's row names the record it went into (LV, RV3).
    if !has("change_log", "into_item")? {
        conn.execute_batch("ALTER TABLE change_log ADD COLUMN into_item TEXT")?;
    }
    Ok(())
}

/// A refused playlist operation's reason, on a table made by an earlier build of 0.12: the playlists' start on the file.
pub const PLAYLIST_OP_WHY: Step = Step { name: "keeping a refused playlist operation's reason", run: add_playlist_op_why };

/// A playlist operation from before its reason was kept gets the column, empty. Safe to repeat.
fn add_playlist_op_why(conn: &Connection) -> Result<()> {
    // SE2: the playlists' playlist_op written here, made as the playlists.
    let _playlists = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playlists>();
    if !conn.prepare("SELECT 1 FROM pragma_table_info('playlist_op') WHERE name = 'why'")?.exists([])? {
        conn.execute_batch("ALTER TABLE playlist_op ADD COLUMN why TEXT")?;
    }
    Ok(())
}

/// The change log's triggers on the records' views, the last start on the file: they read the tables as every step before
/// leaves them (an older review table gains its folder before).
pub const RECORD_TRIGGERS: Step = Step { name: "logging the records' views' changes", run: record_triggers };

/// The user data's tables a record view reads (LV1), by `album` (`al-<n>`), each with the columns an update must change to show:
/// the facts set by hand, an arrival's review and its checks heard.
const RECORD_TABLES: [(&str, &[&str]); 3] = [("record_overrides", &["field", "value"]), ("album_review", &["folder", "state", "undo"]), ("intake_heard", &["folder", "heard"])];

/// A record's row in the change log, for everyone, by a trigger on a table its view reads: its earlier row gone, a new rev (not
/// `INSERT OR REPLACE`: inside a trigger the conflict handling is the statement's that fired it).
fn record_logged(at: &str) -> String {
    format!(
        "DELETE FROM change_log WHERE account = '' AND kind = 'record' AND item = {at}.album AND seen_by = '';
         INSERT INTO change_log (account, kind, item, op, at, shared) VALUES ('', 'record', {at}.album, 'changed', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER), 1);"
    )
}

/// Whether the row `at`'s album is a record's id, `al-<n>`: never an album's id from before records (0.15's `al-<hash>`), which
/// the first start moves off (`albums`).
fn a_record(at: &str) -> String {
    format!("({at}.album GLOB 'al-[0-9]*' AND NOT substr({at}.album, 4) GLOB '*[^0-9]*')")
}

/// The triggers that log a record's view's changes written here (LV1): no writer has to remember. Written again at each opening.
pub(super) fn record_triggers(conn: &Connection) -> Result<()> {
    let mut sql = String::from("BEGIN;");
    for (table, columns) in RECORD_TABLES {
        let differ = crate::triggers::differ(columns);
        for (on, at, when) in [("INSERT", "NEW", a_record("NEW")), ("DELETE", "OLD", a_record("OLD")), ("UPDATE", "NEW", format!("{} AND ({differ})", a_record("NEW")))] {
            let name = format!("record_logged_{table}_{}", on.to_lowercase());
            sql.push_str(&format!("DROP TRIGGER IF EXISTS {name}; CREATE TRIGGER {name} AFTER {on} ON {table} WHEN {when} BEGIN {} END;", record_logged(at)));
        }
    }
    sql.push_str("COMMIT;");
    conn.execute_batch(&sql)?;
    Ok(())
}

/// How long what is kept here is kept (s): a device gives a play or a change up after 30 days.
pub const KEEP_SECS: i64 = 30 * 24 * 3600;

/// A change's first answer, as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAnswer {
    /// The change it came with: method and path.
    pub asked: String,
    pub status: u16,
    /// Its content type.
    pub kind: Option<String>,
    pub body: Vec<u8>,
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl UserData {
    /// Tests elsewhere: `account`'s last-change stamps, (kind, item, at), in order.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn stamps_for_tests(&self, account: &str) -> Vec<(String, String, i64)> {
        let db = self.db();
        let mut st = db.prepare("SELECT kind, item, at FROM change_at WHERE account = ?1 ORDER BY kind, item").unwrap();
        st.query_map([account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    /// Tests elsewhere: statements run as given.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn exec_for_tests(&self, sql: &str) {
        self.db().execute_batch(sql).unwrap();
    }

    /// Tests elsewhere: a table's every row, each as its columns' text, in order.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn dump_for_tests(&self, table: &str) -> Vec<String> {
        let db = self.db();
        let mut st = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let n = st.column_count();
        let mut rows: Vec<String> = st
            .query_map([], |r| Ok((0..n).map(|i| format!("{:?}", r.get_ref(i).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|_| format!("{v:?}"))))).collect::<Vec<_>>().join("|")))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        rows.sort();
        rows
    }

    /// The first answer to `user`'s change with this key, if kept.
    pub fn kept_answer(&self, user: &AccountId, key: &str) -> Result<Option<KeptAnswer>> {
        // SE2: the base's kept_answer read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT asked, status, kind, body FROM kept_answer WHERE user = ?1 AND key = ?2")?;
        Ok(st
            .query_row(params![user.as_str(), key], |r| {
                Ok(KeptAnswer { asked: r.get(0)?, status: r.get::<_, i64>(1)?.clamp(100, 999) as u16, kind: r.get(2)?, body: r.get(3)? })
            })
            .optional()?)
    }

    /// Keeps the first answer to `user`'s change with this key. A key kept already keeps its first.
    pub fn keep_answer(&self, tx: &UserdataTx, user: &AccountId, key: &str, a: &KeptAnswer) -> Result<()> {
        // SE2: the base's kept_answer written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        tx.execute(
            "INSERT OR IGNORE INTO kept_answer (user, key, asked, status, kind, body, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![user.as_str(), key, a.asked, a.status as i64, a.kind, a.body, now()],
        )?;
        Ok(())
    }
}

/// The answers kept before `cut` (epoch s) let go of, in the caller's transaction: no device sends its change again by then.
/// How many.
pub fn forget_kept_answers(conn: &Connection, cut: i64) -> Result<usize> {
    // SE2: the base's kept_answer written here, made as the base.
    let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
    Ok(conn.execute("DELETE FROM kept_answer WHERE at < ?1", [cut])?)
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {

    /// The clock the change log stamps its changes by, for the tests here and the crates' above.
    pub fn now() -> i64 {
        super::now()
    }

    /// A made playlist's key, by its id.
    pub fn key(id: &str) -> cratarr_domain::ids::PlaylistKey {
        cratarr_domain::ids::PlaylistKey::Id(cratarr_domain::ids::PlaylistId::from_raw(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_answer_is_the_first_and_per_account() {
        let u = UserData::open(None).unwrap();
        let first = KeptAnswer { asked: "POST /api/x".into(), status: 200, kind: Some("application/json".into()), body: b"{\"n\":1}".to_vec() };
        u.file().write_blocking(|ud_tx| u.keep_answer(ud_tx, &AccountId::from_raw("me"), "k1", &first)).unwrap();
        u.file().write_blocking(|ud_tx| u.keep_answer(ud_tx, &AccountId::from_raw("me"), "k1", &KeptAnswer { body: b"{\"n\":2}".to_vec(), ..first.clone() })).unwrap();
        assert_eq!(u.kept_answer(&AccountId::from_raw("me"), "k1").unwrap(), Some(first));
        assert_eq!(u.kept_answer(&AccountId::from_raw("you"), "k1").unwrap(), None);
    }
}
