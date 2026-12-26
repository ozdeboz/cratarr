use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use rusqlite::params;
use cratarr_store::userdata::UserData;
use cratarr_store::userdata::parts::annotations::NO_FOLDER;
use cratarr_store::userdata::Review;

/// What incoming asks of the user data.
pub trait IncomingData {
    /// An album's review (promoted or rejected from Incoming) as asked by its id, and the undo key of what was done: of its
    /// copy waiting in catalogue folder `folder`, or with none waiting the last said of it. One from before copies goes for any.
    fn review(&self, album: &str, folder: Option<FolderKey>) -> Result<Option<Review>>;

    /// `base` stands in the table only for the rows of 0.15, which the first start finds through it: a new one's is the record.
    fn set_review(&self, tx: &UserdataTx, r: &Review) -> Result<()>;

    /// Back to unreviewed.
    fn clear_review(&self, tx: &UserdataTx, album: &str, folder: FolderKey) -> Result<()>;

    /// What hearing a record's copy in catalogue folder `folder` found (`app::intake_card`), and when; with none named, the
    /// last heard of the record. One from before copies goes for any.
    fn intake_heard(&self, album: &str, folder: Option<FolderKey>) -> Result<Option<(i64, String)>>;

    fn set_intake_heard(&self, tx: &UserdataTx, album: &str, folder: Option<FolderKey>, at: i64, heard: &str) -> Result<()>;

    /// The discs each album's tracks are on in the release that holds it (0.13), by album.
    fn album_discs(&self) -> Result<std::collections::HashMap<String, u32>>;
}

impl IncomingData for UserData {
    fn review(&self, album: &str, folder: Option<FolderKey>) -> Result<Option<Review>> {
        // SE2: the incoming's album_review read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!(
            "SELECT album, folder, state, at, undo, name, album_artist FROM album_review
             WHERE album = ?1 AND (?2 IS NULL OR folder = ?2 OR folder = {NO_FOLDER}) ORDER BY at DESC LIMIT 1"
        ))?;
        Ok(st
            .query_map(params![album, folder.map(FolderKey::number)], |r| {
                Ok(Review {
                    album: r.get(0)?,
                    folder: FolderKey::of_row(r.get(1)?),
                    state: r.get(2)?,
                    at: r.get(3)?,
                    undo: r.get(4)?,
                    name: r.get(5)?,
                    album_artist: r.get(6)?,
                })
            })?
            .next()
            .transpose()?)
    }

    fn set_review(&self, tx: &UserdataTx, r: &Review) -> Result<()> {
        // SE2: the incoming's album_review written here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        tx.execute(
            "INSERT OR REPLACE INTO album_review (album, folder, base, state, at, undo, name, album_artist) VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, ?7)",
            params![r.album, r.folder.number(), r.state, r.at, r.undo, r.name, r.album_artist],
        )?;
        Ok(())
    }

    fn clear_review(&self, tx: &UserdataTx, album: &str, folder: FolderKey) -> Result<()> {
        // SE2: the incoming's album_review written here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        tx.execute("DELETE FROM album_review WHERE album = ?1 AND folder = ?2", params![album, folder.number()])?;
        Ok(())
    }

    fn intake_heard(&self, album: &str, folder: Option<FolderKey>) -> Result<Option<(i64, String)>> {
        // SE2: the incoming's intake_heard read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached(&format!("SELECT at, heard FROM intake_heard WHERE album = ?1 AND (?2 IS NULL OR folder = ?2 OR folder = {}) ORDER BY at DESC LIMIT 1", cratarr_store::userdata::parts::annotations::NO_FOLDER))?;
        Ok(st.query_map(params![album, folder.map(FolderKey::number)], |r| Ok((r.get(0)?, r.get(1)?)))?.next().transpose()?)
    }

    fn set_intake_heard(&self, tx: &UserdataTx, album: &str, folder: Option<FolderKey>, at: i64, heard: &str) -> Result<()> {
        // SE2: the incoming's intake_heard written here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        tx.execute("INSERT OR REPLACE INTO intake_heard (album, folder, at, heard) VALUES (?1, ?2, ?3, ?4)", params![album, folder.map_or(cratarr_store::userdata::parts::annotations::NO_FOLDER, FolderKey::number), at, heard])?;
        Ok(())
    }

    fn album_discs(&self) -> Result<std::collections::HashMap<String, u32>> {
        // SE2: the incoming's album_complete read here, made as the incoming.
        let _incoming = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Incoming>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album, discs FROM album_complete WHERE discs IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.clamp(0, i64::from(u32::MAX)) as u32)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
#[path = "incoming_data_tests.rs"]
mod incoming_data_tests;
