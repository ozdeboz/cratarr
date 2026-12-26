//! Playing's methods on the user data, as an extension trait the move made.

pub mod visuals;

use anyhow::Result;
#[cfg(test)]
use rusqlite::Connection;

/// What playing asks of the user data.
pub trait PlayingData {
    /// The highest record or artist id for life the user data names (`ids::highest_named`), 0 for none: with the JSON stores,
    /// what a fresh start of lost ids must number above. Blocking.
    fn top_named(&self) -> Result<i64>;

    /// Where the user data names tracks (0101: what a fresh start of lost track ids leaves pointing at nothing): per
    /// table, the rows that name one, and the highest track id named anywhere. Blocking.
    fn track_references(&self) -> Result<(Vec<(&'static str, u64)>, i64)>;

    /// The queues the apps of an account saved (Subsonic `savePlayQueue`, decision 0033 step 5), one per app.
    fn app_queues(&self, user: &AccountId) -> Result<Vec<AppQueue>>;

    /// Keeps an app's queue in place of the one it saved before; an empty one is taken away (OpenSubsonic: a save
    /// without songs clears).
    fn save_app_queue(&self, tx: &UserdataTx, user: &AccountId, q: &AppQueue) -> Result<()>;

    /// Keeps a position in a song (`pid`: its persistent id), replacing the one kept before.
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn set_bookmark(&self, tx: &UserdataTx, user: &AccountId, item: &str, pid: Option<&str>, position_ms: u64, comment: &str, by: Option<&AccountId>) -> Result<()>;

    /// A user's bookmarks, the last changed first.
    fn bookmarks(&self, user: &AccountId) -> Result<Vec<Bookmark>>;

    fn delete_bookmark(&self, tx: &UserdataTx, user: &AccountId, item: &str) -> Result<()>;

    /// A user's snapshots of the visuals and, another's, those of `library` (the owner's: every account's presets),
    /// marked shared; the user's own first, each the newest first.
    fn snapshots(&self, user: &AccountId, library: Option<&str>) -> Result<Vec<visuals::Snapshot>>;

    /// A snapshot kept, under a new id.
    fn add_snapshot(&self, tx: &UserdataTx, user: &AccountId, name: &str, settings: &serde_json::Value, picture: Option<&str>) -> Result<visuals::Snapshot>;

    /// A snapshot renamed, given another picture, or saved over with other settings (whichever are given; its time kept);
    /// `None` where the user has none by that id.
    fn change_snapshot(&self, tx: &UserdataTx, user: &AccountId, id: &str, name: Option<&str>, picture: Option<&str>, settings: Option<&serde_json::Value>) -> Result<Option<visuals::Snapshot>>;

    /// A rating kept.
    fn add_rating(&self, tx: &UserdataTx, user: &AccountId, r: &visuals::Rating) -> Result<()>;

    /// A user's ratings, the oldest first (as they were given).
    fn ratings(&self, user: &AccountId) -> Result<Vec<visuals::Rating>>;

    /// What a user's governor learned, if anything.
    fn learned(&self, user: &AccountId) -> Result<Option<visuals::Learned>>;

    /// Whether there was such a snapshot to delete.
    fn delete_snapshot(&self, tx: &UserdataTx, user: &AccountId, id: &str) -> Result<bool>;
}

impl PlayingData for UserData {
    fn top_named(&self) -> Result<i64> {
        let db = self.reader()?;
        let mut top = 0;
        for (table, column) in NAMING {
            let mut st = db.prepare(&format!("SELECT DISTINCT {column} FROM {table} WHERE {column} LIKE '%al-%' OR {column} LIKE '%ar-%'"))?;
            for text in st.query_map([], |r| r.get::<_, String>(0))? {
                top = top.max(cratarr_domain::ids::served::highest_named(&text?));
            }
        }
        Ok(top)
    }

    fn track_references(&self) -> Result<(Vec<(&'static str, u64)>, i64)> {
        let db = self.reader()?;
        let one_each: [(&'static str, &str); 7] = [
            ("annotation", "item"),
            ("bookmark", "item"),
            ("imported", "item"),
            ("plays", "song"),
            ("scrobble_queue", "song"),
            ("track_words", "track"),
            ("playlist_item", "track"),
        ];
        let (mut rows, mut top) = (Vec::new(), 0i64);
        for (table, column) in one_each {
            let (n, highest): (i64, Option<i64>) = db.query_row(
                &format!("SELECT COUNT(*), MAX(CAST(SUBSTR({column}, 4) AS INTEGER)) FROM {table} WHERE {column} LIKE 'tr-%'"),
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if n > 0 {
                rows.push((table, n as u64));
            }
            top = top.max(highest.unwrap_or(0));
        }
        // The apps' queues: a list each.
        let mut st = db.prepare("SELECT songs FROM app_queue")?;
        let mut queues = 0u64;
        for songs in st.query_map([], |r| r.get::<_, String>(0))? {
            let ids: Vec<i64> = songs?.split(',').filter_map(cratarr_rules::ids::track_of).collect();
            if let Some(highest) = ids.iter().max() {
                queues += 1;
                top = top.max(*highest);
            }
        }
        if queues > 0 {
            rows.push(("app_queue", queues));
        }
        Ok((rows, top))
    }

    fn app_queues(&self, user: &AccountId) -> Result<Vec<AppQueue>> {
        // SE2: the playing's app_queue read here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT client, songs, current, position_ms, changed FROM app_queue WHERE user = ?1")?;
        let rows = st.query_map([user.as_str()], |r| {
            let songs: String = r.get(1)?;
            Ok(AppQueue {
                client: r.get(0)?,
                songs: songs.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                current: r.get::<_, Option<i64>>(2)?.and_then(|i| usize::try_from(i).ok()),
                position_ms: r.get::<_, i64>(3)?.max(0) as u64,
                changed: r.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<_>>().map_err(Into::into)
    }

    fn save_app_queue(&self, tx: &UserdataTx, user: &AccountId, q: &AppQueue) -> Result<()> {
        // SE2: the playing's app_queue written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        // SE1: the queue kept or taken away, in one transaction.
        if q.songs.is_empty() {
            tx.execute("DELETE FROM app_queue WHERE user = ?1 AND client = ?2", params![user.as_str(), q.client])?;
        } else {
            tx.execute(
                "INSERT OR REPLACE INTO app_queue (user, client, songs, current, position_ms, changed) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![user.as_str(), q.client, q.songs.join(","), q.current.map(|i| i as i64), q.position_ms as i64, q.changed],
            )?;
        }
        Ok(())
    }

    fn set_bookmark(&self, tx: &UserdataTx, user: &AccountId, item: &str, pid: Option<&str>, position_ms: u64, comment: &str, by: Option<&AccountId>) -> Result<()> {
        // SE2: the playing's bookmark written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        tx.execute(
            "INSERT INTO bookmark (user, item, pid, position_ms, comment, created, changed, changed_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)
             ON CONFLICT (user, item) DO UPDATE SET pid = coalesce(excluded.pid, bookmark.pid), position_ms = excluded.position_ms,
               comment = excluded.comment, changed = excluded.changed, changed_by = excluded.changed_by",
            params![user.as_str(), item, pid, position_ms as i64, comment, now(), by.map(AccountId::as_str)],
        )?;
        Ok(())
    }

    fn bookmarks(&self, user: &AccountId) -> Result<Vec<Bookmark>> {
        // SE2: the playing's bookmark read here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT item, position_ms, comment, created, changed, changed_by FROM bookmark WHERE user = ?1 ORDER BY changed DESC, item",
        )?;
        let rows = st.query_map([user.as_str()], |r| {
            Ok(Bookmark {
                item: r.get(0)?,
                position_ms: r.get::<_, i64>(1)?.max(0) as u64,
                comment: r.get(2)?,
                created: r.get(3)?,
                changed: r.get(4)?,
                changed_by: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn delete_bookmark(&self, tx: &UserdataTx, user: &AccountId, item: &str) -> Result<()> {
        // SE2: the playing's bookmark written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        tx.execute("DELETE FROM bookmark WHERE user = ?1 AND item = ?2", params![user.as_str(), item])?;
        Ok(())
    }

    fn snapshots(&self, user: &AccountId, library: Option<&str>) -> Result<Vec<visuals::Snapshot>> {
        // SE2: the playing's visual_snapshot read here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let db = self.reader()?;
        let library = library.filter(|l| *l != user.as_str()).unwrap_or(user.as_str());
        let mut st = db.prepare_cached(&format!(
            "SELECT {SNAPSHOT_COLUMNS}, user <> ?1 FROM visual_snapshot WHERE user = ?1 OR user = ?2 ORDER BY user <> ?1, created DESC, rowid DESC"
        ))?;
        let rows = st.query_map(params![user.as_str(), library], visuals::snapshot_of)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn add_snapshot(&self, tx: &UserdataTx, user: &AccountId, name: &str, settings: &serde_json::Value, picture: Option<&str>) -> Result<visuals::Snapshot> {
        // SE2: the playing's visual_snapshot written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).map_err(|e| anyhow::anyhow!("random: {e}"))?;
        let id = cratarr_core::random::hex(&b);
        let created = now();
        tx.execute(
            "INSERT INTO visual_snapshot (user, id, name, settings, created, picture) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![user.as_str(), id, name, settings.to_string(), created, picture],
        )?;
        Ok(visuals::Snapshot { id, name: name.to_string(), settings: settings.clone(), created, picture: picture.map(str::to_string), shared: false })
    }

    fn change_snapshot(&self, tx: &UserdataTx, user: &AccountId, id: &str, name: Option<&str>, picture: Option<&str>, settings: Option<&serde_json::Value>) -> Result<Option<visuals::Snapshot>> {
        // SE2: the playing's visual_snapshot written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        // SE1: changed and read back, in one transaction.
        let changed = tx.execute(
            "UPDATE visual_snapshot SET name = coalesce(?3, name), picture = coalesce(?4, picture), settings = coalesce(?5, settings)
                   WHERE user = ?1 AND id = ?2",
            params![user.as_str(), id, name, picture, settings.map(|s| s.to_string())],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        Ok(tx
            .query_row(&format!("SELECT {SNAPSHOT_COLUMNS} FROM visual_snapshot WHERE user = ?1 AND id = ?2"), params![user.as_str(), id], visuals::snapshot_of)
            .optional()?)
    }

    fn add_rating(&self, tx: &UserdataTx, user: &AccountId, r: &visuals::Rating) -> Result<()> {
        // SE2: the playing's visual_rating written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        tx.execute(
            "INSERT INTO visual_rating (user, at, a, b, choice, track, context) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![user.as_str(), r.at, r.a.to_string(), r.b.to_string(), r.choice, r.track, r.context.to_string()],
        )?;
        Ok(())
    }

    fn ratings(&self, user: &AccountId) -> Result<Vec<visuals::Rating>> {
        // SE2: the playing's visual_rating read here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT at, a, b, choice, track, context FROM visual_rating WHERE user = ?1 ORDER BY at, rowid")?;
        let json = |s: String| serde_json::from_str(&s).unwrap_or(serde_json::Value::Null);
        let rows = st.query_map([user.as_str()], |r| {
            Ok(visuals::Rating { at: r.get(0)?, a: json(r.get(1)?), b: json(r.get(2)?), choice: r.get(3)?, track: r.get(4)?, context: json(r.get(5)?) })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn learned(&self, user: &AccountId) -> Result<Option<visuals::Learned>> {
        // SE2: the playing's visual_limits read here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        let db = self.reader()?;
        Ok(db
            .query_row("SELECT version, limits, at FROM visual_limits WHERE user = ?1", [user.as_str()], |r| {
                let limits: String = r.get(1)?;
                Ok(visuals::Learned { version: r.get(0)?, limits: serde_json::from_str(&limits).unwrap_or(serde_json::Value::Null), at: r.get(2)? })
            })
            .optional()?)
    }

    fn delete_snapshot(&self, tx: &UserdataTx, user: &AccountId, id: &str) -> Result<bool> {
        // SE2: the playing's visual_snapshot written here, made as the playing.
        let _playing = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Playing>();
        Ok(tx.execute("DELETE FROM visual_snapshot WHERE user = ?1 AND id = ?2", params![user.as_str(), id])? > 0)
    }
}
pub use cratarr_store::userdata::{AppQueue, Bookmark};
pub use crate::app::playing_data::visuals::{Snapshot, Learned, Rating};
use cratarr_store::userdata::NAMING;
use cratarr_store::userdata::UserData;
use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;
use rusqlite::params;
use cratarr_store::userdata::now;
use rusqlite::OptionalExtension;
use crate::app::playing_data::visuals::SNAPSHOT_COLUMNS;

#[cfg(test)]
mod tests;
