//! Discover's methods on the catalogue, as an extension trait the move made.
use cratarr_domain::ids::ArtistId;

use anyhow::Result;
use rusqlite::Connection;
use cratarr_store::catalogue::Catalogue;
use cratarr_discography::discography_catalogue::artist_rows::NotHad;
use cratarr_discography::discography_catalogue::artist_rows::not_had_in;
use cratarr_discography::discography_catalogue::DiscographyCatalogue;
use rusqlite::params;

/// What discover asks of the catalogue.
pub trait DiscoverCatalogue {
    /// An artist's records not had and their rows no record holds, as their page lists them (`not_had_in` over `missing_of`). On one
    /// reader. Blocking.
    fn not_had_of(&self, artist: ArtistId) -> Result<Vec<NotHad>>;

    /// Whether two artists are of one name (one key, C55: "Coma" and "Coma (2)"): namesakes, never one page (M2). Blocking.
    fn of_one_name(&self, a: i64, b: i64) -> Result<bool>;
}

impl DiscoverCatalogue for Catalogue {
    fn not_had_of(&self, artist: ArtistId) -> Result<Vec<NotHad>> {
        let records = self.missing_of(artist)?;
        let read = |db: &Connection| -> Result<Vec<NotHad>> {
            let mut names = None;
            not_had_in(db, artist, records.clone(), &mut names)
        };
        read(&*self.reader()?)
    }


    fn of_one_name(&self, a: i64, b: i64) -> Result<bool> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.prepare_cached("SELECT 1 FROM artists x JOIN artists y ON y.key = x.key WHERE x.id = ?1 AND y.id = ?2")?.exists(params![a, b])?)
    }
}
