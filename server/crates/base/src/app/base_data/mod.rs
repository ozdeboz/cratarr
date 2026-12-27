//! Base's methods on the user data, as an extension trait the move made.

pub mod userdata;
use cratarr_core::db::file::UserdataTx;

use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use cratarr_store::userdata::UserData;
use cratarr_domain::ids::AccountId;
use cratarr_index::change_log::ChangeKind;
use cratarr_index::change_log::Since;
use cratarr_index::change_log;
use cratarr_store::userdata::words::RawWord;

/// What base asks of the user data.
pub trait BaseData {
    /// Fields added to a part of the migration report written before (what a later step of it found); none: nothing.
    fn add_to_migration_part(&self, tx: &UserdataTx, part: &str, fields: &serde_json::Map<String, serde_json::Value>) -> Result<()>;

    /// Every part of the migration report, by part: when it ran (epoch s) and what it found.
    fn migration_report(&self) -> Result<std::collections::BTreeMap<String, (i64, serde_json::Value)>>;

    /// The changes after `since` (none: `Reset`) that `user` may see, of these kinds, at most `most`: their own, and
    /// the playlists of `folder` (their playlists' folder, '' the first administrator's) and those shared.
    fn changes_since(&self, since: Option<i64>, user: &AccountId, folder: &str, kinds: &[ChangeKind], most: usize) -> Result<Since>;

    /// How many requests wait for an answer (Health).
    /// The refusal kept for `key` (SCENARIOS-S2.3): when last, how many times in a row. None: none kept.
    fn refusal(&self, key: &str) -> Result<Option<(i64, u32)>>;

    /// `key` refused again at `at`: one more time in a row.
    fn refused(&self, tx: &UserdataTx, key: &str, at: i64) -> Result<()>;

    /// The keys of the refusals kept under `prefix` (an arrival's, `arrival:`).
    fn refusals_under(&self, prefix: &str) -> Result<Vec<String>>;

    /// `key` answered (found or none): its refusal cleared.
    fn answered(&self, tx: &UserdataTx, key: &str) -> Result<()>;

    /// What a source says of a subject as kept, in the order of its words.
    fn words_of(&self, subject: &str, source: &str) -> Result<Vec<RawWord>>;

    /// What a source says of a subject now, in place of what it said before; noted as asked (`ok`: it answered).
    fn set_words(&self, tx: &UserdataTx, subject: &str, source: &str, words: &[RawWord], ok: bool, at: i64) -> Result<()>;

    /// When each subject was last asked of a source: the oldest asked first when every one is due.
    fn words_asked_at(&self, source: &str) -> Result<std::collections::HashMap<String, i64>>;

    /// The subjects a source's words are kept for (whatever its last ask's `ok`): a record's Last.fm reference (OQ-HS01-5 (a)).
    fn subjects_with_words(&self, source: &str) -> Result<std::collections::HashSet<String>>;

    /// Each subject's asks as kept, or those of `only`: (source, answered), by subject, sources in order.
    fn asked_all(&self, only: Option<&str>) -> Result<std::collections::HashMap<String, Vec<(String, bool)>>>;

    /// Every word kept: (subject, source, word, kind, weight).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn all_words(&self) -> Result<Vec<(String, String, String, String, f64)>>;

    /// Every track's own words set by hand: (track, kind, words).
    fn all_track_words(&self) -> Result<Vec<(String, String, Vec<String>)>>;

    /// A track's own words of a kind set by hand; none: back to its record's.
    fn set_track_words(&self, tx: &UserdataTx, track: &str, kind: &str, words: Option<&[String]>) -> Result<()>;
}

impl BaseData for UserData {
    fn add_to_migration_part(&self, tx: &UserdataTx, part: &str, fields: &serde_json::Map<String, serde_json::Value>) -> Result<()> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        // SE1: the report read and extended, in one transaction.
        let Some(text) = tx.query_row("SELECT report FROM migration_report WHERE part = ?1", [part], |r| r.get::<_, String>(0)).optional()? else {
            return Ok(());
        };
        let mut report: serde_json::Value = serde_json::from_str(&text)?;
        if let Some(map) = report.as_object_mut() {
            map.extend(fields.clone());
        }
        tx.execute("UPDATE migration_report SET report = ?2 WHERE part = ?1", params![part, report.to_string()])?;
        Ok(())
    }

    fn migration_report(&self) -> Result<std::collections::BTreeMap<String, (i64, serde_json::Value)>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT part, at, report FROM migration_report")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?;
        let mut out = std::collections::BTreeMap::new();
        for row in rows {
            let (part, at, report) = row?;
            out.insert(part, (at, serde_json::from_str(&report).unwrap_or(serde_json::Value::Null)));
        }
        Ok(out)
    }

    fn changes_since(&self, since: Option<i64>, user: &AccountId, folder: &str, kinds: &[ChangeKind], most: usize) -> Result<Since> {
        change_log::since(&*self.reader()?, since, user, folder, kinds, most)
    }

    fn refusal(&self, key: &str) -> Result<Option<(i64, u32)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row("SELECT at, times FROM refusals WHERE key = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn refused(&self, tx: &UserdataTx, key: &str, at: i64) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute(
            "INSERT INTO refusals (key, at, times) VALUES (?1, ?2, 1) ON CONFLICT(key) DO UPDATE SET at = excluded.at, times = times + 1",
            params![key, at],
        )?;
        Ok(())
    }

    fn refusals_under(&self, prefix: &str) -> Result<Vec<String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut q = db.prepare("SELECT key FROM refusals WHERE substr(key, 1, length(?1)) = ?1")?;
        let keys = q.query_map([prefix], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(keys)
    }

    fn answered(&self, tx: &UserdataTx, key: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("DELETE FROM refusals WHERE key = ?1", [key])?;
        Ok(())
    }

    fn words_of(&self, subject: &str, source: &str) -> Result<Vec<RawWord>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT word, kind, weight FROM words WHERE subject = ?1 AND source = ?2 ORDER BY word")?;
        let rows = st.query_map(params![subject, source], |r| Ok(RawWord { word: r.get(0)?, kind: r.get(1)?, weight: r.get(2)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_words(&self, tx: &UserdataTx, subject: &str, source: &str, words: &[RawWord], ok: bool, at: i64) -> Result<()> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        if ok {
            tx.execute("DELETE FROM words WHERE subject = ?1 AND source = ?2", params![subject, source])?;
            let mut ins = tx.prepare_cached("INSERT OR REPLACE INTO words (subject, source, word, kind, weight, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
            for w in words {
                ins.execute(params![subject, source, w.word, w.kind, w.weight, at])?;
            }
        }
        tx.execute("INSERT OR REPLACE INTO words_asked (subject, source, at, ok) VALUES (?1, ?2, ?3, ?4)", params![subject, source, at, ok])?;
        Ok(())
    }

    fn words_asked_at(&self, source: &str) -> Result<std::collections::HashMap<String, i64>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT subject, at FROM words_asked WHERE source = ?1")?;
        let rows = st.query_map([source], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn subjects_with_words(&self, source: &str) -> Result<std::collections::HashSet<String>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT DISTINCT subject FROM words WHERE source = ?1")?;
        let rows = st.query_map([source], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn asked_all(&self, only: Option<&str>) -> Result<std::collections::HashMap<String, Vec<(String, bool)>>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(match only {
            Some(_) => "SELECT subject, source, ok FROM words_asked WHERE subject = ?1 ORDER BY source",
            None => "SELECT subject, source, ok FROM words_asked ORDER BY subject, source",
        })?;
        let mut out: std::collections::HashMap<String, Vec<(String, bool)>> = std::collections::HashMap::new();
        for row in st.query_map(rusqlite::params_from_iter(only), |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))? {
            let (subject, source, ok) = row?;
            out.entry(subject).or_default().push((source, ok));
        }
        Ok(out)
    }

    fn all_words(&self) -> Result<Vec<(String, String, String, String, f64)>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT subject, source, word, kind, weight FROM words")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn all_track_words(&self) -> Result<Vec<(String, String, Vec<String>)>> {
        // SE2: the base's tables read here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT track, kind, words FROM track_words")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (t, k, w) = row?;
            out.push((t, k, serde_json::from_str(&w).unwrap_or_default()));
        }
        Ok(out)
    }

    fn set_track_words(&self, tx: &UserdataTx, track: &str, kind: &str, words: Option<&[String]>) -> Result<()> {
        // SE2: the base's tables written here, made as the base.
        let _base = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Base>();
        // SE1: the words kept or taken away, in one transaction.
        match words {
            Some(w) => tx.execute(
                "INSERT INTO track_words (track, kind, words, at) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (track, kind) DO UPDATE SET words = excluded.words, at = excluded.at",
                params![track, kind, serde_json::to_string(w)?, cratarr_store::userdata::now_ms()],
            )?,
            None => tx.execute("DELETE FROM track_words WHERE track = ?1 AND kind = ?2", params![track, kind])?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests;
