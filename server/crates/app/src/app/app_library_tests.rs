//! The tests of app's methods on the library, moved with them.

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::super::*;
    use cratarr_index::serve::library::Library;
    use cratarr_catalogue::serve::library::testing::add_files_to;
    use cratarr_discography::serve::served_library::testing::two_kept;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks, CatalogueServedRows};
    use cratarr_discography::serve::served_library::ServedLibrary;

    /// What the library was built from besides its files, as kept (`Library::built_context`).
    pub fn library_built_context(lib: &Library) -> Option<String> {
        lib.built_context()
    }

    /// The summary of the original years (`Library::originals_print`).
    pub fn library_originals_print(lib: &Library) -> String {
        lib.originals_print()
    }

    pub const ONE_TWO: [(&str, &str, &str); 2] = [("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two")];

    /// These files of one release in `folder`, read and identified, tagged as a tagger leaves them.
    pub fn add_release_to(cat: &cratarr_store::catalogue::Catalogue, folder: i64, root: &Path, files: &[(&str, &str)]) {
        for (rel, _) in files {
            std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
            std::fs::write(root.join(rel), rel).unwrap();
        }
        cat.walk_all();
        cat.pretend_read_for_tests();
        for (rel, title) in files {
            cat.tag_for_tests(FolderKey::of_row(folder), rel, &[("album", "A"), ("albumartist", "Artist"), ("title", title), ("musicbrainz_albumid", "release-1")]);
        }
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
    }

    /// One record of three tracks in Music, its copy in the other library holding the last alone: a folder that has only just begun.
    pub fn a_copy_begun(name: &str, kind: Kind) -> ([std::path::PathBuf; 2], cratarr_store::catalogue::Catalogue, Library, String) {
        let (roots, cat, lib) = two_kept(name);
        lib.set_kinds(vec![(0, Kind::Main), (1, kind)]);
        add_release_to(&cat, 0, &roots[0], &[("A/01 One.flac", "One"), ("A/02 Two.flac", "Two"), ("A/03 Three.flac", "Three")]);
        build_now(&lib, &cat);
        let album = lib.album_in(FolderKey::of_row(0), "A").unwrap().expect("in Music");
        add_release_to(&cat, 1, &roots[1], &[("A/03 Three.flac", "Three")]);
        build_now(&lib, &cat);
        (roots, cat, lib, album)
    }

    /// A record in the first folder, then a copy of it in the second: what the take leaves. The album's id.
    pub fn taken(roots: &[std::path::PathBuf; 2], cat: &cratarr_store::catalogue::Catalogue, lib: &Library) -> String {
        add_files_to(cat, 0, &roots[0], &ONE_TWO);
        build_now(lib, cat);
        add_files_to(cat, 1, &roots[1], &ONE_TWO);
        build_now(lib, cat);
        lib.writer_for_tests().query_row("SELECT id FROM albums", [], |r| r.get(0)).unwrap()
    }

    pub fn build_now(lib: &Library, cat: &cratarr_store::catalogue::Catalogue) -> (bool, usize) {
        let (_, print) = lib.change(cat, &FolderRules::default()).unwrap();
        crate::app::app_catalogue::record_glue::settle_and_build(lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), cat, &FolderRules::default(), &print).unwrap()
    }

    /// These files, (path, album, title), as the catalogue holds them once read and identified.
    pub fn add_files(cat: &cratarr_store::catalogue::Catalogue, root: &Path, files: &[(&str, &str, &str)]) {
        add_files_to(cat, 0, root, files);
    }

    /// A catalogue on a folder of its own, for a test named `name`.
    pub fn catalogue_in(name: &str) -> (std::path::PathBuf, cratarr_store::catalogue::Catalogue) {
        let root = std::env::temp_dir().join(format!("cratarr-records-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(&root).unwrap();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone()]).unwrap();
        (root, cat)
    }

    /// A file's artist tags as a person's tagger leaves them, read back by the next pass.
    pub fn credit(cat: &cratarr_store::catalogue::Catalogue, rel: &str, album: &str, artist: &str, title: &str) {
        cat.tag_for_tests(FolderKey::of_row(0), rel, &[("album", album), ("albumartist", artist), ("artist", artist), ("title", title)]);
    }

    pub fn record_at(cat: &cratarr_store::catalogue::Catalogue, rel: &str) -> Option<i64> {
        cat.served_rows(FolderKey::of_row(0)).unwrap().iter().find(|r| r.rel == rel).expect("served").record
    }

    pub fn served_artists(lib: &Library) -> Vec<(String, String)> {
        lib.writer_for_tests().prepare("SELECT id, name FROM artists ORDER BY name").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }
}

#[cfg(test)]
mod tests {
    use cratarr_domain::ids::AccountId;
    use super::super::*;
    use crate::app::app_library::testing::*;
    use super::testing::{add_files, catalogue_in, credit, record_at, served_artists};
    use cratarr_discography::serve::served_library::testing::albums_now;
    use cratarr_discography::serve::served_library::testing::same_as_whole;
    use cratarr_discography::serve::served_library::testing::two_copies;
    use cratarr_discography::serve::served_library::testing::with;
    use cratarr_discography::serve::served_library::testing::with_records;
    use super::testing::{library_built_context, library_originals_print};
    use cratarr_index::serve::library::Change;
    use cratarr_discography::serve::served_library::Covers;
    use cratarr_discography::serve::served_library::FolderRows;
    use cratarr_index::serve::library::HandFacts;
    use cratarr_index::serve::library::Library;
    use cratarr_store::serve::library::testing::TWO_KEPT;
    use cratarr_index::serve::library::Whole;
    use cratarr_catalogue::serve::library::testing::add_files_to;
    use cratarr_discography::serve::served_library::testing::built_with;
    use cratarr_discography::serve::served_library::context;
    use cratarr_catalogue::serve::library::testing::copy_rows;
    use cratarr_index::serve::library::testing::dump;
    use cratarr_discography::serve::served_library::testing::in_folder;
    use cratarr_index::serve::library::testing::one_number;
    use cratarr_catalogue::serve::library::testing::row;
    use cratarr_discography::serve::served_library::testing::sample;
    use cratarr_discography::serve::served_library::testing::two_kept;
    use crate::app::app_library::AppLibrary;
    use cratarr_discography::serve::served_library::ServedLibrary;
    use cratarr_catalogue::serve::served_catalogue::ServedCatalogue;
    use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueMoves, CatalogueTracks};
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueCovers, CatalogueReferences, CatalogueRecordRows};
    use cratarr_listening::app::listening_data::UserDataPlays;
    use crate::app::app_data::AppData;

    /// SCENARIOS-MN MN.1, MN.4 (decision 0110): a song's title in the read model is the shown title, the work title handed over
    /// where there is one, else the file's; a work title handed over later is a change, built in; search finds either title.
    #[test]
    fn every_song_title_is_the_shown_title() {
        let (file, part) = ("Piano Concerto no. 2 in B-flat major, op. 83: III. Andante", "Concerto for Piano and Orchestra no. 2 in B-flat major, op. 83: III. Andante – Più adagio");
        let tags = |title: &'static str, n: &'static str| [("title", title), ("artist", "Emil Gilels"), ("album", "Piano Concertos"), ("tracknumber", n)];
        let rows = vec![row(1, "Gilels/03 Andante.flac", &tags(file, "3")), row(2, "Gilels/04 Allegretto.flac", &tags("Allegretto grazioso", "4"))];
        let folders = vec![FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows }];
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::testing::build(&lib, &folders, &FolderRules::default()).unwrap();
        let title = |lib: &Library, id: &str| -> String { lib.writer_for_tests().query_row("SELECT title FROM songs WHERE id = ?1", [id], |r| r.get(0)).unwrap() };
        assert_eq!(title(&lib, "tr-1"), file, "no work title handed over: the file's");
        let print = library_originals_print(&lib);
        lib.set_work_titles([("tr-1".to_string(), part.to_string())].into());
        assert_ne!(library_originals_print(&lib), print, "a work title handed over is a change the library is built for");
        cratarr_discography::serve::served_library::testing::build(&lib, &folders, &FolderRules::default()).unwrap();
        assert_eq!(title(&lib, "tr-1"), part);
        assert_eq!(title(&lib, "tr-2"), "Allegretto grazioso", "a song without one keeps its file's");
        assert_eq!(lib.songs_by_id(&["tr-1".to_string()]).unwrap()[0].title, part, "as every reader reads it");
        let found = |q: &str| -> i64 { lib.writer_for_tests().query_row("SELECT count(*) FROM songs_fts WHERE songs_fts MATCH ?1", [q], |r| r.get(0)).unwrap() };
        assert_eq!(found("title:adagio"), 1, "by the work's words");
        assert_eq!(found("title:\"piano concerto\""), 1, "and by the file's");
        // The served check hands them over with the other kept facts.
        let served = cratarr_test_utils::code::production(concat!(include_str!("app_serve.rs"), include_str!("../../../core/src/serve/mod.rs"), include_str!("../../../playlists/src/app/playlists_serve.rs"), include_str!("../../../served/src/serve/mod.rs")));
        assert_eq!(served.matches(["self.serve.library.set_work", "_titles("].concat().as_str()).count(), 1);
    }

    #[test]
    fn an_albums_kept_facts_build_it_again() {
        let none = with(sample(), |rows| rows[2].tags.retain(|(n, _)| n != "genre"));
        let orb = || {
            let lib = Library::open(None).unwrap();
            cratarr_discography::serve::served_library::testing::build(&lib, &none, &FolderRules::default()).unwrap();
            let db = lib.writer_for_tests();
            db.query_row("SELECT id FROM albums WHERE name LIKE 'Adventures%'", [], |r| r.get::<_, String>(0)).unwrap()
        };
        let key = orb();
        let step = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::testing::build(&step, &none, &FolderRules::default()).unwrap();
        // Discogs' genres for it came, and an earlier added date.
        step.set_extra_genres(HashMap::from([(key.clone(), vec!["Ambient House".to_string()])]));
        step.set_added(HashMap::from([(key.clone(), 1_600_000_000)]));
        assert_eq!(step.update_rows(&with_records(&none, &FolderRules::default()), &FolderRules::default(), &Covers::new()).unwrap(), 1, "{key}");
        let whole = Library::open(None).unwrap();
        whole.set_extra_genres(HashMap::from([(key.clone(), vec!["Ambient House".to_string()])]));
        whole.set_added(HashMap::from([(key, 1_600_000_000)]));
        cratarr_discography::serve::served_library::testing::build(&whole, &none, &FolderRules::default()).unwrap();
        assert_eq!(dump(&step), dump(&whole));
    }

    /// C32: a build of some folders and a whole one read every kept fact by the record, so a fact set between them builds the same
    /// album both ways, for each kind of fact: an old hash left behind would show in one and not the other.
    #[test]
    fn same_as_whole_with_every_fact_by_the_record() {
        let none = with(sample(), |rows| rows[2].tags.retain(|(n, _)| n != "genre"));
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::testing::build(&lib, &none, &FolderRules::default()).unwrap();
        let key: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name LIKE 'Adventures%'", [], |r| r.get(0)).unwrap();
        let facts = |lib: &Library| {
            lib.set_extra_genres(HashMap::from([(key.clone(), vec!["Ambient House".to_string()])]));
            lib.set_added(HashMap::from([(key.clone(), 1_600_000_000)]));
            lib.set_release_types(HashMap::from([(format!("dc:{key}"), (Some("album".to_string()), vec!["live".to_string()]))]));
            lib.set_incomplete(HashMap::from([(key.clone(), Whole { tracks: 9, duration_ms: None, longest_ms: None })]));
            lib.set_hand_facts(HashMap::from([(key.clone(), HandFacts { year: Some(1991), ..HandFacts::default() })]), HashMap::new());
        };
        assert_eq!(same_as_whole(&none, &none, facts), 1, "that album alone");
        facts(&lib);
        cratarr_discography::serve::served_library::testing::build(&lib, &none, &FolderRules::default()).unwrap();
        let (year, kind, whole): (i64, String, i64) = lib.writer_for_tests().query_row("SELECT year, secondary, whole_tracks FROM albums WHERE id = ?1", [&key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!((year, kind.as_str(), whole), (1991, "live", 9), "each of them read");
    }

    /// SCENARIOS-S4 S4.14 (red first): built from the catalogue's marks, only the folders that changed read, the library is the
    /// library built whole, one kind of change each: a tag edited, a file added, one gone, an analysis read, a placing made, a
    /// track's copy given to a file in the other folder (whether another holds it); each a build from the marks but the new file's
    /// (its track has no record yet: `assign_records` reads every copy, so that build compares every row as before) and the
    /// track's copy's (its album another release holding G's record, a stray to split, `assign_records`' too).
    #[test]
    fn built_from_the_marks_is_built_whole() {
        let (root, _) = catalogue_in("s414-a");
        let (other, _) = catalogue_in("s414-b");
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone(), other.clone()]).unwrap();
        cat.attach_gains(std::sync::Arc::new(cratarr_analyses::analyses_catalogue::analyses::Gains));
        let albums = ["A", "B", "C", "D", "E", "F", "G", "H"];
        let files: Vec<(String, String, String)> =
            albums.iter().flat_map(|a| [(format!("{a}/01 One.flac"), a.to_string(), "One".to_string()), (format!("{a}/02 Two.flac"), a.to_string(), "Two".to_string())]).collect();
        let refs: Vec<(&str, &str, &str)> = files.iter().map(|(r, a, t)| (r.as_str(), a.as_str(), t.as_str())).collect();
        add_files(&cat, &root, &refs);
        add_files_to(&cat, 1, &other, &[("Z/01 One.flac", "Z", "One")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        // What a build from the marks asks before it trusts them, each on its own.
        let roots: Vec<(cratarr_domain::ids::FolderKey, String)> = cat.folders().iter().map(|(folder, root)| (folder, root.display().to_string())).collect();
        let now = context(&cat.generation(), &roots, &lib.kinds(), &FolderRules::default()).unwrap();
        assert!(lib.built_from_marks(), "built once, from the marks on");
        assert_eq!(library_built_context(&lib), Some(now), "the context it was built at");
        assert!(!cat.records_unsettled_held(), "every record its files hold settled by the first build");
        assert_eq!(cat.changed_files().unwrap().files, Vec::<(i64, String)>::new(), "what the first build wrote itself built, its marks cleared");
        let same_as_whole = |what: &str, from_marks: bool| {
            let before = lib.marked_builds();
            build_now(&lib, &cat);
            assert_eq!(lib.marked_builds(), before + u64::from(from_marks), "{what}: built from the marks: {from_marks} ({:?})", lib.declined_marks());
            let whole = Library::open(None).unwrap();
            build_now(&whole, &cat);
            let (a, b) = (dump(&lib), dump(&whole));
            assert_eq!(a.len(), b.len(), "{what}");
            for (x, y) in a.iter().zip(&b) {
                assert_eq!(x, y, "{what}: built from the marks, against built whole");
            }
        };
        cat.tag_for_tests(FolderKey::of_row(0), "B/01 One.flac", &[("album", "B"), ("albumartist", "Artist"), ("title", "Uno")]);
        same_as_whole("a tag edited", true);
        add_files(&cat, &root, &[("C/03 Three.flac", "C", "Three")]);
        same_as_whole("a file added", false);
        std::fs::remove_file(root.join("D/02 Two.flac")).unwrap();
        cat.walk_all();
        same_as_whole("a file gone", true);
        cat.execute_for_tests(
            "INSERT INTO analysis (folder, rel, size, mtime, version, track_gain_db, track_peak, bpm, duration_secs, analysed_at)
             SELECT folder, rel, size, mtime, 1, -6.5, 0.9, 120.0, 200.0, 0 FROM files WHERE folder = 0 AND rel = 'E/01 One.flac'",
        );
        same_as_whole("an analysis read", true);
        cat.execute_for_tests(
            "INSERT INTO placements (folder, path, record, at) SELECT 0, 'F', record, 0 FROM tracks t JOIN files f ON f.track = t.id WHERE f.folder = 0 AND f.rel = 'F/01 One.flac'",
        );
        same_as_whole("a placing made", true);
        // What a build reads of a record besides its rows, written outside one (a lookup, a hand): its files marked.
        let record_of = |rel: &str| -> i64 {
            cat.db_for_tests().query_row("SELECT t.record FROM tracks t JOIN files f ON f.track = t.id WHERE f.folder = 0 AND f.rel = ?1", [rel], |r| r.get(0)).unwrap()
        };
        let h = record_of("H/01 One.flac");
        cat.execute_for_tests(&format!("INSERT INTO credits (record, source, ref, n, name, word, at) VALUES ({h}, 'musicbrainz', 'release:x', 0, 'Someone', 'performer', 0)"));
        same_as_whole("a source's credit kept", true);
        cat.execute_for_tests(&format!(
            "INSERT INTO record_credit_hand (record, position, artist, phrase, replaces, at) SELECT {h}, 0, id, NULL, '', 0 FROM artists ORDER BY id LIMIT 1"
        ));
        same_as_whole("a credit set by hand", true);
        let a = record_of("A/01 One.flac");
        cat.execute_for_tests(&format!(
            "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES ('al-{a}', 'musicbrainz', 'release', 'c0000000-0000-4000-8000-000000000001', 0, 'hand')"
        ));
        same_as_whole("a release picked by hand", true);
        same_as_whole("nothing changed", true);
        assert_eq!(cat.changed_files().unwrap().files, Vec::<(i64, String)>::new(), "a build marks nothing of what it built");
        let track: i64 = cat.db_for_tests().query_row("SELECT track FROM files WHERE folder = 0 AND rel = 'G/01 One.flac'", [], |r| r.get(0)).unwrap();
        cat.give_track_for_tests(FolderKey::of_row(1), "Z/01 One.flac", track);
        same_as_whole("a track's copy in the other folder", false);
        assert_eq!(lib.declined_marks(), Some("a stray to split"), "Z, another release, holds G's record: assign_records' to settle");
        std::fs::remove_dir_all(&root).ok();
        std::fs::remove_dir_all(&other).ok();
    }

    /// S4.14's fallback (0.19.3's list, red first): albums joined by copies of one another's tracks, a chain longer than a build
    /// from the marks follows (compilations, a deluxe edition beside its standard). One changed at the chain's end is built by
    /// comparing every row instead, as an album that cannot be built alone is built whole; never a failed build that keeps its
    /// marks and fails the same way at every build after.
    #[test]
    fn a_build_from_the_marks_past_their_reach_compares_every_row() {
        let (root, cat) = catalogue_in("s414-chain");
        let albums: Vec<String> = (1..=20).map(|n| format!("X{n:02}")).collect();
        let files: Vec<(String, String, String)> = albums
            .iter()
            .flat_map(|a| ["One", "Two", "Three", "Four"].into_iter().zip(1..).map(move |(t, n)| (format!("{a}/0{n} {t}.flac"), a.clone(), t.to_string())))
            .collect();
        let refs: Vec<(&str, &str, &str)> = files.iter().map(|(r, a, t)| (r.as_str(), a.as_str(), t.as_str())).collect();
        add_files(&cat, &root, &refs);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        // Each album's third or fourth file, by turns, a copy of the album before's at the same place: a chain of shared tracks,
        // each album its own record by its other three files. At one place in both, so no build moves the track (`record_places`).
        let track_of = |rel: &str| -> i64 { cat.db_for_tests().query_row("SELECT track FROM files WHERE folder = 0 AND rel = ?1", [rel], |r| r.get(0)).unwrap() };
        for (i, pair) in albums.windows(2).enumerate() {
            let file = ["03 Three.flac", "04 Four.flac"][i % 2];
            let copied = track_of(&format!("{}/{file}", pair[0]));
            cat.give_track_for_tests(FolderKey::of_row(0), &format!("{}/{file}", pair[1]), copied);
        }
        build_now(&lib, &cat);
        assert_eq!(cat.changed_files().unwrap().files, Vec::<(i64, String)>::new(), "the chain built, nothing of it left marked");
        cat.tag_for_tests(FolderKey::of_row(0), "X01/02 Two.flac", &[("album", "X01"), ("albumartist", "Artist"), ("title", "Dos")]);
        let (_, print) = lib.change(&cat, &FolderRules::default()).unwrap();
        let built = crate::app::app_catalogue::record_glue::settle_and_build(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &print);
        assert!(built.is_ok(), "built by comparing every row: {built:?}");
        assert_eq!(lib.declined_marks(), Some("the build from the marks failed"));
        assert_eq!(cat.changed_files().unwrap().files, Vec::<(i64, String)>::new(), "its marks cleared, so the next build does not fail the same way");
        let whole = Library::open(None).unwrap();
        build_now(&whole, &cat);
        let (a, b) = (dump(&lib), dump(&whole));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x, y, "built by comparing every row, against built whole");
        }
        std::fs::remove_dir_all(&root).ok();
    }

    /// `taken` on two libraries of these kinds: the two folders, the catalogue, the library, the album and Music's first track.
    fn a_record_in(name: &str, second: Kind) -> ([std::path::PathBuf; 2], cratarr_store::catalogue::Catalogue, Library, String, Option<i64>) {
        let (roots, cat, lib) = two_kept(name);
        lib.set_kinds(vec![(0, Kind::Main), (1, second)]);
        let album = taken(&roots, &cat, &lib);
        let track = cat.track_of(FolderKey::of_row(0), "A/01 One.flac");
        assert_eq!(track, cat.track_of(FolderKey::of_row(1), "A/01 One.flac"), "one set of tracks");
        (roots, cat, lib, album, track)
    }

    /// Music holds what it held: its id, its tracks and all that names them.
    fn stays_with_music(cat: &cratarr_store::catalogue::Catalogue, lib: &Library, album: &str, track: Option<i64>) {
        assert_eq!(cat.track_of(FolderKey::of_row(0), "A/01 One.flac"), track, "Music's file on its track");
        assert_eq!(lib.album_in(FolderKey::of_row(0), "A").unwrap().as_deref(), Some(album), "and Music's copy the record");
        assert_ne!(cat.track_of(FolderKey::of_row(1), "A/01 One.flac"), track, "the other copy left");
        assert_ne!(lib.album_in(FolderKey::of_row(1), "A").unwrap().as_deref(), Some(album));
    }

    /// CR18, the owner: who keeps a record goes by kind first, and track count decides only between copies of one kind. Nobody
    /// has checked an Incoming copy: with a track more it leaves, and what names the record stays on Music's files.
    #[test]
    fn a_kept_copy_keeps_its_record_from_an_incoming_copy_with_a_track_more() {
        let (roots, cat, lib, album, track) = a_record_in("kept-more", Kind::Incoming);
        add_files_to(&cat, 1, &roots[1], &[("A/03 Three.flac", "A", "Three")]);
        build_now(&lib, &cat);
        stays_with_music(&cat, &lib, &album, track);
    }

    /// CR18: one bad track removed from Music must not hand the album to Incoming.
    #[test]
    fn a_kept_copy_keeps_its_record_from_an_incoming_copy_when_a_file_left_it() {
        let (roots, cat, lib, album, track) = a_record_in("kept-less", Kind::Incoming);
        std::fs::remove_file(roots[0].join("A/02 Two.flac")).unwrap();
        cat.walk_all();
        cat.gone_long_ago_for_tests();
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        build_now(&lib, &cat);
        stays_with_music(&cat, &lib, &album, track);
    }

    /// CR18: Music gaining more than it held is no majority for it, and the Incoming copy still holding the record's files must
    /// not stop it being the record's by what is kept.
    #[test]
    fn a_kept_copy_that_gained_more_than_it_held_keeps_its_record_from_an_incoming_copy() {
        let (roots, cat, lib, album, track) = a_record_in("kept-grown", Kind::Incoming);
        add_files_to(&cat, 0, &roots[0], &[("A/03 Three.flac", "A", "Three"), ("A/04 Four.flac", "A", "Four"), ("A/05 Five.flac", "A", "Five")]);
        build_now(&lib, &cat);
        stays_with_music(&cat, &lib, &album, track);
    }

    /// CR18: one account's act must not rewrite what every account has.
    #[test]
    fn someones_own_copy_never_takes_a_record_from_music() {
        let (roots, cat, lib, album, track) = a_record_in("own-more", Kind::Own);
        add_files_to(&cat, 1, &roots[1], &[("A/03 Three.flac", "A", "Three")]);
        build_now(&lib, &cat);
        stays_with_music(&cat, &lib, &album, track);
    }

    /// Between copies of one kind the track count decides, as Q8 said, and CR18 leaves that as it was.
    #[test]
    fn of_two_copies_of_one_kind_the_one_with_more_keeps_the_record() {
        let (roots, cat, lib, album, track) = a_record_in("main-more", Kind::Main);
        add_files_to(&cat, 1, &roots[1], &[("A/03 Three.flac", "A", "Three")]);
        build_now(&lib, &cat);
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/01 One.flac"), track);
        assert_eq!(lib.album_in(FolderKey::of_row(1), "A").unwrap().as_deref(), Some(album.as_str()));
        assert_ne!(cat.track_of(FolderKey::of_row(0), "A/01 One.flac"), track);
    }

    /// The owner, 2026-11-07, on real rows: one record, one card, three tracks, the copy saying it holds one of them, and nothing for
    /// the next build to read.
    #[test]
    fn a_folder_of_the_very_same_release_is_a_copy_from_its_first_file() {
        let (roots, cat, lib, album) = a_copy_begun("begun", Kind::Incoming);
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/03 Three.flac"), cat.track_of(FolderKey::of_row(0), "A/03 Three.flac"), "the track it is");
        assert_eq!(lib.album_in(FolderKey::of_row(1), "A").unwrap().as_deref(), Some(album.as_str()), "a copy of the record");
        assert_eq!(one_number(&lib, "SELECT count(*) FROM albums"), 1, "one card");
        assert_eq!(lib.album(&album).unwrap().expect("the record").song_count, 3, "listing what it lists");
        let short: Vec<(i64, i64, bool)> = lib.writer_for_tests().prepare("SELECT folder, tracks, short FROM copies ORDER BY folder").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(short, [(0, 3, false), (1, 1, true)]);
        assert!(albums_now(&cat).iter().all(|a| !a.split), "nothing left to settle");
        assert_eq!(build_now(&lib, &cat), (false, 0));
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// Its last file in, it is a copy like any other: whole, and on the record's tracks, each its own.
    #[test]
    fn a_copy_all_there_counts_as_whole() {
        let (roots, cat, lib, album) = a_copy_begun("whole", Kind::Main);
        add_release_to(&cat, 1, &roots[1], &[("A/01 One.flac", "One")]);
        build_now(&lib, &cat);
        add_release_to(&cat, 1, &roots[1], &[("A/02 Two.flac", "Two")]);
        build_now(&lib, &cat);
        for rel in ["A/01 One.flac", "A/02 Two.flac", "A/03 Three.flac"] {
            assert_eq!(cat.track_of(FolderKey::of_row(1), rel), cat.track_of(FolderKey::of_row(0), rel), "{rel}");
        }
        assert_eq!(lib.copies_of(&album).unwrap().iter().map(|c| c.short).collect::<Vec<_>>(), [false, false]);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM albums"), 1);
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// A build of some folders writes what a whole build writes: a copy's word on itself goes with the record, as every copy of it is written.
    #[test]
    fn a_copy_says_it_is_short_however_it_was_built() {
        let (roots, cat, lib, album) = a_copy_begun("built", Kind::Incoming);
        let whole = Library::open(None).unwrap();
        whole.set_kinds(lib.kinds());
        build_now(&whole, &cat);
        let read = |l: &Library| l.copies_of(&album).unwrap().iter().map(|c| (c.folder, c.short)).collect::<Vec<_>>();
        assert_eq!(read(&lib), read(&whole));
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// What a record says, as every list reads it: (year, genre, release).
    fn says(lib: &Library, album: &str) -> (Option<u32>, Option<String>, Option<String>) {
        let a = lib.album(album).unwrap().expect("the record");
        (a.year, a.genre, a.music_brainz_id)
    }

    /// These tags on the files of `folder`, as `add_files_to` left them but for what is added.
    fn tagged(cat: &cratarr_store::catalogue::Catalogue, folder: i64, tags: &[(&str, &str)]) {
        for (rel, album, title) in ONE_TWO {
            let tags: Vec<(&str, &str)> = [("album", album), ("albumartist", "Artist"), ("title", title)].into_iter().chain(tags.iter().copied()).collect();
            cat.tag_for_tests(FolderKey::of_row(folder), rel, &tags);
        }
    }

    /// The owner, 2026-11-07: a person's own copy never changes what others see. Saying more than Music's, a year, a genre, a release,
    /// it says none of it for the record, and the record reads as it did before that copy came.
    #[test]
    fn someones_own_copy_says_nothing_of_a_record_in_a_main_library() {
        let (roots, cat, lib, album, _) = a_record_in("own-says", Kind::Own);
        let before = says(&lib, &album);
        assert_eq!(before, (None, None, None), "Music's says none of it");
        tagged(&cat, 1, &[("date", "1999"), ("genre", "Own Word"), ("musicbrainz_albumid", "own-release")]);
        build_now(&lib, &cat);
        assert_eq!(says(&lib, &album), before);
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// R4: a retag shows in the record's references at the next build, its tracks settled as they were (no album needs a
    /// record, so `assign_records` does not run): the release its files name now is its `files` reference, and the one they
    /// named before is let go of.
    #[test]
    fn a_retagged_album_lets_go_of_its_old_release() {
        let (roots, cat, lib, album, _) = a_record_in("retagged", Kind::Incoming);
        let (old, new) = ("00000000-0000-4000-8000-000000000001", "00000000-0000-4000-8000-000000000002");
        let refs = || -> Vec<(String, String, String)> { cat.references_of(&album).unwrap().into_iter().map(|(r, row)| (r.kind, r.value, row.how)).collect() };
        let release = |id: &str| vec![("release".to_string(), id.to_string(), "files".to_string())];
        for folder in [0, 1] {
            tagged(&cat, folder, &[("musicbrainz_albumid", old)]);
        }
        build_now(&lib, &cat);
        assert!(!cat.records_unsettled() && albums_now(&cat).iter().all(|a| !a.split), "no album needs a record");
        assert_eq!(refs(), release(old), "tagged after its record was given");
        for folder in [0, 1] {
            tagged(&cat, folder, &[("musicbrainz_albumid", new)]);
        }
        build_now(&lib, &cat);
        assert_eq!(refs(), release(new), "the release named before let go of");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// What a main library says stands over anything else's.
    #[test]
    fn a_main_library_decides_over_every_other_copy() {
        for second in [Kind::Own, Kind::Incoming] {
            let (roots, cat, lib, album, _) = a_record_in("main-says", second);
            tagged(&cat, 0, &[("date", "2001"), ("genre", "Music's Word"), ("musicbrainz_albumid", "music-release")]);
            tagged(&cat, 1, &[("date", "1999"), ("genre", "Other Word"), ("musicbrainz_albumid", "other-release")]);
            build_now(&lib, &cat);
            assert_eq!(says(&lib, &album), (Some(2001), Some("Music's Word".to_string()), Some("music-release".to_string())), "{second:?}");
            roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
        }
    }

    /// Incoming is nobody's own: where Music says nothing its copy still fills in, as a record must not lack a year for that.
    #[test]
    fn an_incoming_copy_still_fills_in_what_a_main_library_does_not_say() {
        let (roots, cat, lib, album, _) = a_record_in("incoming-says", Kind::Incoming);
        tagged(&cat, 1, &[("date", "1999"), ("genre", "Its Word"), ("musicbrainz_albumid", "its-release")]);
        build_now(&lib, &cat);
        assert_eq!(says(&lib, &album), (Some(1999), Some("Its Word".to_string()), Some("its-release".to_string())));
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// Only in people's own music the first copy added decides: the second person's, better or saying more, changes nothing, in the
    /// later library or the earlier one, as the libraries' order is not when a copy came.
    #[test]
    fn of_a_record_only_in_peoples_own_music_the_first_copy_added_decides() {
        for (first, second) in [(0, 1), (1, 0)] {
            let (roots, cat, lib) = two_kept("first-says");
            lib.set_kinds(vec![(0, Kind::Own), (1, Kind::Own)]);
            add_files_to(&cat, first, &roots[first as usize], &ONE_TWO);
            cat.came_for_tests(FolderKey::of_row(first), 100);
            tagged(&cat, first, &[("date", "2001")]);
            build_now(&lib, &cat);
            let album = lib.album_in(FolderKey::of_row(first), "A").unwrap().expect("a record");
            add_files_to(&cat, second, &roots[second as usize], &ONE_TWO);
            cat.came_for_tests(FolderKey::of_row(second), 200);
            tagged(&cat, second, &[("date", "1999"), ("genre", "Later Word"), ("musicbrainz_albumid", "later-release")]);
            build_now(&lib, &cat);
            assert_eq!(lib.album_in(FolderKey::of_row(second), "A").unwrap().as_deref(), Some(album.as_str()), "one record");
            assert_eq!(says(&lib, &album), (Some(2001), None, None), "first folder {first}");
            roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
        }
    }

    #[test]
    fn a_copy_takes_its_records_tracks_and_the_record_lists_them_once() {
        let (roots, cat, lib) = two_kept("take");
        let album = taken(&roots, &cat, &lib);
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/02 Two.flac"), cat.track_of(FolderKey::of_row(0), "A/02 Two.flac"), "the second copy's file on the first's track");
        assert_eq!(lib.counts().unwrap().0, 2, "no track twice");
        assert_eq!(lib.album(&album).unwrap().expect("one album").song_count, 2);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copies"), 2);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copy_files"), 4);
        assert!(albums_now(&cat).iter().all(|a| !a.split), "settled: nothing for the next build to read");
        assert_eq!(build_now(&lib, &cat), (false, 0), "built with its tracks: nothing to build again");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// N3 where the file joined its album's record first, as a track Cratarr wrote does: nothing lacks a record, and only the
    /// two copies' ids say there is a track to take. Left alone the record lists a track more.
    #[test]
    fn a_fresh_file_in_a_copy_is_taken_at_the_next_build() {
        let (roots, cat, lib) = two_kept("fresh");
        let three = [("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two"), ("A/03 Three.flac", "A", "Three")];
        add_files_to(&cat, 0, &roots[0], &three);
        build_now(&lib, &cat);
        add_files_to(&cat, 1, &roots[1], &three);
        build_now(&lib, &cat);
        let track = cat.track_of(FolderKey::of_row(0), "A/03 Three.flac");
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/03 Three.flac"), track);
        // Replaced under another name, with no artist to pair the two by: a fresh id.
        std::fs::remove_file(roots[1].join("A/03 Three.flac")).unwrap();
        add_files_to(&cat, 1, &roots[1], &[("A/03 Replaced.flac", "A", "Three")]);
        assert_ne!(cat.track_of(FolderKey::of_row(1), "A/03 Replaced.flac"), track);
        crate::app::app_catalogue::record_glue::settle_and_update(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &[roots[1].join("A/03 Replaced.flac")]).unwrap();
        assert!(!cat.records_unsettled(), "it joined its album's record");
        build_now(&lib, &cat);
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/03 Replaced.flac"), track);
        assert_eq!(lib.counts().unwrap().0, 3, "not a track more");
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// Q8 on a real build: two albums, the one with the track added under the record's id, every track served, and a pass
    /// with nothing left to settle.
    #[test]
    fn a_track_added_to_one_of_two_copies_is_two_records() {
        let (roots, cat, lib) = two_kept("added");
        let album = taken(&roots, &cat, &lib);
        let first = cat.track_of(FolderKey::of_row(0), "A/01 One.flac");
        add_files_to(&cat, 1, &roots[1], &[("A/03 Three.flac", "A", "Three")]);
        build_now(&lib, &cat);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM albums"), 2);
        assert_eq!(lib.album(&album).unwrap().expect("the copy with more tracks keeps it").song_count, 3);
        assert_eq!(lib.album_in(FolderKey::of_row(1), "A").unwrap().as_deref(), Some(album.as_str()));
        assert_eq!(cat.track_of(FolderKey::of_row(1), "A/01 One.flac"), first, "and its tracks");
        assert_ne!(cat.track_of(FolderKey::of_row(0), "A/01 One.flac"), first, "the other takes tracks of its own");
        assert_ne!(lib.album_in(FolderKey::of_row(0), "A").unwrap().as_deref(), Some(album.as_str()));
        assert_eq!(lib.counts().unwrap().0, 5, "every file served");
        assert!(albums_now(&cat).iter().all(|a| !a.split));
        assert_eq!(build_now(&lib, &cat), (false, 0));
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// m1: t1, t2 shared with an album of the lower record, t3, t4 free on the higher. The catalogue gave the album the higher
    /// record, and a list must serve it so, or `split` would stay true and every build read it all again.
    #[test]
    fn an_album_is_served_as_the_record_the_catalogue_gave_it() {
        let (root, cat) = catalogue_in("one-vote");
        add_files(&cat, &root, &[("Low/01 One.flac", "Low", "One"), ("Low/02 Two.flac", "Low", "Two")]);
        add_files(&cat, &root, &[("High/03 Three.flac", "High", "Three"), ("High/04 Four.flac", "High", "Four")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        let (low, high) = (record_at(&cat, "Low/01 One.flac").unwrap(), record_at(&cat, "High/03 Three.flac").unwrap());
        assert!(low < high, "the lower record would win a tie");
        // Two of the higher's files moved into a folder with two of the lower's, those being another file of its tracks.
        std::fs::create_dir_all(root.join("Mix")).unwrap();
        for name in ["03 Three.flac", "04 Four.flac"] {
            std::fs::rename(root.join("High").join(name), root.join("Mix").join(name)).unwrap();
        }
        add_files(&cat, &root, &[("Mix/01 Again.flac", "Mix", "One"), ("Mix/02 Again.flac", "Mix", "Two")]);
        for (name, title) in [("03 Three.flac", "Three"), ("04 Four.flac", "Four")] {
            cat.tag_for_tests(FolderKey::of_row(0), &format!("Mix/{name}"), &[("album", "Mix"), ("albumartist", "Artist"), ("title", title)]);
        }
        let shared = ["Low/01 One.flac", "Low/02 Two.flac"].map(|rel| cat.track_of(FolderKey::of_row(0), rel));
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, "Mix/01 Again.flac".to_string()), shared[0]), ((0, "Mix/02 Again.flac".to_string()), shared[1])])).unwrap();
        build_now(&lib, &cat);
        let served: Vec<String> = lib.albums_of_files(&[(0, "Mix/03 Three.flac".to_string())]).unwrap();
        assert_eq!(served, [ids::record(high)], "what `Held::vote` says, not the lower of a tie");
        assert!(albums_now(&cat).iter().all(|a| !a.split), "nothing left to settle");
        std::fs::remove_dir_all(&root).ok();
    }

    /// An id for life (0.16): nothing a name goes through without becoming another name moves it. Spelt in capitals by a
    /// tagger, gone from the library, back again: what the user data holds under it still finds them.
    #[test]
    fn an_artist_keeps_its_id_across_a_rename_of_nothing() {
        let d = std::env::temp_dir().join(format!("cratarr-artist-for-life-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let cat = cratarr_discography::discography_catalogue::testing::open_with_owed(None, vec![d.clone()]).unwrap();
        let lib = Library::open(None).unwrap();
        add_files(&cat, &d, &[("A/01 a.flac", "Early", "One"), ("B/01 b.flac", "Later", "Two")]);
        credit(&cat, "A/01 a.flac", "Early", "Salt Meridian", "One");
        credit(&cat, "B/01 b.flac", "Later", "Orbit Lane", "Two");
        build_now(&lib, &cat);
        let id = cat.artist_of("Salt Meridian").unwrap().expect("an id, given by the build");
        assert_eq!(id, cat.artist_of("salt meridian").unwrap().unwrap());
        let served = ids::artist(id);
        assert!(served.starts_with("ar-") && served[3..].parse::<i64>().is_ok(), "{served}");
        assert!(served_artists(&lib).contains(&(served.clone(), "Salt Meridian".to_string())));

        credit(&cat, "A/01 a.flac", "Early", "SALT MERIDIAN", "One");
        build_now(&lib, &cat);
        assert!(served_artists(&lib).contains(&(served.clone(), "SALT MERIDIAN".to_string())), "the same id, as the files now spell them");

        credit(&cat, "A/01 a.flac", "Early", "Orbit Lane", "One");
        build_now(&lib, &cat);
        assert!(!served_artists(&lib).iter().any(|(a, _)| *a == served), "no file credits them");
        credit(&cat, "A/01 a.flac", "Early", "Salt Meridian", "One");
        build_now(&lib, &cat);
        assert!(served_artists(&lib).contains(&(served, "Salt Meridian".to_string())), "back on their id");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A name first met in a build of some folders is given its id like any other, and what that build writes names it: songs,
    /// the album's artist and the artist's own row all agree, as a whole build would have them.
    #[test]
    fn a_new_name_in_a_build_of_one_folder_is_served_by_its_id() {
        let d = std::env::temp_dir().join(format!("cratarr-artist-partial-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        let lib = Library::open(None).unwrap();
        add_files(&cat, &d, &[("A/01 a.flac", "Early", "One")]);
        build_now(&lib, &cat);
        add_files(&cat, &d, &[("A/01 a.flac", "Early", "One"), ("B/01 b.flac", "Later", "Two")]);
        credit(&cat, "B/01 b.flac", "Later", "Orbit Lane", "Two");
        let (whole, _) = build_now(&lib, &cat);
        assert!(!whole, "a build of the folder that came");
        let orbit = ids::artist(cat.artist_of("Orbit Lane").unwrap().unwrap());
        let of = |sql: &str| -> String { lib.writer_for_tests().query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(of("SELECT artist_id FROM albums WHERE name = 'Later'"), orbit);
        assert_eq!(of("SELECT artist_id FROM song_artists WHERE name = 'Orbit Lane'"), orbit);
        assert_eq!(of("SELECT artist_id FROM album_artists WHERE name = 'Orbit Lane'"), orbit);
        assert_eq!(of("SELECT id FROM artists WHERE name = 'Orbit Lane'"), orbit);
        std::fs::remove_dir_all(&d).ok();
    }

    /// Cratarr's own write builds at once by `settle_and_update`, with no whole build before it: after a restart no id has been
    /// read yet, and a retag can bring a name no build has met. Either would stop the write from showing until the next pass.
    #[test]
    fn a_write_after_a_restart_finds_its_artists_and_gives_a_new_name_its_id() {
        let d = std::env::temp_dir().join(format!("cratarr-artist-write-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let (root, file, rel) = (d.join("music"), d.join("library.sqlite"), "A/01 a.flac");
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone()]).unwrap();
        let lib = Library::open(Some(&file)).unwrap();
        add_files(&cat, &root, &[(rel, "Early", "One")]);
        build_now(&lib, &cat);
        drop(lib);

        let lib = Library::open(Some(&file)).unwrap();
        let wrote = |lib: &Library| crate::app::app_catalogue::record_glue::settle_and_update(lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &[root.join(rel)]).unwrap();
        cat.tag_for_tests(FolderKey::of_row(0), rel, &[("album", "Early"), ("albumartist", "Artist"), ("title", "One again")]);
        assert_eq!(wrote(&lib), 1, "a name built before");
        credit(&cat, rel, "Early", "Orbit Lane", "One again");
        assert_eq!(wrote(&lib), 1, "a name no build has met");
        let orbit = ids::artist(cat.artist_of("Orbit Lane").unwrap().unwrap());
        assert!(served_artists(&lib).contains(&(orbit, "Orbit Lane".to_string())));
        std::fs::remove_dir_all(&d).ok();
    }

    /// An album built again for a kept fact alone after a restart (`dirs_whose_facts_changed`, no file of it marked): its rows
    /// are read for that build, not among the marks', and a restart keeps no artist's id, so they are credited as they are read,
    /// as `finish_update` credits its own (NAMES.25). A track artist of a compilation is settled by that id alone (its record's
    /// credit settles the album artist), so it was refused with "<name> has no id", and an Undo of a cover with it.
    #[test]
    fn an_album_built_again_for_a_fact_after_a_restart_has_its_artists_ids() {
        let d = std::env::temp_dir().join(format!("cratarr-fact-restart-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        let (root, file) = (d.join("music"), d.join("library.sqlite"));
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![root.clone()]).unwrap();
        let lib = Library::open(Some(&file)).unwrap();
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("B/01 One.flac", "B", "One")]);
        cat.tag_for_tests(FolderKey::of_row(0), "A/01 One.flac", &[("album", "A"), ("albumartist", "Various Artists"), ("artist", "Tape Club"), ("title", "One")]);
        build_now(&lib, &cat);
        assert!(served_artists(&lib).iter().any(|(_, name)| name == "Tape Club"), "the track's own artist served, by its id");
        drop(lib);

        let lib = Library::open(Some(&file)).unwrap();
        let a: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'A'", [], |r| r.get(0)).unwrap();
        lib.set_added(HashMap::from([(a, 1)]));
        let (_, print) = lib.change(&cat, &FolderRules::default()).unwrap();
        let built = crate::app::app_catalogue::record_glue::settle_and_build(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &print);
        assert!(built.is_ok(), "{built:?}");
        assert_eq!(lib.marked_builds(), 1, "built from the marks: {:?}", lib.declined_marks());
        assert_eq!(built.unwrap().1, 1, "A's folder alone");
        std::fs::remove_dir_all(&d).ok();
    }

    /// Built from rows read before the records were given, a new track would have none, and its row would print otherwise
    /// at the next pass and build again.
    #[test]
    fn a_retag_of_one_disc_keeps_every_track() {
        let (root, cat) = catalogue_in("one-disc");
        let files = [("X/Album/CD1/01 One.flac", "Album", "One"), ("X/Album/CD1/02 Two.flac", "Album", "Two"), ("X/Album/CD2/01 Three.flac", "Album", "Three"), ("X/Album/CD2/02 Four.flac", "Album", "Four")];
        add_files(&cat, &root, &files);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        assert_eq!((lib.counts().unwrap().0, one_number(&lib, "SELECT count(*) FROM albums")), (4, 1), "one album over two folders");
        for (rel, album, title) in &files[2..] {
            cat.tag_for_tests(FolderKey::of_row(0), rel, &[("album", album), ("albumartist", "Artist"), ("title", title), ("date", "1999")]);
        }
        cat.changed_outside_pass();
        build_now(&lib, &cat);
        assert_eq!((lib.counts().unwrap().0, one_number(&lib, "SELECT count(*) FROM albums")), (4, 2), "two albums again, as before records, every track served");
        assert_ne!(record_at(&cat, files[0].0), record_at(&cat, files[2].0));
        build_now(&lib, &cat);
        assert_eq!(lib.counts().unwrap().0, 4, "and it stays so");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_new_track_has_its_record_in_the_same_build() {
        let (root, cat) = catalogue_in("same-build");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two")]);
        let lib = Library::open(None).unwrap();
        assert_eq!(build_now(&lib, &cat), (true, 0));
        assert!(record_at(&cat, "A/01 One.flac").is_some());
        assert_eq!(build_now(&lib, &cat), (false, 0), "built with its record: nothing to build again");
        add_files(&cat, &root, &[("A/03 Three.flac", "A", "Three")]);
        assert_eq!(build_now(&lib, &cat), (false, 1));
        assert_eq!(record_at(&cat, "A/03 Three.flac"), record_at(&cat, "A/01 One.flac"));
        assert_eq!(build_now(&lib, &cat), (false, 0), "built with its record: nothing to build again");
        std::fs::remove_dir_all(&root).ok();
    }

    /// m5 on a real build: a favourite names `al-<record>`, so more files added at once than it had must leave that id served.
    #[test]
    fn a_record_stays_served_under_its_id_when_more_came_in_than_it_had() {
        let (root, cat) = catalogue_in("came-in");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two"), ("A/03 Three.flac", "A", "Three")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        let id: String = lib.writer_for_tests().query_row("SELECT id FROM albums", [], |r| r.get(0)).unwrap();
        let more: Vec<(String, String)> = (4..=10).map(|n| (format!("A/{n:02} More.flac"), format!("More {n}"))).collect();
        let more: Vec<(&str, &str, &str)> = more.iter().map(|(rel, title)| (rel.as_str(), "A", title.as_str())).collect();
        add_files(&cat, &root, &more);
        build_now(&lib, &cat);
        assert_eq!(lib.counts().unwrap().0, 10);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM albums"), 1);
        assert_eq!(lib.album(&id).unwrap().expect("still served").song_count, 10);
        std::fs::remove_dir_all(&root).ok();
    }

    /// A build of no folder says why in the log (0.19's chain: Songs judged after an empty folder pass, the cause unseen): the parts of
    /// the print that moved since the library was built, by name; every part where it was never built, or its print is from before.
    #[test]
    fn the_prints_parts_that_moved_are_named() {
        let print = |names: &str, analysis: &str| {
            format!("catalogue 3 [(0, \"/music\")] 10 originals 0 words 1/ab kinds [(0, Main)] rules ab files 2/30/40/3/0 covers 1/2/3/0/0 credits 0/0/0 names {names} ids d41d | analysis {analysis}")
        };
        let was = print("1/1000/5", "4/99");
        assert_eq!(print_parts_differ(Some(&was), &was), Vec::<&str>::new(), "nothing moved");
        assert_eq!(print_parts_differ(Some(&was), &print("1/2000/5", "4/99")), ["names"], "an artist's said time");
        assert_eq!(print_parts_differ(Some(&was), &print("1/2000/5", "5/120")), ["names", "analysis"]);
        assert_eq!(print_parts_differ(Some(&was), &was.replace("words 1/", "words 2/")), [cratarr_index::serve::library::GENRES_PART], "the words store's genres alone");
        assert_eq!(print_parts_differ(None, &was).len(), 10, "never built: every part");
        assert!(print_parts_differ(Some("catalogue 3 files 2/30"), &was).contains(&"analysis"), "a print from before");
    }

    /// The build's own writes owe it no build (0.19, after the folder pass's chain): the print a build notes is the catalogue's as
    /// the build leaves it, so the next check with no other write reads no change. Built whole, built from the marks, and with a copy
    /// taken: the records given, the files' references, credits and names kept, tracks taken. A guard; were it red, every folder pass
    /// after a build would be followed by a build of no folder.
    #[test]
    fn a_build_owes_no_build_by_its_own_writes() {
        let none_after = |lib: &Library, cat: &cratarr_store::catalogue::Catalogue, what: &str| {
            assert_eq!(lib.change(cat, &FolderRules::default()).unwrap().0, Change::None, "{what}: the print noted is the catalogue's after the build");
        };
        // Each change first moves the print, or the build after it proves nothing (a tag written alone moves none).
        let moved = |lib: &Library, cat: &cratarr_store::catalogue::Catalogue, what: &str| {
            assert_eq!(lib.change(cat, &FolderRules::default()).unwrap().0, Change::Songs, "{what}: the change moved the print");
        };
        let (root, cat) = catalogue_in("own-writes");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two"), ("B/01 Uno.flac", "B", "Uno")]);
        cat.tag_for_tests(
            FolderKey::of_row(0),
            "A/01 One.flac",
            &[
                ("album", "A"),
                ("albumartist", "Artist"),
                ("artist", "Artist feat. Guest"),
                ("title", "One"),
                ("musicbrainz_albumid", "00000000-0000-4000-8000-000000000001"),
                ("musicbrainz_releasegroupid", "00000000-0000-4000-8000-000000000002"),
                ("musicbrainz_albumartistid", "00000000-0000-4000-8000-000000000003"),
            ],
        );
        cat.tag_for_tests(FolderKey::of_row(0), "B/01 Uno.flac", &[("album", "B"), ("albumartist", "Various Artists"), ("artist", "Tape Club"), ("title", "Uno")]);
        let lib = Library::open(None).unwrap();
        moved(&lib, &cat, "built whole");
        build_now(&lib, &cat);
        none_after(&lib, &cat, "built whole");
        // A retag as a pass leaves it: the tags, and the file's size and time moved (`rewrite_for_tests`, its read carried over).
        cat.tag_for_tests(FolderKey::of_row(0), "A/02 Two.flac", &[("album", "A"), ("albumartist", "Artist"), ("title", "Dos")]);
        cat.rewrite_for_tests(FolderKey::of_row(0), "A/02 Two.flac", 9_999, 2_000_000_000);
        moved(&lib, &cat, "built from the marks");
        build_now(&lib, &cat);
        none_after(&lib, &cat, "built from the marks");
        std::fs::remove_dir_all(&root).ok();

        let (roots, cat, lib, _) = a_copy_begun("own-writes-take", Kind::Main);
        none_after(&lib, &cat, "a copy taken");
        for r in &roots {
            std::fs::remove_dir_all(r).ok();
        }
    }

    /// The other half of the guard above: a write to the catalogue by anyone but the build, after the print the build was asked with,
    /// still owes a build however the build notes its own (a picture kept by hand while a build of a file come in runs). The build notes the
    /// print it was asked with and the parts its own writes moved, never the catalogue's whole print after it: a change missed would
    /// be hidden until something else moved the print.
    #[test]
    fn a_write_by_another_during_a_build_still_owes_a_build() {
        let (root, cat) = catalogue_in("others-writes");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        // A file come in (a tag written alone moves no print: `tag_for_tests` writes the tags, not the file's size or time).
        add_files(&cat, &root, &[("A/03 Three.flac", "A", "Three")]);
        let (change, asked) = lib.change(&cat, &FolderRules::default()).unwrap();
        assert_eq!(change, Change::Songs, "the file come in");
        // Another's write meanwhile: no build writes a kept picture.
        let record = record_at(&cat, "A/01 One.flac").expect("a record");
        let picture = cratarr_discography::discography_catalogue::covers::Cover { bytes: vec![1, 2, 3], mime: "image/png".into(), source: "hand".into(), who: None, at: 1_000, how: "hand".into(), run: None, change: None };
        cat.file().write_blocking(|tx| cat.keep_cover(tx, record, &picture)).unwrap();
        crate::app::app_catalogue::record_glue::settle_and_build(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &asked).unwrap();
        assert_eq!(lib.change(&cat, &FolderRules::default()).unwrap().0, Change::Songs, "the picture kept meanwhile still owes its build");
        build_now(&lib, &cat);
        assert_eq!(lib.change(&cat, &FolderRules::default()).unwrap().0, Change::None, "built with it: nothing owed");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A copy's kind decides which copy `songs` holds, so a library that changes kind leaves no album as it was.
    #[test]
    fn a_changed_kind_builds_whole() {
        let (root, cat) = catalogue_in("kinds");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One")]);
        let lib = Library::open(None).unwrap();
        lib.set_kinds(vec![(0, Kind::Main)]);
        assert_eq!(build_now(&lib, &cat), (true, 0));
        assert_eq!(lib.change(&cat, &FolderRules::default()).unwrap().0, Change::None);
        lib.set_kinds(vec![(0, Kind::Incoming)]);
        assert_eq!(lib.change(&cat, &FolderRules::default()).unwrap().0, Change::Songs, "a check sees it with no file changed");
        assert_eq!(build_now(&lib, &cat), (true, 0));
        assert_eq!(lib.change(&cat, &FolderRules::default()).unwrap().0, Change::None);
        std::fs::remove_dir_all(&root).ok();
    }

    /// A track Cratarr added shows at once, so it takes its album's record there and then. A new folder must wait: held
    /// against these few albums it would be a record of its own for life.
    #[test]
    fn update_files_joins_and_never_gives_birth() {
        let (root, cat) = catalogue_in("join");
        let rules = FolderRules::default();
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        add_files(&cat, &root, &[("A/03 Three.flac", "A", "Three")]);
        assert_eq!(crate::app::app_catalogue::record_glue::settle_and_update(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &rules, &[root.join("A/03 Three.flac")]).unwrap(), 1);
        assert_eq!(record_at(&cat, "A/03 Three.flac"), record_at(&cat, "A/01 One.flac"), "joined by its album's tracks");
        assert_eq!(build_now(&lib, &cat), (false, 0), "and built with it");
        add_files(&cat, &root, &[("B/01 Alone.flac", "B", "Alone")]);
        assert_eq!(crate::app::app_catalogue::record_glue::settle_and_update(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &rules, &[root.join("B/01 Alone.flac")]).unwrap(), 1);
        assert_eq!(record_at(&cat, "B/01 Alone.flac"), None, "no album to join, and no birth");
        assert!(cat.records_unsettled(), "the next build's to give");
        build_now(&lib, &cat);
        let alone = record_at(&cat, "B/01 Alone.flac");
        assert!(alone.is_some() && alone != record_at(&cat, "A/01 One.flac"));
        std::fs::remove_dir_all(&root).ok();
    }

    /// No track lacks a record here, and still one is wrong: the build must look at its albums to know.
    #[test]
    fn a_build_moves_a_stray_to_the_album_it_sits_in() {
        let (root, cat) = catalogue_in("stray");
        let a = [("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two"), ("A/03 Three.flac", "A", "Three")];
        let b = [("B/01 Uno.flac", "B", "Uno"), ("B/02 Dos.flac", "B", "Dos"), ("B/03 Tres.flac", "B", "Tres")];
        add_files(&cat, &root, &a);
        add_files(&cat, &root, &b);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        let (first, second) = (record_at(&cat, "A/01 One.flac"), record_at(&cat, "B/01 Uno.flac"));
        assert_ne!(first, second);
        let track = cat.track_of(FolderKey::of_row(0), "A/03 Three.flac");
        std::fs::rename(root.join("A/03 Three.flac"), root.join("B/03 Three.flac")).unwrap();
        cat.walk_all();
        cat.pretend_read_for_tests();
        cat.tag_for_tests(FolderKey::of_row(0), "B/03 Three.flac", &[("album", "A"), ("albumartist", "Artist"), ("title", "Three")]);
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        assert_eq!(cat.track_of(FolderKey::of_row(0), "B/03 Three.flac"), track, "moved outside Cratarr, it keeps its track");
        assert!(!cat.records_unsettled());
        build_now(&lib, &cat);
        assert_eq!(record_at(&cat, "B/03 Three.flac"), second, "its only file is in that record's album");
        assert_eq!(build_now(&lib, &cat), (false, 0), "built with it");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Copies share their tracks, so two songs of one persistent key are two tracks alike. Changed by design (COU.9, T-COU-18): every
    /// song's key is listed, each song's rows carry it, and what follows a fresh start moves no row to either (`follow_pids`, counted).
    #[test]
    fn a_persistent_id_on_two_tracks_says_neither() {
        let lib = built_with(&TWO_KEPT, &[in_folder(0, copy_rows(1, "A/Album", 5, "FLAC", 900)), in_folder(1, copy_rows(3, "A/Album", 6, "FLAC", 900))]);
        assert_eq!(lib.counts().unwrap().0, 4, "two records, or this proves nothing");
        let keys = lib.pids().unwrap();
        assert_eq!(keys.len(), 4, "every song's key, a key on two songs among them: {keys:?}");
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        ud.file().write_blocking(|ud_tx| ud.count_play(ud_tx, &AccountId::from_raw("me"), ("tr-9", &keys[0].0), "al-5", &[], 100)).unwrap();
        let followed = ud.file().write_blocking(|ud_tx| ud.follow_pids(ud_tx, &keys, &Default::default())).unwrap();
        assert_eq!((followed.moved, followed.apart), (0, 2), "says neither: its annotation and its play history stay, each counted");
        assert_eq!(built_with(&TWO_KEPT, &two_copies()).pids().unwrap().len(), 2, "two files of one track are one song");
    }

    /// The same through the catalogue: a real build, built where it changed, where a failed insert would stop `Serve::refresh`.
    #[test]
    fn a_track_of_two_albums_builds_and_settles() {
        let (root, cat) = catalogue_in("two-albums");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/02 Two.flac", "A", "Two"), ("A/03 Three.flac", "A", "Three")]);
        add_files(&cat, &root, &[("B/01 Uno.flac", "B", "Uno"), ("B/02 Dos.flac", "B", "Dos"), ("B/03 Tres.flac", "B", "Tres")]);
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        let (first, second) = (record_at(&cat, "A/01 One.flac"), record_at(&cat, "B/01 Uno.flac"));
        assert_ne!(first, second);
        let three = cat.track_of(FolderKey::of_row(0), "A/03 Three.flac");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, "B/03 Tres.flac".to_string()), three)])).unwrap();
        assert_eq!(build_now(&lib, &cat), (false, 2), "built where it changed, both albums");
        assert_eq!(lib.counts().unwrap().0, 5);
        assert_eq!((record_at(&cat, "A/03 Three.flac"), record_at(&cat, "B/03 Tres.flac")), (first, first), "a shared track stays with its record");
        assert_eq!(lib.file_of(&cratarr_rules::ids::song(three.unwrap())).unwrap(), Some((0, "A/03 Three.flac".to_string())));
        assert_eq!(build_now(&lib, &cat), (false, 0), "and it settles");
        std::fs::remove_dir_all(&root).ok();
    }

    /// A row with no record is not served, or an album would be built under an id nothing keeps. Every track of one album
    /// shared and none holding a record: nothing else would ever give them one, and the album would never show.
    #[test]
    fn two_files_of_one_track_with_no_record_yet_are_served() {
        let (root, cat) = catalogue_in("no-record");
        add_files(&cat, &root, &[("A/01 One.flac", "A", "One"), ("A/01 Again.flac", "A", "One")]);
        let one = cat.track_of(FolderKey::of_row(0), "A/01 One.flac");
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((0, "A/01 Again.flac".to_string()), one)])).unwrap();
        let lib = Library::open(None).unwrap();
        build_now(&lib, &cat);
        assert!(record_at(&cat, "A/01 One.flac").is_some());
        assert_eq!(lib.counts().unwrap().0, 1);
        std::fs::remove_dir_all(&root).ok();
    }

    /// A fact is the record's: the first start moved what was kept under a hash, and a row it could not move is no fact of
    /// any album, or two albums could read one.
    #[test]
    fn a_fact_is_found_under_the_records_id_and_nowhere_else() {
        let genreless = || {
            let mut rows = copy_rows(1, "A/Album", 5, "FLAC", 900);
            rows.iter_mut().for_each(|r| r.tags.retain(|(n, _)| n != "genre"));
            vec![in_folder(0, rows)]
        };
        let genres = |key: String| {
            let lib = Library::open(None).unwrap();
            lib.set_extra_genres(HashMap::from([(key, vec!["Dub".to_string()])]));
            cratarr_discography::serve::served_library::testing::build(&lib, &genreless(), &FolderRules::default()).unwrap();
            let genres: String = lib.writer_for_tests().query_row("SELECT genres FROM albums", [], |r| r.get(0)).unwrap();
            genres
        };
        assert_eq!(genres("al-5".to_string()), "Dub");
        let rows = genreless();
        let hash = ids::album(|t| rows[0].rows[0].first(t), "Artist", cratarr_domain::ids::FolderKey::of_row(0));
        assert_eq!(genres(hash.as_str().to_string()), "", "the hash it had");
    }

    /// `album_arrivals` gives a row per copy and per file, where Insights once had a row per album and per song. The same
    /// record in a second folder, under the ids it will share, is what Insights must still read as one album.
    #[test]
    fn insights_reads_the_arrivals_of_an_album_in_two_folders_as_one_album() {
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        lib.writer_for_tests()
            .execute_batch(
                "INSERT INTO copy_files SELECT 1, 'Elsewhere/' || rel, 'Elsewhere', song, album, src, size, suffix, kbps, duration_ms, bpm,
                   rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak FROM copy_files WHERE dir = 'Björk/Homogenic (1997)';
                 INSERT INTO copies SELECT album, 1, 'Elsewhere', format, min_kbps, size, added, tracks, bits, rate, short FROM copies WHERE dir = 'Björk/Homogenic (1997)';",
            )
            .unwrap();
        let (copies, files) = lib.album_arrivals().unwrap();
        assert_eq!((copies.len(), files.len()), (3, 5), "a row each");
        let figures = |shown: &[i64]| {
            let shown = shown.iter().copied().collect();
            let o = crate::insights::overview(
                &copies,
                &files,
                &shown,
                &Default::default(),
                &Default::default(),
                &Default::default(),
                None,
                (crate::insights::Step::Year, None),
                1_792_800_000,
                0,
            );
            (o.albums, o.tracks, o.added.iter().map(|c| c.n).sum::<usize>())
        };
        assert_eq!(figures(&[0, 1]), (2, 3, 2), "as if the other folder were not there");
        assert_eq!(figures(&[0]), (2, 3, 2));
        assert_eq!(figures(&[1]), (1, 2, 1), "Homogenic alone");
    }

    /// SIM.21: one year, the record's as the library resolves it, for every reader of a song's year: the catalogue's facts and the
    /// radio's index made of them, a crate's year condition, and Radio and Autoplay by era.
    #[test]
    fn similarity_reads_the_records_resolved_year() {
        use cratarr_rules::radio::{Ask, Index, Mode, Song, choose};
        let record = |t0: i64, name: &str, tags: &[(&str, &str)]| -> Vec<ServedRow> {
            (0..3)
                .map(|n| {
                    let mut all = vec![("title", "T"), ("artist", name), ("albumartist", name), ("album", name)];
                    all.extend_from_slice(tags);
                    row(t0 + n, &format!("{name}/0{n} T.mp3"), &all)
                })
                .collect()
        };
        // (a) MusicBrainz's original year 1998; (b) a year set by hand, 1999; (c) its files' original date, 1994; all dated 2026.
        // Beside them, a record of 1996 and one of 2025.
        let mut rows = record(1, "Alpha", &[("date", "2026"), ("musicbrainz_albumid", "rel-alpha")]);
        rows.extend(record(11, "Beta", &[("date", "2026")]));
        rows.extend(record(21, "Gamma", &[("date", "2026"), ("originaldate", "1994-05-01")]));
        rows.extend(record(31, "Delta", &[("date", "1996")]));
        rows.extend(record(41, "Echo", &[("date", "2025")]));
        let folders = vec![FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: rows.clone() }];
        let lib = Library::open(None).unwrap();
        lib.set_originals([("rel-alpha".into(), 1998)].into());
        cratarr_discography::serve::served_library::testing::build(&lib, &folders, &FolderRules::default()).unwrap();
        let beta: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'Beta'", [], |r| r.get(0)).unwrap();
        lib.set_hand_facts([(beta, HandFacts { year: Some(1999), ..HandFacts::default() })].into(), HashMap::new());
        cratarr_discography::serve::served_library::testing::build(&lib, &folders, &FolderRules::default()).unwrap();
        let shown: Vec<(String, i64)> = {
            let db = lib.writer_for_tests();
            let mut st = db.prepare("SELECT name, year FROM albums ORDER BY name").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
        };
        let years = [("Alpha", 1998), ("Beta", 1999), ("Delta", 1996), ("Echo", 2025), ("Gamma", 1994)];
        assert_eq!(shown, years.map(|(n, y)| (n.to_string(), y)), "the library's record years");

        // The catalogue's facts of each file, as `read_crate_facts` reads them, its year then its record's.
        let mut facts: Vec<cratarr_rules::crates::Facts> = rows
            .iter()
            .map(|r| {
                let tags: BTreeMap<&str, &str> = r.tags.iter().rev().collect();
                cratarr_rules::crates::Facts { rel: r.rel.clone(), track: r.track, folders: vec![0], year: cratarr_rules::crates::year_of(&tags), ..cratarr_rules::crates::Facts::default() }
            })
            .collect();
        crate::app::app_catalogue::with_record_years(&mut facts, &lib.song_years().unwrap());
        let of = |name: &str| -> Vec<&cratarr_rules::crates::Facts> { facts.iter().filter(|f| f.rel.starts_with(name)).collect() };
        for (name, year) in years {
            assert!(of(name).iter().all(|f| f.year == Some(year as f64)), "{name}: {:?}", of(name).iter().map(|f| f.year).collect::<Vec<_>>());
        }

        // (1) The radio's index, made of them, as `index()` makes it.
        let names = ["Alpha", "Beta", "Gamma", "Delta", "Echo"];
        let songs: Vec<Song> = facts
            .iter()
            .map(|f| {
                let album = &f.rel[..f.rel.find('/').unwrap()];
                let album_n = names.iter().position(|n| *n == album).unwrap() as u32;
                Song { id: cratarr_rules::ids::song(f.track.unwrap()), album_id: album.to_string(), album_n, folders: vec![0], ..Song::default() }
            })
            .collect();
        let index = Index::new(songs).with_facts(&facts);
        let year_of = |name: &str| index.songs.iter().filter(|s| s.album_id == name).map(|s| s.like.year).collect::<Vec<_>>();
        assert_eq!((year_of("Alpha"), year_of("Beta"), year_of("Gamma")), (vec![Some(1998); 3], vec![Some(1999); 3], vec![Some(1994); 3]));

        // (2) A crate's year condition (a change by design): a reissue, a year set by hand and an original date are of the 1990s.
        let membership = HashMap::new();
        let w = cratarr_rules::crates::World { membership: &membership, favourites: None, favourite_albums: None, uses: None, now: 0, fits: None };
        let nineties = [cratarr_rules::crates::Condition::new("year", false, cratarr_rules::crates::Value::Range { min: Some(1990.0), max: Some(1999.0) })];
        let mut held: Vec<&str> = cratarr_rules::crates::select(&facts, &nineties, &w).into_iter().map(|r| &r[..r.find('/').unwrap()]).collect();
        held.sort_unstable();
        held.dedup();
        assert_eq!(held, ["Alpha", "Beta", "Delta", "Gamma"]);

        // (3) Autoplay by era, and Radio by era, after a song of (a): within five years of 1998 (a change by design).
        let first = index.songs.iter().position(|s| s.album_id == "Alpha").unwrap();
        let after = index.songs[first].id.clone();
        for (mode, by) in [(Mode::Era, cratarr_rules::radio::RadioBy::Track), (Mode::Radio, cratarr_rules::radio::RadioBy::Era)] {
            for n in 0..10 {
                let ask = Ask { mode, by, seed: vec![after.clone()], exclude: vec![after.clone()], last: Some(after.clone()), count: Some(5), ..Ask::default() };
                let picks = choose(&index, &ask, &HashMap::new(), None, &mut cratarr_rules::Rng::seeded(n));
                assert!(!picks.is_empty() && picks.iter().all(|&i| index.songs[i].like.year.is_some_and(|y| y.abs_diff(1998) <= 5)), "{mode:?} {by:?}: {:?}", picks.iter().map(|&i| &index.songs[i].album_id).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn an_album_shows_its_original_year_from_its_files_else_musicbrainz() {
        let album = |t: i64, name: &str, tags: &[(&str, &str)]| {
            let mut all = vec![("title", "A"), ("artist", "Ott"), ("albumartist", "Ott"), ("album", name)];
            all.extend_from_slice(tags);
            row(t, &format!("Ott/{name}/01 A.flac"), &all)
        };
        let folders = || {
            vec![FolderRows {
                folder: FolderKey::of_row(0),
                root: "/music".into(),
                rows: vec![
                    album(1, "Skylon", &[("date", "2012-09-24"), ("musicbrainz_albumid", "rel-skylon")]),
                    album(2, "Mir", &[("date", "2015"), ("originaldate", "2011-03-01"), ("musicbrainz_albumid", "rel-mir")]),
                    album(3, "Odd", &[("date", "2005"), ("musicbrainz_albumid", "rel-odd")]),
                ],
            }]
        };
        let years = |lib: &Library| -> Vec<(String, Option<i64>, Option<i64>)> {
            let db = lib.writer_for_tests();
            let mut st = db.prepare("SELECT name, year, original_year FROM albums ORDER BY name").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
        };
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::refresh(&lib, &folders(), &FolderRules::default()).unwrap();
        assert_eq!(years(&lib)[2], ("Skylon".into(), Some(2012), None), "a reissue's year without anything better");
        let editions: Vec<Option<i64>> = lib.writer_for_tests().prepare("SELECT edition_year FROM albums ORDER BY name").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(editions, [Some(2015), Some(2005), Some(2012)], "each album's edition's year kept beside, as detail");
        let lib = Library::open(None).unwrap();
        lib.set_originals([("rel-skylon".into(), 2008), ("rel-mir".into(), 1999), ("rel-odd".into(), 2009)].into());
        cratarr_discography::serve::served_library::refresh(&lib, &folders(), &FolderRules::default()).unwrap();
        assert_eq!(
            years(&lib),
            [("Mir".into(), Some(1999), Some(1999)), ("Odd".into(), Some(2005), Some(2009)), ("Skylon".into(), Some(2008), Some(2008))],
            "the earliest of the files' original date, MusicBrainz's and the release's own (FINDINGS-SF: Mir's 1999 before its files' 2011)"
        );
        // Release types that come after a build build it again (0.9.6: on the sim they never showed).
        let before = library_originals_print(&lib);
        lib.set_release_types([("mb:rel-odd".into(), (Some("ep".into()), vec!["live".into()]))].into());
        assert_ne!(library_originals_print(&lib), before, "new types change what the library was built from (`change`)");
        let odd: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'Odd'", [], |r| r.get(0)).unwrap();
        let before = library_originals_print(&lib);
        lib.set_incomplete([(odd, Whole { tracks: 12, duration_ms: None, longest_ms: None })].into());
        assert_ne!(library_originals_print(&lib), before, "an album found missing tracks too");
        cratarr_discography::serve::served_library::testing::build(&lib, &folders(), &FolderRules::default()).unwrap();
        let t: (Option<String>, Option<String>, String, Option<String>) = lib
            .writer_for_tests()
            .query_row("SELECT release_type, type_from, secondary, type_why FROM albums WHERE name = 'Odd'", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .unwrap();
        // Changed by design (the owner, 2026-11-21, "Files only"): MusicBrainz's EP goes in nowhere, so no `type_from`; its "live" joins
        // the secondaries.
        assert_eq!(t, (Some("album".into()), None, "live".into(), Some("tracks".into())), "found missing tracks: typed as its twelve-track release");
        // Discogs' types pass asks the same albums as before (by the facts kept, not `type_from`): Odd, MusicBrainz-typed, not.
        assert!(lib.albums_to_type().unwrap().iter().all(|a| a.3 != "Odd"), "a MusicBrainz-typed album isn't asked of Discogs");
    }

    /// Discogs' types pass asks the albums it asked before "Files only" (2026-11-21): by the facts kept, not by
    /// `type_from`, which names no service now. A MusicBrainz-typed album isn't asked, an untyped and a Discogs-typed one are, and a
    /// hand-typed one isn't; so Discogs is asked no more than it was.
    #[test]
    fn discogs_types_pass_asks_the_albums_it_asked_before() {
        let one = |t: i64, name: &str, release: &str| {
            let mut tags = vec![("title", "A"), ("artist", "Ott"), ("albumartist", "Ott"), ("album", name)];
            if !release.is_empty() {
                tags.push(("musicbrainz_albumid", release));
            }
            row(t, &format!("Ott/{name}/01 A.flac"), &tags)
        };
        let folders = || vec![FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![one(1, "Typed", "rel-typed"), one(2, "Untyped", ""), one(3, "Discogs", "rel-dc"), one(4, "Hand", "")] }];
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::refresh(&lib, &folders(), &FolderRules::default()).unwrap();
        let id = |name: &str| -> String { lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = ?1", [name], |r| r.get(0)).unwrap() };
        let (discogs, hand) = (id("Discogs"), id("Hand"));
        lib.set_release_types(
            [("mb:rel-typed".into(), (Some("album".into()), Vec::new())), (format!("dc:{discogs}"), (Some("ep".into()), Vec::new())), ("mb:rel-dc".into(), (None, vec!["live".into()]))].into(),
        );
        lib.set_hand_facts([(hand, HandFacts { kind: Some("ep".into()), ..HandFacts::default() })].into(), HashMap::new());
        cratarr_discography::serve::served_library::testing::build(&lib, &folders(), &FolderRules::default()).unwrap();
        let mut asked: Vec<String> = lib.albums_to_type().unwrap().into_iter().map(|a| a.3).collect();
        asked.sort();
        assert_eq!(asked, ["Discogs", "Untyped"], "MusicBrainz-typed and hand-typed left out, as before");
    }

    #[test]
    fn facts_set_by_hand_win_over_the_files_and_the_rule() {
        let track = |t: i64| {
            let tags = [("title", "A"), ("artist", "Ott"), ("albumartist", "Ott"), ("album", "Skylon"), ("date", "2012"), ("genre", "Dub")];
            row(t, &format!("Ott/Skylon/0{t} A.flac"), &tags)
        };
        let folders = || vec![FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![track(1), track(2)] }];
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::refresh(&lib, &folders(), &FolderRules::default()).unwrap();
        let base: String = lib.writer_for_tests().query_row("SELECT id FROM albums", [], |r| r.get(0)).unwrap();
        let set = HandFacts {
            kind: Some("album".into()),
            secondary: Some(vec!["live".into()]),
            year: Some(2008),
            genres: Some(vec!["Psybient".into()]),
            set: vec!["type", "secondary", "year", "genres"],
            ..HandFacts::default()
        };
        let before = library_originals_print(&lib);
        lib.set_hand_facts([(base, set)].into(), HashMap::new());
        assert_ne!(library_originals_print(&lib), before, "what is set builds the library again");
        cratarr_discography::serve::served_library::testing::build(&lib, &folders(), &FolderRules::default()).unwrap();
        let album: (String, Option<String>, Option<String>, String, i64, i64, String, String) = lib
            .writer_for_tests()
            .query_row("SELECT release_type, type_from, type_why, secondary, year, original_year, genres, set_fields FROM albums", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
            })
            .unwrap();
        let f = '\u{1f}';
        assert_eq!(album, ("album".into(), Some("set".into()), None, "live".into(), 2008, 2008, "Psybient".into(), format!("type{f}secondary{f}year{f}genres")));
        let songs: Vec<String> = lib.writer_for_tests().prepare("SELECT genres FROM songs").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(songs, ["Psybient", "Psybient"], "its tracks' genres too");
        lib.set_hand_facts(HashMap::new(), HashMap::new());
        cratarr_discography::serve::served_library::testing::build(&lib, &folders(), &FolderRules::default()).unwrap();
        let kind: (String, Option<String>) = lib.writer_for_tests().query_row("SELECT release_type, type_why FROM albums", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(kind, ("single".into(), Some("tracks".into())), "reset: as the rule finds it");
    }

    #[test]
    fn an_imported_added_date_comes_first_when_earlier() {
        let lib = Library::open(None).unwrap();
        cratarr_discography::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let id: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'Homogenic'", [], |r| r.get(0)).unwrap();
        lib.set_added([(id.clone(), 5)].into());
        cratarr_discography::serve::served_library::testing::build(&lib, &sample(), &FolderRules::default()).unwrap();
        let created: i64 = lib.writer_for_tests().query_row("SELECT created FROM albums WHERE id = ?1", [&id], |r| r.get(0)).unwrap();
        assert_eq!(created, 5);
        lib.set_added([(id.clone(), 9_999_999_999)].into());
        cratarr_discography::serve::served_library::testing::build(&lib, &sample(), &FolderRules::default()).unwrap();
        let created: i64 = lib.writer_for_tests().query_row("SELECT created FROM albums WHERE id = ?1", [&id], |r| r.get(0)).unwrap();
        assert_eq!(created, 1_700_000_001, "a later one does not move it");
    }

    /// A real catalogue, built into a library: `CRATARR_REAL_CATALOGUE=<copy of catalogue.sqlite> cargo test
    /// real_catalogue -- --ignored --nocapture`. Prints the time taken and what came out.
    #[test]
    #[ignore = "a measurement on a real catalogue's copy (CRATARR_REAL_CATALOGUE), run by hand"]
    fn real_catalogue() {
        let Ok(file) = std::env::var("CRATARR_REAL_CATALOGUE") else { return };
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(Some(Path::new(&file)), vec!["/media/Music".into(), "/media/lidarr-music".into()]).unwrap();
        let lib = Library::open(None).unwrap();
        let t = std::time::Instant::now();
        assert!(crate::app::app_library::refresh_from(&lib, &cat, &FolderRules::default()).unwrap());
        let first = t.elapsed();
        assert!(!crate::app::app_library::refresh_from(&lib, &cat, &FolderRules::default()).unwrap(), "nothing changed");
        println!("read and built {:?}, checked again {:?}, (songs, albums, artists) {:?}", first, t.elapsed() - first, lib.counts().unwrap());
        // One album's files written by Cratarr (0.9.8): only its folder built again.
        let (folder, rel): (i64, String) = lib
            .writer_for_tests()
            .query_row("SELECT folder, rel FROM songs WHERE album_id = (SELECT id FROM albums ORDER BY song_count DESC LIMIT 1) LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        let path = cat.folders().get(FolderKey::of_row(folder)).unwrap().join(&rel);
        let t = std::time::Instant::now();
        let n = crate::app::app_catalogue::record_glue::settle_and_update(&lib, cratarr_core::run::job::Builder::Job(cratarr_core::run::job::Job::for_tests()), &cat, &FolderRules::default(), &[path]).unwrap();
        println!("one album's folder built again: {n} folders in {:?}", t.elapsed());
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        println!("memory: {}", status.lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")).collect::<Vec<_>>().join(", "));
        let db = lib.writer_for_tests();
        let per_folder: Vec<(i64, i64)> =
            db.prepare("SELECT folder, count(*) FROM copies GROUP BY folder").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        println!("albums per folder {per_folder:?}");
        let dirs: i64 = db.query_row("SELECT count(DISTINCT folder || '/' || dir) FROM copies", [], |r| r.get(0)).unwrap();
        println!("distinct album folders {dirs}");
        // Albums whose songs lie in more than one folder, and folders split into several albums: grouping by tags vs folders.
        let split: Vec<(String, i64)> = db
            .prepare("SELECT folder || '/' || substr(rel, 1, length(rel) - length(replace(rel, rtrim(rel, replace(rel, '/', '')), ''))) d, count(DISTINCT album_id) n FROM songs GROUP BY d HAVING n > 1 ORDER BY n DESC LIMIT 8")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        println!("folders split over several albums (first 8): {split:#?}");
    }
}

#[cfg(test)]
mod scrobble {
    use cratarr_domain::ids::AccountId;
    use std::sync::Arc;
    use cratarr_served::serve::Serve;
    use cratarr_listening::app::scrobble::LISTENBRAINZ;
    use cratarr_listening::app::scrobble::Play;
    use cratarr_listening::app::scrobble::now;
    use cratarr_listening::app::scrobble::pass;
    use cratarr_listening::app::listening_data::{UserDataPlays, UserDataScrobbles};
    use crate::app::app_library::AppLibrary;

    fn served_with_a_service(secret: &str) -> Arc<Serve> {
        let serve = Serve::open(None, &|_| None).unwrap();
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.set_scrobble_target(ud_tx, &AccountId::from_raw("me"), LISTENBRAINZ, "me", secret)).unwrap();
        serve
    }

    /// A counted play of `song`, queued as `record` queues it.
    fn played(serve: &Serve, song: &str) {
        serve.userdata.file().write_blocking(|ud_tx| serve.userdata.record(ud_tx, &AccountId::from_raw("me"), (song, "pid"), "al-1", &[], &cratarr_store::userdata::parts::annotations::Heard::counted(now() - 60))).unwrap();
    }

    #[tokio::test]
    async fn the_plays_of_a_library_being_built_wait_in_the_queue() {
        let serve = served_with_a_service(r#"{"token":"t"}"#);
        played(&serve, "tr-1");
        pass(&serve.library, &serve.userdata, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        let left = serve.userdata.due_scrobbles(now(), 500).unwrap();
        assert_eq!(left.iter().map(|q| q.song.as_str()).collect::<Vec<_>>(), ["tr-1"], "not scrobbled with nothing sent");
        assert_eq!(left[0].tries, 0, "and no failure: nothing was tried");
    }

    #[tokio::test]
    async fn a_devices_plays_go_on_while_the_library_is_built() {
        // No token: the pass gets as far as sending, which stops the service, and that is what shows it went on.
        let serve = served_with_a_service("{}");
        played(&serve, "tr-1");
        let named = cratarr_listening::app::listening_data::userdata_scrobbles::Named {
            id: "d1".into(),
            at: now() - 60,
            artist: "Air".into(),
            title: "Talisman".into(),
            album: "Moon Safari".into(),
            album_artist: None,
            duration_secs: Some(256),
            mbid: None,
        };
        assert_eq!(serve.userdata.file().write_blocking(|ud_tx| serve.userdata.hand_over(ud_tx, &AccountId::from_raw("me"), &[named], now())).unwrap().queued, 1);
        pass(&serve.library, &serve.userdata, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert_eq!(serve.userdata.scrobble_targets(&AccountId::from_raw("me")).unwrap()[0].broken.as_deref(), Some("ListenBrainz has no token"));
    }

    #[tokio::test]
    async fn a_song_gone_from_a_library_that_has_songs_still_leaves_the_queue() {
        let serve = served_with_a_service(r#"{"token":"t"}"#);
        let tags = [("title", "One"), ("artist", "Air"), ("album", "Moon Safari"), ("tracknumber", "1")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let row = cratarr_catalogue::catalogue_ext::served::ServedRow { rel: "Air/01.flac".into(), track: Some(1), size: 1, mtime: 1, tags, ..Default::default() };
        cratarr_discography::serve::served_library::refresh(&serve.library, &[cratarr_discography::serve::served_library::FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: "/music".into(), rows: vec![row] }], &Default::default()).unwrap();
        played(&serve, "tr-gone");
        pass(&serve.library, &serve.userdata, cratarr_outside::app::outside::By::for_tests()).await.unwrap();
        assert!(serve.userdata.due_scrobbles(now(), 500).unwrap().is_empty(), "there is nothing to name it by");
    }

    /// SCENARIOS-MN MN.5 (decision 0110): a scrobble says the song's shown title, for every track, by the one way a play is made of
    /// a library song (the pass's and "now playing"'s alike).
    #[test]
    fn a_scrobble_says_the_shown_title() {
        let serve = served_with_a_service("{}");
        let part = "Concerto for Piano and Orchestra no. 2 in B-flat major, op. 83: III. Andante – Più adagio";
        let tags = [("title", "Piano Concerto no. 2 in B-flat major, op. 83: III. Andante"), ("artist", "Emil Gilels"), ("album", "Piano Concertos"), ("tracknumber", "3")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let row = cratarr_catalogue::catalogue_ext::served::ServedRow { rel: "Gilels/03.flac".into(), track: Some(1), size: 1, mtime: 1, tags, ..Default::default() };
        serve.library.set_work_titles([("tr-1".to_string(), part.to_string())].into());
        cratarr_discography::serve::served_library::refresh(&serve.library, &[cratarr_discography::serve::served_library::FolderRows { folder: cratarr_domain::ids::FolderKey::of_row(0), root: "/music".into(), rows: vec![row] }], &Default::default()).unwrap();
        let song = serve.library.songs_by_id(&["tr-1".to_string()]).unwrap().remove(0);
        assert_eq!(Play::of_song(7, &song).title, part);
        let own = cratarr_test_utils::code::production(include_str!("../../../listening/src/app/scrobble.rs"));
        assert_eq!(own.matches(["Play::of", "_song("].concat().as_str()).count(), 2, "the pass and now playing");
    }
}
