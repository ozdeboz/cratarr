pub mod tags;
use cratarr_core::db::file::UserdataTx;
use anyhow::Result;
use rusqlite::params;
use cratarr_store::userdata::UserData;

/// What catalogue asks of the user data.
pub trait CatalogueData {
    /// When albums were first added, where known better than the catalogue (`origin` says from where).
    fn set_added(&self, tx: &UserdataTx, album: &str, at: i64, origin: &str) -> Result<()>;

    /// `set_added` for many albums, all or none.
    fn set_added_many(&self, tx: &UserdataTx, albums: &[(String, i64)], origin: &str) -> Result<()>;

    fn added(&self) -> Result<std::collections::HashMap<String, i64>>;

    /// An album's tags, in the order they were added.
    fn tags_of(&self, album: &str) -> Result<Vec<String>>;

    /// Every album's tags: (album, tag), the library's words read them (`app::words`).
    fn all_album_tags(&self) -> Result<Vec<(String, String)>>;

    /// Adds a tag; `false` when the album had it already.
    fn add_tag(&self, tx: &UserdataTx, album: &str, tag: &str) -> Result<bool>;

    /// Removes a tag; `false` when the album did not have it.
    fn remove_tag(&self, tx: &UserdataTx, album: &str, tag: &str) -> Result<bool>;

    /// Removes every tag of an album and says which there were.
    fn clear_tags(&self, tx: &UserdataTx, album: &str) -> Result<Vec<String>>;

    /// Every tag in use, with how many albums carry it.
    fn all_tags(&self) -> Result<Vec<(String, u32)>>;

    /// The albums carrying a tag, most recently tagged first.
    fn albums_tagged(&self, tag: &str) -> Result<Vec<String>>;
}

impl CatalogueData for UserData {
    fn set_added(&self, tx: &UserdataTx, album: &str, at: i64, origin: &str) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        tx.execute(
            "INSERT INTO added (album, at, origin) VALUES (?1, ?2, ?3) ON CONFLICT (album) DO UPDATE SET at = min(added.at, excluded.at)",
            params![album, at, origin],
        )?;
        Ok(())
    }

    fn set_added_many(&self, tx: &UserdataTx, albums: &[(String, i64)], origin: &str) -> Result<()> {
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO added (album, at, origin) VALUES (?1, ?2, ?3) ON CONFLICT (album) DO UPDATE SET at = min(added.at, excluded.at)",
            )?;
            for (album, at) in albums {
                st.execute(params![album, at, origin])?;
            }
        }
        Ok(())
    }

    fn added(&self) -> Result<std::collections::HashMap<String, i64>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT album, at FROM added")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn tags_of(&self, album: &str) -> Result<Vec<String>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT tag FROM album_tags WHERE album = ?1 ORDER BY at, tag")?;
        let rows = st.query_map([album], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn all_album_tags(&self) -> Result<Vec<(String, String)>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, tag FROM album_tags")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn add_tag(&self, tx: &UserdataTx, album: &str, tag: &str) -> Result<bool> {
        let Some(tag) = tags::clean(tag) else { return Ok(false) };
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let n = tx.execute("INSERT OR IGNORE INTO album_tags (album, tag, at) VALUES (?1, ?2, ?3)", params![album, tag, tags::now()])?;
        Ok(n > 0)
    }

    fn remove_tag(&self, tx: &UserdataTx, album: &str, tag: &str) -> Result<bool> {
        let Some(tag) = tags::clean(tag) else { return Ok(false) };
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        Ok(tx.execute("DELETE FROM album_tags WHERE album = ?1 AND tag = ?2", params![album, tag])? > 0)
    }

    fn clear_tags(&self, tx: &UserdataTx, album: &str) -> Result<Vec<String>> {
        // SE1: the tags taken off and what they were, in one transaction.
        let _as = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
        let mut st = tx.prepare_cached("DELETE FROM album_tags WHERE album = ?1 RETURNING tag")?;
        let rows = st.query_map([album], |r| r.get::<_, String>(0))?;
        let mut removed: Vec<String> = rows.collect::<rusqlite::Result<_>>()?;
        removed.sort();
        Ok(removed)
    }

    fn all_tags(&self) -> Result<Vec<(String, u32)>> {
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT tag, count(*) FROM album_tags GROUP BY tag ORDER BY tag")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u32)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn albums_tagged(&self, tag: &str) -> Result<Vec<String>> {
        let Some(tag) = tags::clean(tag) else { return Ok(Vec::new()) };
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album FROM album_tags WHERE tag = ?1 ORDER BY at DESC, album")?;
        let rows = st.query_map([tag], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
