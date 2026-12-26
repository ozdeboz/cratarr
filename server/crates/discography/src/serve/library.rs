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
use cratarr_index::serve::library::SECONDARY;
use cratarr_index::serve::library::Shape;
use cratarr_index::serve::library::release_type_of;

/// A release's types as kept (0.9.6): its primary type ("album", "ep", "single", "other") and its secondary ones
/// ("compilation", "live", "remix", "soundtrack"…), lower case, from MusicBrainz's names ("Album", "EP",
/// "Broadcast" as other) or Discogs' format descriptions ("LP", "EP", "Single", "Compilation"). Words of neither kind
/// are left out.
pub fn release_words<'a>(words: impl IntoIterator<Item = &'a str>) -> (Option<String>, Vec<String>) {
    let (mut primary, mut secondary): (Option<String>, Vec<String>) = (None, Vec::new());
    for w in words {
        let w = w.trim().to_lowercase();
        let main = match w.as_str() {
            "album" | "lp" => Some("album"),
            "ep" => Some("ep"),
            "single" => Some("single"),
            "broadcast" => Some("broadcast"),
            "other" => Some("other"),
            _ => None,
        };
        match main {
            Some(m) => {
                primary.get_or_insert_with(|| m.to_string());
            }
            None if SECONDARY.contains(&w.as_str()) && !secondary.contains(&w) => secondary.push(w),
            None => {}
        }
    }
    (primary, secondary)
}

/// A had record's release type by the owner's rule (`release_type_of`), nothing said of it, until a build types its album (RF1:
/// from then on the had rule reads the type its album was built with, `Catalogue::keep_types`): its name, and each of its tracks'
/// length where its files' was read (T10). None where the rule cannot say whether it is a single: its answer hangs on a length not
/// read yet (a short record whose files the walker has not read), or it has no tracks. Else its type as a build reads it, a length
/// not read as none.
pub fn type_by_files(name: &str, titles: &[&str], lengths: &[Option<u64>]) -> Option<String> {
    if lengths.is_empty() {
        return None;
    }
    // The rule with each length not read the shortest it could be, and the longest: placed where the two agree it is a single or not.
    let typed = |unread: u64| {
        let ms = || lengths.iter().map(|l| l.unwrap_or(unread));
        let shape = Shape { tracks: lengths.len(), duration_ms: ms().fold(0, u64::saturating_add), longest_ms: ms().max().unwrap_or(0), name, various: false, titles };
        release_type_of(&shape).0
    };
    let (shortest, longest) = (typed(0), typed(u64::MAX));
    let single = |t: &Option<String>| t.as_deref() == Some("single");
    if single(&shortest) == single(&longest) { shortest } else { None }
}

#[cfg(test)]
mod release_type_tests {
    use super::*;
    use cratarr_index::serve::library::testing::typed;
    use cratarr_index::serve::library::testing::titled;
    use cratarr_store::serve::library::testing::DEEP;
    use cratarr_index::serve::library::type_label;

    #[test]
    fn release_words_read_musicbrainz_s_and_discogs_names() {
        assert_eq!(release_words(["EP", "Live", "Remastered"]), (Some("ep".into()), vec!["live".into()]));
        assert_eq!(release_words(["LP", "Album", "Compilation"]), (Some("album".into()), vec!["compilation".into()]));
        assert_eq!(release_words(["Broadcast"]).0.as_deref(), Some("broadcast"));
        assert_eq!(release_words(["Other"]).0.as_deref(), Some("other"));
        assert_eq!(type_label("ep"), "EP");
        assert_eq!(type_label("compilation"), "Compilation");
    }

    /// VER.5 (kind 6), the pure half: the had rule before a build (`type_by_files`) is given the tracks' titles beside their
    /// lengths, so it and the build type Deep Harbour alike; another server's album, whose titles aren't given, by count and length.
    #[test]
    fn the_had_rule_and_the_build_type_versions_alike() {
        let lengths = [Some(251_000), Some(251_000), Some(251_000), Some(251_000)];
        assert_eq!(type_by_files("Deep Harbour", &DEEP, &lengths).as_deref(), Some("single"), "the had rule, before a build");
        assert_eq!(typed(None, titled("Deep Harbour", &DEEP, 16.0 + 44.0 / 60.0)).0, "single", "the build");
        // The build gives the rule its songs' titles; another server's album none.
        // The build's own function and the rule's, wherever they stand (a move changes their files, never them).
        let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let build = cratarr_test_utils::code::functions(crates, "fn write_albums(").unwrap();
        assert_eq!(build.len(), 1, "the build's write_albums");
        assert!(build[0].1.contains("let titles: Vec<&str> = songs.iter().map(|s| s.title.as_str()).collect();"), "the build's titles");
        let rule = cratarr_test_utils::code::functions(crates, "fn type_by_rule(album:").unwrap();
        assert_eq!(rule.len(), 1, "the rule's type_by_rule");
        assert!(rule[0].1.contains("titles: &[],"), "another server's album: no titles given");
    }
}
