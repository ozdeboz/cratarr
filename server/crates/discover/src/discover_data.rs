use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AccountId;
use cratarr_domain::lookups::Looked;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use cratarr_store::userdata::{UserData, now};

/// An album answered in Discover, as kept (`discover_exclusions`).
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub key: String,
    pub artist_key: String,
    /// `no` (Not interested) or `hidden`.
    pub answer: String,
    pub at: i64,
    /// Its name and its artist's, its year and cover, where they were kept with the answer (from 0.9.3).
    pub name: Option<String>,
    pub artist: Option<String>,
    pub year: Option<i32>,
    pub cover: Option<String>,
}

/// What Discover last found for an account, ListenBrainz's picks for it and its Around let go of, with the plays they came from.
pub fn forget_looks(conn: &rusqlite::Connection, user: &AccountId) -> Result<()> {
    // SE2: the requests' tables written here, made as the requests.
    let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
    conn.execute("DELETE FROM discover_found WHERE user = ?1", [user.as_str()])?;
    conn.execute("DELETE FROM discover_picks WHERE user = ?1", [user.as_str()])?;
    conn.execute("DELETE FROM discover_around WHERE user = ?1", [user.as_str()])?;
    Ok(())
}

/// What discover asks of the user data.
pub trait DiscoverData {
    /// An artist's discography as Discover keeps it (JSON), and when it was read (decision 0069 amended).
    fn discography(&self, artist: &str) -> Result<Option<(i64, String)>>;

    fn set_discography(&self, tx: &UserdataTx, artist: &str, at: i64, groups: &str) -> Result<()>;

    /// Discover's suggestions for `user` as last looked up (JSON), and when (decision 0069).
    fn discover_found(&self, user: &AccountId) -> Result<Option<(i64, String)>>;

    /// When `discover_found` was looked up, and by how many nights in a row (LOOK-5), its cards not read.
    fn discover_looked(&self, user: &AccountId) -> Result<Option<Looked>>;

    fn set_discover_found(&self, tx: &UserdataTx, user: &AccountId, at: i64, found: &str) -> Result<()>;

    /// `discover_found` as `tx` sees it, for a change of what is kept.
    fn discover_found_in(&self, tx: &UserdataTx, user: &AccountId) -> Result<Option<(i64, String)>>;

    /// The accounts whose suggestions as last looked up have records MusicBrainz has not answered for (LOOK-1: a card's `owed`).
    fn discover_owed(&self) -> Result<Vec<AccountId>>;

    /// The picks a part of ListenBrainz's last answered with for `user`, there as `name` (JSON), and when (LOOK-2).
    fn discover_picks(&self, user: &AccountId, part: &str, name: &str) -> Result<Option<(i64, String)>>;

    fn set_discover_picks(&self, tx: &UserdataTx, user: &AccountId, part: &str, name: &str, at: i64, picks: &str) -> Result<()>;

    /// Discover's Around artists for `user` (JSON, 0.9.7).
    fn discover_around(&self, user: &AccountId) -> Result<Option<String>>;

    fn set_discover_around(&self, tx: &UserdataTx, user: &AccountId, state: &str) -> Result<()>;

    /// An album of Discover answered: `no` or `wanted`, kept by its key and its artist's.
    fn answer_discover(&self, tx: &UserdataTx, user: &AccountId, album: &str, artist: &str, answer: &str) -> Result<()>;

    /// What an answered album is called, kept with the answer (0.9.3: Insights' Discovery exclusions list it).
    #[expect(clippy::too_many_arguments, reason = "over the limit when it was set (decision 0117)")]
    fn name_discover_answer(&self, tx: &UserdataTx, user: &AccountId, album: &str, name: &str, artist: &str, year: Option<i32>, cover: Option<&str>) -> Result<()>;

    /// The albums `user` left out of Discover (Not interested and Hide; not those wanted), the newest first, with what
    /// is kept of them.
    fn discover_exclusions(&self, user: &AccountId) -> Result<Vec<Answer>>;

    /// Every Not interested for an artist taken back: they are suggested again.
    fn unanswer_discover_artist(&self, tx: &UserdataTx, user: &AccountId, artist: &str) -> Result<()>;

    /// An answer taken back (its Undo): the album is suggested again.
    fn unanswer_discover(&self, tx: &UserdataTx, user: &AccountId, album: &str) -> Result<()>;

    /// The albums `user` answered (their keys), and the artists twice said no to, or said no to as artists (theirs).
    fn discover_answered(&self, user: &AccountId) -> Result<(std::collections::HashSet<String>, std::collections::HashSet<String>)>;
}

impl DiscoverData for UserData {
    fn discography(&self, artist: &str) -> Result<Option<(i64, String)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row("SELECT at, groups FROM discography WHERE artist = ?1", [artist], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn set_discography(&self, tx: &UserdataTx, artist: &str, at: i64, groups: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO discography (artist, at, groups) VALUES (?1, ?2, ?3)", params![artist, at, groups])?;
        Ok(())
    }

    fn discover_found(&self, user: &AccountId) -> Result<Option<(i64, String)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row("SELECT at, found FROM discover_found WHERE user = ?1", [user.as_str()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn discover_looked(&self, user: &AccountId) -> Result<Option<Looked>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let looked = "SELECT at, coalesce(json_extract(found, '$.nights'), 0) FROM discover_found WHERE user = ?1";
        Ok(self.reader()?.query_row(looked, [user.as_str()], |r| Ok(Looked { at: r.get(0)?, nights: r.get(1)? })).optional()?)
    }

    fn set_discover_found(&self, tx: &UserdataTx, user: &AccountId, at: i64, found: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO discover_found (user, at, found) VALUES (?1, ?2, ?3)", params![user.as_str(), at, found])?;
        Ok(())
    }

    fn discover_found_in(&self, tx: &UserdataTx, user: &AccountId) -> Result<Option<(i64, String)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(tx.query_row("SELECT at, found FROM discover_found WHERE user = ?1", [user.as_str()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn discover_owed(&self) -> Result<Vec<AccountId>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT user FROM discover_found
             WHERE EXISTS (SELECT 1 FROM json_each(discover_found.found, '$.albums') AS card WHERE json_extract(card.value, '$.owed')) ORDER BY user",
        )?;
        Ok(st.query_map([], |r| r.get::<_, String>(0))?.map(|u| u.map(AccountId::from_raw)).collect::<rusqlite::Result<_>>()?)
    }

    fn discover_picks(&self, user: &AccountId, part: &str, name: &str) -> Result<Option<(i64, String)>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let picks = "SELECT at, picks FROM discover_picks WHERE user = ?1 AND part = ?2 AND name = ?3";
        Ok(self.reader()?.query_row(picks, params![user.as_str(), part, name], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn set_discover_picks(&self, tx: &UserdataTx, user: &AccountId, part: &str, name: &str, at: i64, picks: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO discover_picks (user, part, name, at, picks) VALUES (?1, ?2, ?3, ?4, ?5)", params![user.as_str(), part, name, at, picks])?;
        Ok(())
    }

    fn discover_around(&self, user: &AccountId) -> Result<Option<String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        Ok(self.reader()?.query_row("SELECT state FROM discover_around WHERE user = ?1", [user.as_str()], |r| r.get(0)).optional()?)
    }

    fn set_discover_around(&self, tx: &UserdataTx, user: &AccountId, state: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO discover_around (user, state) VALUES (?1, ?2)", params![user.as_str(), state])?;
        Ok(())
    }

    fn answer_discover(&self, tx: &UserdataTx, user: &AccountId, album: &str, artist: &str, answer: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute(
            "INSERT OR REPLACE INTO discover_answer (user, album, artist, answer, at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user.as_str(), album, artist, answer, now()],
        )?;
        Ok(())
    }

    fn name_discover_answer(&self, tx: &UserdataTx, user: &AccountId, album: &str, name: &str, artist: &str, year: Option<i32>, cover: Option<&str>) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute(
            "UPDATE discover_answer SET name = ?3, artist_name = ?4, year = ?5, cover = ?6 WHERE user = ?1 AND album = ?2",
            params![user.as_str(), album, name, artist, year, cover],
        )?;
        Ok(())
    }

    fn discover_exclusions(&self, user: &AccountId) -> Result<Vec<Answer>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(
            "SELECT album, artist, answer, at, name, artist_name, year, cover FROM discover_answer
             WHERE user = ?1 AND answer IN ('no', 'hidden', 'artist') ORDER BY at DESC",
        )?;
        let rows = st.query_map([user.as_str()], |r| {
            Ok(Answer {
                key: r.get(0)?,
                artist_key: r.get(1)?,
                answer: r.get(2)?,
                at: r.get(3)?,
                name: r.get(4)?,
                artist: r.get(5)?,
                year: r.get(6)?,
                cover: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn unanswer_discover_artist(&self, tx: &UserdataTx, user: &AccountId, artist: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("DELETE FROM discover_answer WHERE user = ?1 AND artist = ?2 AND answer IN ('no', 'artist')", params![user.as_str(), artist])?;
        Ok(())
    }

    fn unanswer_discover(&self, tx: &UserdataTx, user: &AccountId, album: &str) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("DELETE FROM discover_answer WHERE user = ?1 AND album = ?2", params![user.as_str(), album])?;
        Ok(())
    }

    fn discover_answered(&self, user: &AccountId) -> Result<(std::collections::HashSet<String>, std::collections::HashSet<String>)> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album FROM discover_answer WHERE user = ?1")?;
        let albums = st.query_map([user.as_str()], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        let mut st = db.prepare_cached(
            "SELECT artist FROM discover_answer WHERE user = ?1 AND answer IN ('no', 'artist') GROUP BY artist HAVING count(*) >= 2 OR max(answer = 'artist') = 1",
        )?;
        let artists = st.query_map([user.as_str()], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        Ok((albums, artists))
    }
}

#[cfg(test)]
#[path = "discover_data_tests.rs"]
mod discover_data_tests;
