//! The library's words (0.9.7; decision 0097, the one store): every record's genres, styles, moods and tags from
//! every source, merged in `store` and read by every reader through the crates' facts (`build`: each file's facts take
//! its record's words and its own), and by a record's view and a word's menu (`stored`).
//!
//! - **Sources**: the files' tags (Genre, STYLE, MOOD read again, Grouping), AudioMuse's styles with their scores and its
//!   moods (mood is AudioMuse's alone), MusicBrainz's genres and tags, Discogs' genres and styles, Last.fm's tags (by album,
//!   and by artist for each of the artist's albums at half their weight), a record's own Bandcamp page's tags (kept as the
//!   page is read: `keep_bandcamp`), the household's album tags, and what is set by hand (0089).
//! - **Kind** by the word, not by who said it (`store::Library`: the 26 of `shared/genres.json`, the callers' styles, the
//!   rest tags); **weight** and floor as 0.9.7's (`store::FLOOR`).

pub mod catalogue;
#[cfg(test)]
use std::collections::HashMap;

#[cfg(test)]
use cratarr_rules::crates::word_list;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue_ext::served::ServedRow;
    use cratarr_rules::crates::Facts;
    use cratarr_discography::serve::served_library::FolderRows;
    use cratarr_store::userdata::words::RawWord;
    use cratarr_records::app::words::Stored;
    use cratarr_records::app::words::build;
    use cratarr_records::app::words::record_by_hand;
    use cratarr_records::app::words::track_by_hand;
    use cratarr_base::app::base_data::BaseData;
    use cratarr_catalogue::catalogue_data::CatalogueData;
    use cratarr_discography::discography_data::UserDataOverrides;

    const OLD: &str = "al-5vcUvYmuWJAgyxLXEUmaPz";

    fn track(id: i64, record: i64, title: &str) -> ServedRow {
        let tags = [("title", title), ("album", title), ("albumartist", "Artist"), ("artist", "Artist")].map(|(n, v)| (n.to_string(), v.to_string()));
        ServedRow { rel: format!("{title}/01 {title}.flac"), track: Some(id), record: Some(record), format: Some("FLAC".to_string()), tags: tags.into_iter().collect(), ..ServedRow::default() }
    }

    /// C32: what a service said, a tag and what is set by hand are the record's, by its id. One still under a hash from before the
    /// first start names nothing here: the move left it because it matched nothing, so it reaches no album.
    #[test]
    fn words_follow_the_record() {
        let serve = crate::app::app_serve::with_catalogue_for_tests(std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        let folder = FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: "/music".to_string(), rows: vec![track(1, 7, "Said"), track(2, 8, "Set")] };
        cratarr_discography::serve::served_library::refresh(&serve.library, &[folder], &cratarr_store::catalogue::normalise::FolderRules::default()).unwrap();
        let said = |subject: &str, word: &str| serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_words(ud_tx, subject, "discogs", &[RawWord { word: word.to_string(), kind: "genre".to_string(), weight: 1.0 }], true, 1)).unwrap();
        said("album:al-7", "Electronic");
        said(&format!("album:{OLD}"), "Rock");
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_tag(ud_tx, "al-7", "evening")).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.add_tag(ud_tx, OLD, "morning")).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_overrides(ud_tx, &["al-8".to_string()], &[("genres".to_string(), Some(serde_json::json!(["Jazz"])))], 1)).unwrap();
        let mut facts: Vec<Facts> = [1, 2].map(|track| Facts { rel: format!("line {track}"), track: Some(track), ..Facts::default() }).to_vec();
        build(&serve.library, serve.catalogue(), &serve.userdata, &serve.library.song_album_map().unwrap(), &mut facts).unwrap();
        assert_eq!((facts[0].genres.as_slice(), facts[0].tags.as_slice()), (word_list(["Electronic"]).as_slice(), word_list(["Evening"]).as_slice()));
        assert_eq!(facts[1].genres, word_list(["Jazz"]), "set by hand");
    }

    /// GEN.25, the Edit's side: a typed word kept in its own row's hand list, made from the row as the record shows it, by what
    /// the Edit's handlers store (`record_by_hand` into the record's facts, `track_by_hand` into a track's own words).
    #[test]
    fn an_edits_typed_word_is_kept_in_its_own_rows_list() {
        use cratarr_records::app::words::store::{RecordIn, Said, Source, TrackIn};
        let serve = crate::app::app_serve::with_catalogue_for_tests(std::sync::Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap()));
        // Lantern Rooms shows the genres Electronic and Dance (Deep House's link) and the style Deep House; Pale Dock Discogs' five
        // styles, and their links' Electronic and Dance (the scenarios' fixture map; Dub, a blend, gives none: GEN.64).
        let lantern = RecordIn { id: "al-1".into(), tracks: vec![TrackIn { id: "t1".into(), genre: vec!["Electronic".into(), "Deep House".into()], ..TrackIn::default() }], ..RecordIn::default() };
        let said = ["Abstract", "Deep House", "Dub", "Electro", "Glitch"].iter().map(|w| Said { source: Source::Discogs, word: w.to_string(), raw_kind: "style".into(), weight: 1.0 }).collect();
        let pale = RecordIn { id: "al-2".into(), tracks: vec![TrackIn { id: "t2".into(), ..TrackIn::default() }], said, ..RecordIn::default() };
        let lib = cratarr_records::app::words::store::Library::of(&[lantern.clone(), pale.clone()], &HashMap::new()).with_genres(cratarr_records::app::words::store::fixture());
        let stored = Stored { records: HashMap::from([("al-1".to_string(), cratarr_records::app::words::store::record(&lib, &lantern)), ("al-2".to_string(), cratarr_records::app::words::store::record(&lib, &pale))]), words: HashMap::new() };
        let edit = |album: &str, field: &str, words: &[&str]| {
            let facts = record_by_hand(&stored, album, &[(field.to_string(), Some(serde_json::json!(words)))]);
            serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_overrides(ud_tx, &[album.to_string()], &facts, 1)).unwrap();
            serve.userdata.overrides_of(album).unwrap()
        };
        let s = |w: &[&str]| Some(w.iter().map(|x| x.to_string()).collect::<Vec<String>>());
        let o = edit("al-1", "styles", &["Deep House", "Jazz", "Wonky Jazz"]);
        assert_eq!((o.genres, o.styles), (s(&["Electronic", "Dance", "Jazz"]), s(&["Deep House", "Wonky Jazz"])), "Jazz edits the genre row as shown: Dance stays");
        let o = edit("al-2", "styles", &["Abstract", "Deep House", "Dub", "Electro", "Glitch", "Dance"]);
        assert_eq!((o.genres, o.styles), (s(&["Electronic", "Dance"]), None), "the genre row as shown; the style row gained and lost no style: no hand list");
        assert_eq!(record_by_hand(&stored, "al-1", &[("genres".to_string(), None)]), [("genres".to_string(), None)], "a reset stays one");
        // A track's Edit, by the rows the track shows: Leftfield typed into its genre row (sent as shown, plus the word) edits its
        // style row alone.
        let set = track_by_hand(&stored, Some("al-1"), "t1", vec![("genre".into(), s(&["Electronic", "Dance", "Leftfield"]))]);
        assert_eq!(set, [("style".to_string(), s(&["Deep House", "Leftfield"]))]);
    }
}
