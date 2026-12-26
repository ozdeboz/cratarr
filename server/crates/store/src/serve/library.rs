//! The OpenSubsonic library (decision 0030): songs, albums and artists as the API shows them, derived from the
//! catalogue into their own SQLite file (deleting it costs a rebuild). Patterns from Navidrome
//! (https://github.com/navidrome/navidrome, GPL-3.0-or-later, Copyright the Navidrome authors), translated:
//!
//! - an album's aggregates live on its row (songs, length, size, years, discs, genres, added = its oldest song);
//! - search through contentless FTS5 tables (`unicode61 remove_diacritics 2`), each word as `(word OR word*)`, ranked
//!   by bm25 with column weights (`persistence/sql_search_fts.go`); beside them (0.12: one matcher, search in general)
//!   trigram tables over each name's letters run together (`TRIGRAMS`), for the candidates the matcher judges;
//! - paging in two phases, the page's row ids first and their details after, over covering indexes
//!   (`persistence/sql_search.go`);
//! - WAL, `synchronous=NORMAL`, a busy timeout, and `ANALYZE` after a rebuild (`db/optimize.go`).
//!
//! Changed from Navidrome: the library is rebuilt whole when the catalogue's files change (24,000 songs take seconds),
//! where Navidrome refreshes the albums a scan touched; one library; no tag tables (the catalogue keeps the tags).

#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::settings::LibraryKind as Kind;

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    pub const TWO_KEPT: [(i64, Kind); 2] = [(0, Kind::Main), (1, Kind::Main)];

    /// Stands in for the catalogue's artists in tests with no catalogue, as `with_records` does for records: a stable number from
    /// the name.
    pub fn artist_number_in_tests(name: &str) -> i64 {
        use md5::Digest;
        let hash = md5::Md5::digest(cratarr_domain::identity::artist_key(name).as_bytes());
        (u64::from_le_bytes(hash[..8].try_into().unwrap_or_default()) >> 2) as i64
    }

    pub const DEEP: [&str; 4] = ["Deep Harbour (Original Mix)", "Deep Harbour (Misty Bay Mix)", "Deep Harbour (Anz Safe Place Mix)", "Deep Harbour (Anz Defensive Mix)"];
}


