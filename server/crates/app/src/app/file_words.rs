//! A record's words into its files (0.15, decision 0097's controls): for each kind the Catalogue sheet sets to Write
//! (genre by default; style, mood and tags where chosen), Health lists the records whose files' field differs from
//! Cratarr's words (`words:<kind>`), and the review sheet (`fix:words:<kind>`) offers each file's field as it has it
//! and as Cratarr has it, with where it comes from; a run on the one path (`file_runs`) writes the ticked, one Undo.
//!
//! - **The fields:** genre as Genre, style as STYLE (Vorbis; ID3v2 `TXXX:STYLE`), mood as MOOD, tags as Grouping.
//! - **A track's words** are its own where it has them, else its record's (`words::store::Words::of_track`).
//! - **Never emptied:** where Cratarr has no word of a kind for a track, its file keeps what it has.
//!
//! Nothing is written by itself (decision 0092): Write only decides what Health lists.

#[cfg(test)]
use cratarr_records::app::words::store::Source;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_record_writes::app::file_words::file_plan;
    use cratarr_record_writes::app::file_words::from_of;
    use cratarr_record_writes::app::file_words::owns;
    use cratarr_record_writes::app::file_words::proposal;
    use cratarr_incoming::app::file_words::testing::w;
    use cratarr_analyses::analyses_catalogue::AnalysesCatalogue;

    /// A file's words from the tags everyone here shares say so (the point release's wording in docs/plans.md).
    #[test]
    fn the_shared_tags_are_said_shared() {
        assert_eq!(from_of(&[w("Dub", &[Source::Household])]), "the shared tags");
    }

    /// A song's id is its text ("tr-1"): read as a number, every plan failed, and with it Health's library check.
    #[test]
    fn a_plan_reads_the_library_it_is_for() {
        let (dir, serve) = crate::app::testing::one_file_served("file-words");
        // Its facts as the catalogue alone reads them (OWN-1: building them is the top's).
        serve.catalogue().facts_read_alone_for_tests();
        assert_eq!(serve.library.writer_for_tests().query_row("SELECT count(*) FROM songs", [], |r| r.get::<_, i64>(0)).unwrap(), 1, "a song to read");
        for kind in cratarr_base::app::words::store::KINDS {
            assert!(proposal(&serve.library, &serve.catalogue, kind, None).unwrap().files.is_empty(), "no words stored: nothing to write");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_file_gets_cratarrs_words_where_they_differ_and_is_never_emptied() {
        let has = vec!["Electronic; Dub".to_string()];
        // The same words, another order and case: nothing.
        assert_eq!(file_plan(&has, &[w("dub", &[Source::Files]), w("Electronic", &[Source::Files])]), None);
        // Another word: the whole field, said where from.
        let (before, after, from) = file_plan(&has, &[w("Dub Techno", &[Source::Hand]), w("Electronic", &[Source::Files, Source::Discogs])]).unwrap();
        assert_eq!((before, after), (has.clone(), vec!["Dub Techno".to_string(), "Electronic".to_string()]));
        assert_eq!(from, "set by hand, the files, Discogs");
        // Cratarr has none: the file keeps its own.
        assert_eq!(file_plan(&has, &[]), None);
        assert!(owns("fix:words:style") && !owns("fix:words:colour") && !owns("fix:library:genre"));
    }
}
