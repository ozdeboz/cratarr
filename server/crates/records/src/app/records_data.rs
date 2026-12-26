use cratarr_core::db::file::UserdataTx;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use cratarr_store::userdata::UserData;
use std::collections::HashMap;
use cratarr_discography::discography_data::works::mark_of;
use cratarr_discography::discography_data::UserDataOverrides;

/// What records asks of the user data.
pub trait RecordsData {
    /// An artist's related artists as last looked up (JSON, app::related), and when.
    fn related_artists(&self, artist: &str) -> Result<Option<(i64, String)>>;

    fn set_related_artists(&self, tx: &UserdataTx, artist: &str, at: i64, found: &str) -> Result<()>;

    /// Every record's mark, by its id.
    fn classical_marks(&self) -> Result<HashMap<String, cratarr_domain::record::ClassicalMark>>;
}

impl RecordsData for UserData {
    fn related_artists(&self, artist: &str) -> Result<Option<(i64, String)>> {
        // SE2: the records' tables read here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        Ok(self.reader()?.query_row("SELECT at, found FROM related_artists WHERE artist = ?1", [artist], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    fn set_related_artists(&self, tx: &UserdataTx, artist: &str, at: i64, found: &str) -> Result<()> {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        tx.execute("INSERT OR REPLACE INTO related_artists (artist, at, found) VALUES (?1, ?2, ?3)", params![artist, at, found])?;
        Ok(())
    }

    fn classical_marks(&self) -> Result<HashMap<String, cratarr_domain::record::ClassicalMark>> {
        let all = self.overrides()?;
        Ok(all.into_iter().filter_map(|(a, o)| Some((a, mark_of(o.classical?)))).collect())
    }
}

#[cfg(any(test, feature = "test-utils"))]
#[path = "records_data_tests.rs"]
mod records_data_tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::records_data_tests::overrides_testing::*;
}
