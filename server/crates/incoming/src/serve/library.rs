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
use cratarr_index::serve::library::Lacks;

/// What it lacks, in words (Incoming's marks).
pub fn words(lacks: &Lacks) -> Vec<&'static str> {
    [
        (lacks.cover, "cover"),
        (lacks.year, "year"),
        (lacks.genre, "genre"),
        (lacks.album_artist, "album artist"),
        (lacks.track_no, "track numbers"),
        // A record with no source at all (issue #3): a MusicBrainz id alone missing is not a lack worth a mark.
        (lacks.source, "source"),
    ]
    .into_iter()
    .filter_map(|(missing, word)| missing.then_some(word))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #3 (the owner): an album shows "No source" where its record has no reference at any source, and nothing for a
    /// MusicBrainz id alone: a record Discogs or Bandcamp knows lacks nothing there. Red first: the word was "MusicBrainz id".
    #[test]
    fn an_album_lacks_a_source_not_a_musicbrainz_id() {
        let only_musicbrainz = Lacks { musicbrainz: true, ..Lacks::default() };
        assert!(words(&only_musicbrainz).is_empty(), "no word for a MusicBrainz id alone");
        assert!(only_musicbrainz.any(), "its MusicBrainz match is still offered");
        let no_source = Lacks { musicbrainz: true, source: true, year: true, ..Lacks::default() };
        assert_eq!(words(&no_source), ["year", "source"]);
    }
}
