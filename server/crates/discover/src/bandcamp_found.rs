//! Which page on Bandcamp Discover found an album by (`bandcamp_found`, by the album's key): the memory a Want and an open ask
//! whether a page a card shows is a guess.

use anyhow::Result;
use cratarr_core::db::file::UserdataTx;
use cratarr_domain::ids::AlbumKey;
use cratarr_store::userdata::{UserData, is_mbid};
use rusqlite::{OptionalExtension, params};

/// Which Bandcamp page an album was found by.
pub trait UserDataBandcampFound {
    /// The release group an album's page on Bandcamp was found by (W1), where Discover found it by one: what a Want of it sends.
    fn bandcamp_found_group(&self, page: &str) -> Result<Option<String>>;

    /// Whether this album page is a guess, found by a name or a title alone: never a record's reference as it is (BC-2). `named`: the
    /// one who sends it names the album besides, by its release group; a page found for a release group is itself what is asked for by
    /// one who names nothing else.
    fn bandcamp_guessed(&self, page: &str, named: bool) -> Result<bool>;

    /// The page Discover found an album by, where it found one: the first looked at for its record (BC-14).
    fn bandcamp_found_for(&self, album: &AlbumKey) -> Result<Option<String>>;

    fn set_bandcamp_found(&self, tx: &UserdataTx, album: &AlbumKey, at: i64, page: Option<&str>) -> Result<()>;
}

impl UserDataBandcampFound for UserData {
    fn bandcamp_found_group(&self, page: &str) -> Result<Option<String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album FROM bandcamp_found WHERE page = ?1 ORDER BY at DESC")?;
        let keys: Vec<String> = st.query_map([page], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(keys.into_iter().find(|k| is_mbid(k)))
    }

    fn bandcamp_guessed(&self, page: &str, named: bool) -> Result<bool> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let db = self.reader()?;
        let mut st = db.prepare_cached("SELECT album FROM bandcamp_found WHERE page = ?1")?;
        let found_by: Vec<String> = st.query_map([page], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(found_by.iter().any(|album| named || !is_mbid(album)))
    }

    fn bandcamp_found_for(&self, album: &AlbumKey) -> Result<Option<String>> {
        // SE2: the requests' tables read here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        let page = self.reader()?.prepare_cached("SELECT page FROM bandcamp_found WHERE album = ?1")?.query_row([album.as_str()], |r| r.get(0)).optional()?;
        Ok(page.flatten())
    }

    fn set_bandcamp_found(&self, tx: &UserdataTx, album: &AlbumKey, at: i64, page: Option<&str>) -> Result<()> {
        // SE2: the requests' tables written here, made as the requests.
        let _requests = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Requests>();
        tx.execute("INSERT OR REPLACE INTO bandcamp_found (album, at, page) VALUES (?1, ?2, ?3)", params![album.as_str(), at, page])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BC-2: a page found for a release group is a guess beside one, and what is asked for by one who names nothing else; one found by
    /// a name is a guess either way, and one never found is none.
    #[test]
    fn a_page_found_for_a_release_group_is_a_guess_beside_one() {
        let ud = UserData::open(None).unwrap();
        let (by_group, by_name) = ("https://glassharbour.bandcamp.com/album/low-tide", "https://orbitlane.bandcamp.com/album/undertow");
        ud.file()
            .write_blocking(|tx| {
                ud.set_bandcamp_found(tx, &AlbumKey::group("00000000-0000-4000-8000-0000000000f3"), 1, Some(by_group))?;
                ud.set_bandcamp_found(tx, &AlbumKey::named("Orbit Lane", "Undertow"), 1, Some(by_name))
            })
            .unwrap();
        let guessed = |page: &str| [true, false].map(|named| ud.bandcamp_guessed(page, named).unwrap());
        assert_eq!(guessed(by_group), [true, false]);
        assert_eq!(guessed(by_name), [true, true]);
        assert_eq!(guessed("https://glassharbour.bandcamp.com/album/first-light"), [false, false]);
    }
}
