//! The tests of records's methods on the library, moved with them.

#[cfg(test)]
mod tests {
    use super::super::*;
    use cratarr_discography::serve::served_library::testing::{same_as_whole, with_records};
    use cratarr_index::serve::library::AlbumGenres;
    use cratarr_discography::serve::served_library::Covers;
    use cratarr_index::serve::library::Library;
    use cratarr_index::serve::library::StoreGenres;
    use cratarr_discography::serve::served_library::testing::sample;
    use crate::app::records_library::RecordsLibrary;
    use cratarr_discography::serve::served_library::ServedLibrary;

    /// FINDINGS-SF: the words store's genres, handed after a build, build again the albums whose genres they change (theirs and
    /// their songs'), a step's build as a whole one's: no wait for a build of the whole library (a library added) to show them.
    #[test]
    fn the_words_stores_genres_build_their_albums_again() {
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::testing::build(&lib, &sample(), &FolderRules::default()).unwrap();
        let key: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name LIKE 'Adventures%'", [], |r| r.get(0)).unwrap();
        let song: String = lib.writer_for_tests().query_row("SELECT id FROM songs WHERE album_id = ?1 ORDER BY id LIMIT 1", [&key], |r| r.get(0)).unwrap();
        let genres = |lib: &Library| {
            lib.set_store_genres(StoreGenres {
                albums: HashMap::from([(key.clone(), AlbumGenres { genres: vec!["Electronic".to_string()], songs: BTreeMap::from([(song.clone(), vec!["Ambient".to_string()])]) })]),
            })
        };
        assert_eq!(same_as_whole(&sample(), &sample(), genres), 1, "that album alone");
        genres(&lib);
        lib.update_rows(&with_records(&sample(), &FolderRules::default()), &FolderRules::default(), &Covers::new()).unwrap();
        let db = lib.writer_for_tests();
        let album: String = db.query_row("SELECT genres FROM albums WHERE id = ?1", [&key], |r| r.get(0)).unwrap();
        let first: String = db.query_row("SELECT genres FROM songs WHERE id = ?1", [&song], |r| r.get(0)).unwrap();
        assert!(album.contains("Electronic") && first.contains("Ambient"), "the store's: {album} / {first}");
    }

    /// FINDINGS-SF: the words store's genres as last handed are the library's own across a start, so the builds before the store's
    /// next build keep them: never the files' for a while, every album built again twice, at each start.
    #[test]
    fn the_words_stores_genres_are_kept_across_a_start() {
        let d = std::env::temp_dir().join(format!("cratarr-store-genres-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("library.sqlite");
        let handed = StoreGenres { albums: HashMap::from([("al-1".to_string(), AlbumGenres { genres: vec!["Dance".to_string()], ..AlbumGenres::default() })]) };
        let lib = Library::open(Some(&file)).unwrap();
        cratarr_discography::serve::served_library::testing::build(&lib, &sample(), &FolderRules::default()).unwrap();
        lib.set_store_genres(handed.clone());
        drop(lib);
        let lib = Library::open(Some(&file)).unwrap();
        assert_eq!(lib.store_genres_print(), handed.print(), "kept from before the start");
        drop(lib);
        std::fs::remove_dir_all(&d).ok();
    }
}
