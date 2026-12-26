//! Records's methods on the library, as an extension trait the move made.
#[cfg(test)]
use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use rusqlite::params;
#[cfg(test)]
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_index::serve::library::Library;
use cratarr_index::serve::library::STORE_GENRES;
use cratarr_index::serve::library::StoreGenres;

/// What records asks of the library.
pub trait RecordsLibrary {
    /// The words store's genres, as its build made them (FINDINGS-SF): kept for the next start, and a change builds again the
    /// albums whose genres it changes (`album_src`), the library's check woken for it (`genres_handed`).
    fn set_store_genres(&self, genres: StoreGenres);

    /// The artists with an album of their own, the most albums first: each one's id (`ar-<n>`) and name (the artist store's
    /// builder reads them in turn by id: PIC).
    fn artist_ids(&self) -> Result<Vec<(String, String)>>;

    /// The harvest's artists: those with albums, by id, with their MusicBrainz id (or empty) and name.
    fn artist_subjects(&self) -> Result<Vec<(String, String, String)>>;
}

impl RecordsLibrary for Library {
    fn set_store_genres(&self, genres: StoreGenres) {
        let json = {
            let mut held = self.store_genres().lock().unwrap_or_else(|p| p.into_inner());
            if held.as_ref() == Some(&genres) {
                return;
            }
            let json = serde_json::to_string(&genres);
            *held = Some(genres);
            json
        };
        let kept = json.map_err(anyhow::Error::from).and_then(|json| {
            self.library_file().owned::<cratarr_core::db::marks::Served>().write_blocking(|tx| Ok(tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)", params![STORE_GENRES, json])?))
        });
        if let Err(e) = kept {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "the words store's genres not kept for the next start");
        }
        self.genres_handed_field().notify_one();
    }

    fn artist_ids(&self) -> Result<Vec<(String, String)>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT id, name FROM artists WHERE album_count > 0 ORDER BY album_count DESC, order_name")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    fn artist_subjects(&self) -> Result<Vec<(String, String, String)>> {
        let db = self.reader()?;
        let mut st = db.prepare("SELECT id, coalesce(mbid, ''), name FROM artists WHERE album_count > 0 ORDER BY n")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
#[path = "records_library_tests.rs"]
mod records_library_tests;
