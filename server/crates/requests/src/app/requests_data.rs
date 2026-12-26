//! Requests's methods on the user data, as an extension trait the move made.

use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;

use anyhow::Result;

/// Whose request `id` is, where `written` (a write changed it): read in the write's own transaction.
fn whose_if(tx: &Connection, id: i64, written: bool) -> rusqlite::Result<Option<String>> {
    if !written {
        return Ok(None);
    }
    tx.query_row("SELECT user FROM request WHERE id = ?1", [id], |r| r.get(0)).optional()
}

/// The account's other open request of `record` beside request `id`, `id` open too (W6): the one kept where `id` is closed as asked
/// twice, the oldest where there are several.
fn open_beside(db: &Connection, id: i64, record: i64) -> Result<Option<i64>> {
    // SE2: the requests' tables read here, made as the requests.
    let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
    Ok(db
        .query_row(
            "SELECT o.id FROM request r JOIN request o ON o.id != r.id AND o.user = r.user AND o.record = ?2 AND o.status IN ('pending', 'approved')
             WHERE r.id = ?1 AND r.status IN ('pending', 'approved') ORDER BY o.id LIMIT 1",
            params![id, record],
            |r| r.get(0),
        )
        .optional()?)
}

fn request_row(r: &rusqlite::Row) -> rusqlite::Result<Request> {
    Ok(Request {
        id: r.get(0)?,
        user: AccountId::from_raw(r.get::<_, String>(1)?),
        album_key: AlbumKey::from_raw(r.get::<_, String>(2)?),
        artist_key: r.get(3)?,
        release_group: r.get(4)?,
        album: r.get(5)?,
        artist: r.get(6)?,
        year: r.get(7)?,
        cover: r.get(8)?,
        at: r.get(9)?,
        status: r.get(10)?,
        reason: r.get(11)?,
        decided_by: r.get(12)?,
        decided_at: r.get(13)?,
        fetched: r.get(14)?,
        record: r.get(15)?,
    })
}

/// What requests asks of the user data.
pub trait RequestsData {
    /// A part of the migration report (`put_migration_part`), in a transaction of its own.
    fn set_migration_part(&self, tx: &UserdataTx, part: &str, report: &serde_json::Value) -> Result<()>;

    /// Whether the server is short of space, as `room::space` read it now.
    fn keep_short(&self, short: bool);

    /// Every record the user data names by its id for life (`ids::records_named`), wherever `NAMING` looks: a heart, plays or a
    /// rating, its words and tags, a review, what an import brought (Z5: a record not had is never forgotten while it does, as an
    /// artist is not). Blocking.
    fn records_named(&self) -> Result<std::collections::BTreeSet<i64>>;

    /// An album's page on Bandcamp as last looked for (`Some(None)`: looked for, not found), and when.
    fn bandcamp_found(&self, album: &cratarr_domain::ids::AlbumKey) -> Result<Option<(i64, Option<String>)>>;

    /// The release group an album's page on Bandcamp was found by (W1), where Discover found it by one: what a Want of it sends.
    fn bandcamp_found_group(&self, page: &str) -> Result<Option<String>>;

    /// Every album page found on Bandcamp since `since` (epoch seconds), by the album's key: what lists of albums not in
    /// the library show without looking again (0.9.5).
    fn bandcamp_pages(&self, since: i64) -> Result<std::collections::HashMap<String, String>>;

    /// Whether Discover's search found this album page by a name (its memory, `bandcamp_found`): a guess, never a record's reference
    /// (SCENARIOS-DC3 ENT.16; SCENARIOS-LOOKUPS LK.P3).
    fn bandcamp_found_page(&self, page: &str) -> Result<bool>;

    fn set_bandcamp_found(&self, tx: &UserdataTx, album: &cratarr_domain::ids::AlbumKey, at: i64, page: Option<&str>) -> Result<()>;

    /// `account`'s requests changed, told once `tx` commits (none: nothing written).
    fn tell_requests(&self, tx: &UserdataTx, account: Option<String>);

    /// A request kept (decision 0070): its id.
    fn add_request(&self, tx: &UserdataTx, r: &Request) -> Result<i64>;

    /// Requests, newest first: `user`'s own, or everyone's (`None`); only those of `status` when given.
    fn requests(&self, user: Option<&AccountId>, status: Option<&str>, limit: usize) -> Result<Vec<Request>>;

    /// Requests as `requests` reads them, older than request `before` (the last one shown: a cursor, never an offset), at most
    /// `limit`; none given, the newest (issue #2).
    /// The cursor is the shown request's place in that order (its time, then its id), so one at the same second is neither skipped
    /// nor shown twice; a cursor no longer kept reads none.
    fn requests_before(&self, user: Option<&AccountId>, status: Option<&str>, limit: usize, before: Option<i64>) -> Result<Vec<Request>>;

    /// How many requests there are, as `requests` would read them with no limit (issue #2: the page's totals).
    fn request_count(&self, user: Option<&AccountId>, status: Option<&str>) -> Result<usize>;

    fn request(&self, id: i64) -> Result<Option<Request>>;

    /// A request answered, withdrawn or closed: its status, why, by whom (now), where it still has the status it was read with
    /// (`from`, W6): an answer meanwhile wins. Whether it was written.
    fn set_request_status(&self, tx: &UserdataTx, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>) -> Result<bool>;

    /// A request a Delete closed, put back by its Undo as it was (Y4): its status, why, by whom and when, where it still has the
    /// status the Delete gave it (`from`): an answer since wins, and so does a newer open request of the account's of its record (one
    /// open request a record, W6), quietly (V9). Whether it was written.
    fn restore_request_status(&self, tx: &UserdataTx, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>, at: Option<i64>) -> Result<bool>;

    /// A request's status written by `sql` (SET_STATUS, narrowed or not): its status, why, by whom and when, where it still has
    /// `from`. Whether it was written; its account told.
    fn status_written(&self, tx: &UserdataTx, sql: &str, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>, at: &dyn rusqlite::ToSql) -> Result<bool>;

    /// The account's open request (pending or approved) of a record, else of an album's key (W6): looked for by these among all its
    /// requests, not its newest.
    fn open_request(&self, user: &AccountId, record: Option<i64>, key: &AlbumKey) -> Result<Option<Request>>;

    /// What the fetcher said of a request it was handed.
    fn set_request_fetched(&self, tx: &UserdataTx, id: i64, said: &str) -> Result<()>;

    /// The release group a request was handed to Lidarr by, kept where it was asked with none (X1): what Lidarr is told to stop by.
    fn keep_request_group(&self, tx: &UserdataTx, id: i64, group: &str) -> Result<()>;

    /// Every request's record, as (request, record): none where it has none. Blocking.
    fn request_records(&self) -> Result<Vec<(i64, Option<i64>)>>;

    /// A request given its record again (R19): the one it named is gone from the catalogue. The request it was closed beside as asked
    /// twice, where it was (W6; X7: the step's report lists it). Blocking.
    fn set_request_record(&self, tx: &UserdataTx, id: i64, record: i64) -> Result<Option<i64>>;

    /// Its `requests_changed`, read by a handle's method (an accessor the move made).
    fn requests_changed(&self) -> &tokio::sync::broadcast::Sender<RequestsChanged>;

    /// Its `short`, read by a handle's method (an accessor the move made).
    fn short(&self) -> &std::sync::atomic::AtomicBool;

    /// The ids for life of one kind the user data names wherever `NAMING` looks, `prefix` theirs (`al-`, `ar-`), each value read
    /// by `read`.
    fn named_by(&self, prefix: &str, read: fn(&str) -> Vec<i64>) -> Result<std::collections::BTreeSet<i64>>;
}

impl RequestsData for UserData {
    fn set_migration_part(&self, tx: &UserdataTx, part: &str, report: &serde_json::Value) -> Result<()> {
        Ok(put_migration_part(tx, part, report)?)
    }

    fn keep_short(&self, short: bool) {
        self.short().store(short, std::sync::atomic::Ordering::Relaxed);
    }

    fn records_named(&self) -> Result<std::collections::BTreeSet<i64>> {
        self.named_by("al-", |text| cratarr_domain::ids::served::records_named(text).collect())
    }

    fn bandcamp_found(&self, album: &cratarr_domain::ids::AlbumKey) -> Result<Option<(i64, Option<String>)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row("SELECT at, page FROM bandcamp_found WHERE album = ?1", [album.as_str()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn bandcamp_found_group(&self, page: &str) -> Result<Option<String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album FROM bandcamp_found WHERE page = ?1 ORDER BY at DESC")?;
        let keys: Vec<String> = st.query_map([page], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(keys.into_iter().find(|k| is_mbid(k)))
    }

    fn bandcamp_pages(&self, since: i64) -> Result<std::collections::HashMap<String, String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, page FROM bandcamp_found WHERE at >= ?1 AND page IS NOT NULL")?;
        let rows = st.query_map([since], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn bandcamp_found_page(&self, page: &str) -> Result<bool> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.prepare_cached("SELECT 1 FROM bandcamp_found WHERE page = ?1")?.exists([page])?)
    }

    fn set_bandcamp_found(&self, tx: &UserdataTx, album: &cratarr_domain::ids::AlbumKey, at: i64, page: Option<&str>) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO bandcamp_found (album, at, page) VALUES (?1, ?2, ?3)", params![album.as_str(), at, page])?;
        Ok(())
    }

    fn tell_requests(&self, tx: &UserdataTx, account: Option<String>) {
        if let Some(account) = account {
            let changed = self.requests_changed().clone();
            tx.after_commit(move || {
                let _ = changed.send(RequestsChanged { account: AccountId::from_raw(account) });
            });
        }
    }

    fn add_request(&self, tx: &UserdataTx, r: &Request) -> Result<i64> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        // SE1: the request and its id, in its caller's transaction.
        tx.execute(
            "INSERT INTO request (user, album_key, artist_key, release_group, album, artist, year, cover, at, status, reason, decided_by, decided_at, fetched, record)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![r.user.as_str(), r.album_key.as_str(), r.artist_key, r.release_group, r.album, r.artist, r.year, r.cover, r.at, r.status, r.reason, r.decided_by, r.decided_at, r.fetched, r.record],
        )?;
        let id = tx.last_insert_rowid();
        self.tell_requests(tx, Some(r.user.as_str().to_string()));
        Ok(id)
    }

    fn requests(&self, user: Option<&AccountId>, status: Option<&str>, limit: usize) -> Result<Vec<Request>> {
        self.requests_before(user, status, limit, None)
    }

    fn requests_before(&self, user: Option<&AccountId>, status: Option<&str>, limit: usize, before: Option<i64>) -> Result<Vec<Request>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!(
            "SELECT {REQUEST_COLUMNS} FROM request WHERE (?1 IS NULL OR user = ?1) AND (?2 IS NULL OR status = ?2)
             AND (?4 IS NULL OR (at, id) < (SELECT at, id FROM request WHERE id = ?4)) ORDER BY at DESC, id DESC LIMIT ?3"
        ))?;
        let rows = st.query_map(params![user.map(AccountId::as_str), status, limit as i64, before], request_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn request_count(&self, user: Option<&AccountId>, status: Option<&str>) -> Result<usize> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let n: i64 = self.reader()?.query_row(
            "SELECT COUNT(*) FROM request WHERE (?1 IS NULL OR user = ?1) AND (?2 IS NULL OR status = ?2)",
            params![user.map(AccountId::as_str), status],
            |r| r.get(0),
        )?;
        Ok(usize::try_from(n).unwrap_or(0))
    }

    fn request(&self, id: i64) -> Result<Option<Request>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row(&format!("SELECT {REQUEST_COLUMNS} FROM request WHERE id = ?1"), [id], request_row).optional()?)
    }

    fn set_request_status(&self, tx: &UserdataTx, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>) -> Result<bool> {
        self.status_written(tx, SET_STATUS, id, from, status, reason, by, &now())
    }

    fn restore_request_status(&self, tx: &UserdataTx, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>, at: Option<i64>) -> Result<bool> {
        let sql = format!(
            "{SET_STATUS}
                 AND NOT (?2 IN ('pending', 'approved') AND record IS NOT NULL AND EXISTS (SELECT 1 FROM request o WHERE o.user = request.user
                   AND o.record = request.record AND o.id != request.id AND o.status IN ('pending', 'approved')))"
        );
        self.status_written(tx, &sql, id, from, status, reason, by, &at)
    }

    #[allow(clippy::too_many_arguments)]
    fn status_written(&self, tx: &UserdataTx, sql: &str, id: i64, from: &str, status: &str, reason: Option<&str>, by: Option<&AccountId>, at: &dyn rusqlite::ToSql) -> Result<bool> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let n = tx.execute(sql, params![id, status, reason, by.map(AccountId::as_str), at, from])?;
        let changed = whose_if(tx, id, n > 0)?;
        let written = changed.is_some();
        self.tell_requests(tx, changed);
        Ok(written)
    }

    fn open_request(&self, user: &AccountId, record: Option<i64>, key: &AlbumKey) -> Result<Option<Request>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self
            .reader()?
            .query_row(
                &format!("SELECT {REQUEST_COLUMNS} FROM request WHERE user = ?1 AND status IN ('pending', 'approved') AND (record = ?2 OR album_key = ?3) ORDER BY record = ?2 DESC, id LIMIT 1"),
                params![user.as_str(), record, key.as_str()],
                request_row,
            )
            .optional()?)
    }

    fn set_request_fetched(&self, tx: &UserdataTx, id: i64, said: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("UPDATE request SET fetched = ?2 WHERE id = ?1", params![id, said])?;
        Ok(())
    }

    fn keep_request_group(&self, tx: &UserdataTx, id: i64, group: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("UPDATE request SET release_group = ?2 WHERE id = ?1 AND release_group IS NULL", params![id, group])?;
        Ok(())
    }

    fn request_records(&self) -> Result<Vec<(i64, Option<i64>)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare("SELECT id, record FROM request ORDER BY id")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn set_request_record(&self, tx: &UserdataTx, id: i64, record: i64) -> Result<Option<i64>> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        // SE1: the second request closed and the record set together, in its caller's transaction.
        // A second open request of the account's for that record (the step finding two of one album) is closed as asked twice first
        // (W6: one open request of an account's for a record).
        let kept = open_beside(tx, id, record)?;
        let closed = tx.execute(
            "UPDATE request SET status = 'cancelled', reason = 'Asked twice', decided_at = ?3 WHERE id = ?1 AND status IN ('pending', 'approved')
                 AND EXISTS (SELECT 1 FROM request o WHERE o.id != ?1 AND o.user = request.user AND o.record = ?2 AND o.status IN ('pending', 'approved'))",
            params![id, record, now()],
        )? > 0;
        let set = tx.execute("UPDATE request SET record = ?2 WHERE id = ?1", params![id, record])? > 0;
        self.tell_requests(tx, whose_if(tx, id, set || closed)?);
        Ok(kept.filter(|_| closed))
    }

    fn requests_changed(&self) -> &tokio::sync::broadcast::Sender<RequestsChanged> {
        &self.requests_changed_field()
    }

    fn short(&self) -> &std::sync::atomic::AtomicBool {
        &self.short_field()
    }

    fn named_by(&self, prefix: &str, read: fn(&str) -> Vec<i64>) -> Result<std::collections::BTreeSet<i64>> {
        let db = self.reader()?;
        let mut named = std::collections::BTreeSet::new();
        for (table, column) in NAMING {
            let mut st = db.prepare(&format!("SELECT DISTINCT {column} FROM {table} WHERE {column} LIKE '%{prefix}%'"))?;
            for text in st.query_map([], |r| r.get::<_, String>(0))? {
                named.extend(read(&text?));
            }
        }
        Ok(named)
    }
}
pub use cratarr_store::userdata::Request;
use cratarr_store::userdata::UserData;
use cratarr_base::app::base_data::userdata::put_migration_part;
use rusqlite::OptionalExtension;
use rusqlite::params;
use cratarr_store::userdata::is_mbid;
use cratarr_domain::ids::AlbumKey;
use rusqlite::Connection;
use cratarr_store::userdata::now;
use cratarr_store::userdata::parts::requests::REQUEST_COLUMNS;
use cratarr_store::userdata::RequestsChanged;
use cratarr_store::userdata::parts::requests::SET_STATUS;
use cratarr_store::userdata::NAMING;

#[cfg(test)]
#[path = "requests_data_tests.rs"]
mod requests_data_tests;
