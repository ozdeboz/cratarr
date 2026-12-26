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

use crate::ids::FolderKey;

use crate::settings::LibraryKind as Kind;

/// What a folder's library is, and its place in the libraries' order. With no word from the app (a test without one;
/// `main` sets them before anything is served): the first folder is the Music folder, the others wait in Incoming.
pub fn kind_in(kinds: &[(i64, Kind)], folder: FolderKey) -> (Kind, usize) {
    match kinds.iter().position(|(f, _)| *f == folder.number()) {
        Some(i) => (kinds[i].1, i),
        None if folder == FolderKey::of_row(0) && kinds.is_empty() => (Kind::Main, 0),
        None => (Kind::Incoming, kinds.len() + folder.number().max(0) as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_its_library_in_order_and_one_not_told_waits_in_incoming() {
        let of = |kinds: &[(i64, Kind)], folder: i64| kind_in(kinds, FolderKey::of_row(folder));
        let told = [(5, Kind::Own), (7, Kind::Main)];
        assert_eq!((of(&told, 5), of(&told, 7)), ((Kind::Own, 0), (Kind::Main, 1)));
        assert_eq!((of(&told, 0), of(&told, 3)), ((Kind::Incoming, 2), (Kind::Incoming, 5)));
        assert_eq!((of(&[], 0), of(&[], 3)), ((Kind::Main, 0), (Kind::Incoming, 3)), "with no word, the first is Music");
    }
}
