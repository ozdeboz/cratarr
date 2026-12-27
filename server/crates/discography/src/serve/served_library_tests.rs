//! The tests of served's methods on the library, moved with them.

#[cfg(test)]
mod album_artist_mbid_tests {
    use super::super::album_artist_mbid;

    const VA: &str = "89ad4ac3-39f7-470e-963a-56509c546377";

    #[test]
    fn the_album_artists_id_is_given_only_to_the_artist_named_beside_it() {
        let va = [(Some(VA), Some("Various Artists")); 3];
        assert_eq!(album_artist_mbid("Rodion & Local Suicide", &va), None, "a compilation's first track artist");
        assert_eq!(album_artist_mbid("Various Artists", &va).as_deref(), Some(VA), "Various Artists itself");
        let own = [(Some("id-gh"), Some("Glass Harbour")), (Some("id-gh"), Some("Glass Harbour")), (Some("id-x"), Some("Salt Meridian"))];
        assert_eq!(album_artist_mbid("Glass Harbour", &own).as_deref(), Some("id-gh"), "beside its name, by majority of those");
        assert_eq!(album_artist_mbid("glass harbour", &own).as_deref(), Some("id-gh"), "its key alike");
        assert_eq!(album_artist_mbid("Glass Harbour", &[(Some("id-gh"), None)]), None, "an id beside no name stands beside no one");
        assert_eq!(album_artist_mbid("Glass Harbour", &[(None, Some("Glass Harbour"))]), None, "no id");
    }
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::super::*;
    use cratarr_domain::incoming::TrackFacts;
    use cratarr_domain::naming::Tags;
    use cratarr_index::serve::library::Library;
    use cratarr_store::serve::library::testing::TWO_KEPT;
    use cratarr_store::serve::library::testing::artist_number_in_tests;
    use cratarr_catalogue::serve::library::testing::copy_rows;
    use cratarr_index::serve::library::testing::dump;
    use cratarr_catalogue::serve::library::testing::row;
    use crate::serve::served_library::ServedLibrary;
    use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueServedRows};
    use cratarr_catalogue::catalogue_in_use::CatalogueInUse;

    /// A download site's stamp, as files carry it in their tags (SCENARIOS-WM).
    pub const STAMP: &str = "www.electronicfresh.com";

    /// A catalogue on two folders of their own, both kept, and a library of them.
    pub fn two_kept(name: &str) -> ([std::path::PathBuf; 2], cratarr_store::catalogue::Catalogue, Library) {
        let roots = [0, 1].map(|n| std::env::temp_dir().join(format!("cratarr-records-{name}-{n}-{}", std::process::id())));
        for root in &roots {
            std::fs::remove_dir_all(root).ok();
            std::fs::create_dir_all(root).unwrap();
        }
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, roots.to_vec()).unwrap();
        let lib = Library::open(None).unwrap();
        lib.set_kinds(TWO_KEPT.to_vec());
        (roots, cat, lib)
    }

    pub fn in_folder(folder: i64, rows: Vec<ServedRow>) -> FolderRows {
        FolderRows { folder: FolderKey::of_row(folder), root: format!("/library{folder}"), rows }
    }

    /// `rows` as a copy's after the take: each file's track has another file.
    pub fn shared(rows: Vec<ServedRow>) -> Vec<ServedRow> {
        rows.into_iter().map(|r| ServedRow { shared: true, ..r }).collect()
    }

    pub fn built_with(kinds: &[(i64, Kind)], folders: &[FolderRows]) -> Library {
        let lib = Library::open(None).unwrap();
        lib.set_kinds(kinds.to_vec());
        crate::serve::served_library::testing::build(&lib, folders, &FolderRules::default()).unwrap();
        lib
    }

    /// `same_as_whole` where it matters what each folder's library is.
    pub fn same_as_whole_in(kinds: &[(i64, Kind)], before: &[FolderRows], after: &[FolderRows]) -> usize {
        against_whole(&built_with(kinds, before), after, || built_with(kinds, after))
    }

    /// `step` brought to `after` where it changed, then against the library `whole` builds: the folders built again.
    fn against_whole(step: &Library, after: &[FolderRows], whole: impl FnOnce() -> Library) -> usize {
        let rules = FolderRules::default();
        crate::serve::served_library::testing::credit_in_tests(step, after, &rules);
        let n = step.update_rows(&with_records(after, &rules), &rules, &Covers::new()).unwrap();
        let (a, b) = (dump(step), dump(&whole()));
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x, y, "built again where it changed, against built whole");
        }
        assert_eq!(a.len(), b.len());
        n
    }

    pub fn sample() -> Vec<FolderRows> {
        let homogenic = |t: i64, n: &str, title: &str| {
            row(t, &format!("Björk/Homogenic (1997)/{n} {title}.flac"), &[
                ("title", title),
                ("artist", "Björk"),
                ("albumartist", "Björk"),
                ("album", "Homogenic"),
                ("tracknumber", n),
                ("date", "1997-09-22"),
                ("genre", "Electronic; Art Pop"),
            ])
        };
        vec![FolderRows {
            folder: FolderKey::of_row(0),
            root: "/music".into(),
            rows: vec![
                homogenic(1, "01", "Hunter"),
                homogenic(2, "02", "Jóga"),
                row(3, "The Orb/Adventures (1991)/01 Little Fluffy Clouds.mp3", &[
                    ("title", "Little Fluffy Clouds"),
                    ("artist", "The Orb"),
                    ("album", "Adventures Beyond the Ultraworld"),
                    ("tracknumber", "1/10"),
                    ("discnumber", "2/2"),
                ]),
            ],
        }]
    }

    /// Every album's folders as the catalogue reads them now: what a build gives `assign_records`.
    pub fn albums_now(cat: &cratarr_store::catalogue::Catalogue) -> Vec<cratarr_catalogue::catalogue_ext::served::AlbumCopy> {
        let folders: Vec<FolderRows> = cat.folders().iter().map(|(folder, root)| FolderRows { folder, root: root.display().to_string(), rows: cat.served_rows(folder).unwrap() }).collect();
        album_copies(&folders, &FolderRules::default())
    }

    /// `before` built whole, then brought to `after` where it changed; against `after` built whole. The folders built
    /// again.
    pub fn same_as_whole(before: &[FolderRows], after: &[FolderRows], facts: impl Fn(&Library)) -> usize {
        let step = Library::open(None).unwrap();
        crate::serve::served_library::testing::build(&step, before, &FolderRules::default()).unwrap();
        facts(&step);
        against_whole(&step, after, || {
            let whole = Library::open(None).unwrap();
            facts(&whole);
            crate::serve::served_library::testing::build(&whole, after, &FolderRules::default()).unwrap();
            whole
        })
    }

    /// Music's MP3 and a second main library's FLAC of record 5, on one set of tracks.
    pub fn two_copies() -> Vec<FolderRows> {
        vec![in_folder(0, shared(copy_rows(1, "A/Album", 5, "MP3", 192))), in_folder(1, shared(copy_rows(1, "A/Album", 5, "FLAC", 900)))]
    }

    pub fn with(mut f: Vec<FolderRows>, change: impl FnOnce(&mut Vec<ServedRow>)) -> Vec<FolderRows> {
        change(&mut f[0].rows);
        f
    }

    /// Stands in for `assign_records` in tests with no catalogue: each group a record of its own, from a stable hash of it,
    /// unless the test named one. So hand-made rows mean what they meant, and production has no fallback.
    pub fn with_records(folders: &[FolderRows], rules: &FolderRules) -> Vec<FolderRows> {
        use md5::Digest;
        let rows: Vec<(FolderKey, &ServedRow)> = folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))).collect();
        let groups: HashMap<(FolderKey, String), AlbumGroup> = grouped(&rows, rules).into_iter().map(|s| ((s.folder, s.row.rel.clone()), s.group)).collect();
        let record = |group: &AlbumGroup| {
            let hash = md5::Md5::digest(group.as_str().as_bytes());
            (u64::from_le_bytes(hash[..8].try_into().unwrap_or_default()) >> 2) as i64
        };
        let of = |f: &FolderRows, r: &ServedRow| ServedRow { record: r.record.or_else(|| groups.get(&(f.folder, r.rel.clone())).map(record)), ..r.clone() };
        folders.iter().map(|f| FolderRows { folder: f.folder, root: f.root.clone(), rows: f.rows.iter().map(|r| of(f, r)).collect() }).collect()
    }

    /// What one file's song credits, read by these rules.
    pub fn credited(tags: &[(&str, &str)], rules: &FolderRules) -> Vec<String> {
        song(&row(1, "Yokota Rothko/01 Do Dekor.flac", tags), FolderKey::of_row(0), rules).files_credit.names
    }

    pub fn keys(names: &[&str]) -> std::collections::BTreeSet<String> {
        names.iter().map(|n| cratarr_domain::identity::artist_key(n)).collect()
    }

    /// What every reader of one file gives: the served song's own fields (`song`), and the pairing's (`TrackFacts::of`).
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    pub fn read(r: &ServedRow, folder: i64) -> (String, String, bool, String, Vec<String>, Option<String>, Vec<String>, String) {
        let s = song(r, FolderKey::of_row(folder), &FolderRules::default());
        let t = TrackFacts::of(&Tags(r.tags.pairs()), &r.rel, r.duration_ms);
        (s.title, s.album, s.album_named, s.album_artist, s.files_credit.names, s.artist_credit, s.album_artists, t.shown().to_string())
    }

    pub fn build(library: &Library, folders: &[FolderRows], rules: &FolderRules) -> Result<()> {
        crate::serve::served_library::testing::credit_in_tests(library, folders, rules);
        library.build_with(&with_records(folders, rules), rules, &Covers::new())
    }

    /// Stands in for the build giving these rows' names their ids, in tests that write with no catalogue.
    pub fn credit_in_tests(library: &Library, folders: &[FolderRows], rules: &FolderRules) {
        for name in credited_artists(folders.iter().flat_map(|f| f.rows.iter().map(move |r| (f.folder, r))), rules, &cratarr_index::catalogue::artists::Credits::default()) {
            library.artists().lock().unwrap_or_else(|p| p.into_inner()).entry(cratarr_domain::identity::artist_key(&name)).or_insert(artist_number_in_tests(&name));
        }
    }

    /// How many rows of a trigram table hold these letters.
    pub fn tri_found(lib: &Library, tri: &str, letters: &str) -> i64 {
        lib.writer_for_tests().query_row(&format!("SELECT count(*) FROM {tri} WHERE {tri} MATCH ?1"), [format!("\"{letters}\"")], |r| r.get(0)).unwrap()
    }

    /// Every name of the library found in its trigram table by its own letters, at its own row.
    pub fn tri_in_step(lib: &Library) {
        let db = lib.writer_for_tests();
        for (tri, table, column) in TRIGRAMS {
            let rows: Vec<(i64, String)> =
                db.prepare(&format!("SELECT n, {column} FROM {table}")).unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
            assert!(!rows.is_empty(), "{table}");
            for (n, name) in rows {
                let letters = cratarr_rules::matcher::letters(&name);
                if letters.chars().count() < 3 {
                    continue;
                }
                let at: i64 = db
                    .query_row(&format!("SELECT count(*) FROM {tri} WHERE {tri} MATCH ?1 AND rowid = ?2"), params![format!("\"{letters}\""), n], |r| r.get(0))
                    .unwrap();
                assert_eq!(at, 1, "{table} {name:?}");
            }
        }
    }

    pub const JOINED: [(&str, &str); 5] = [
        ("title", "Do Dekor"),
        ("album", "Sound Of The Sky"),
        ("artists", "Susumu Yokota"),
        ("artists", "Rothko"),
        ("artists", "Susumu Yokota & Rothko"),
    ];
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::serve::served_library::testing::*;
    use super::testing::{albums_now, same_as_whole, two_copies, with, with_records};
    use cratarr_store::serve::library::testing::artist_number_in_tests;
    use super::testing::{tri_found, tri_in_step};
    use cratarr_index::serve::library::Library;
    use cratarr_store::serve::library::testing::TWO_KEPT;
    use cratarr_catalogue::serve::library::testing::add_files_to;
    use cratarr_catalogue::serve::library::testing::copy_rows;
    use cratarr_index::serve::library::testing::dump;
    use cratarr_index::serve::library::fts_query;
    use cratarr_index::serve::library::testing::one_number;
    use cratarr_catalogue::serve::library::testing::row;
    use cratarr_catalogue::serve::library::testing::tag;
    use cratarr_index::serve::library::year_of;
    use crate::serve::served_library::ServedLibrary;

    /// A library build is named from its turn to its end, whole or only where it changed, so a jump of memory in it says so.
    #[test]
    fn a_library_build_is_named_while_it_holds_its_turn() {
        let lib = Library::open(None).unwrap();
        let turn = lib.turn();
        let works = cratarr_core::memwatch::works();
        assert!(works.iter().any(|w| w.starts_with("library build ")), "{works:?}");
        drop(turn);
    }

    #[test]
    fn nothing_changed_builds_nothing_again() {
        assert_eq!(same_as_whole(&sample(), &sample(), |_| {}), 0);
    }

    #[test]
    fn a_retagged_track_builds_its_album_again_and_nothing_else() {
        let after = with(sample(), |rows| tag(&mut rows[1], "genre", "Electronic; Trip Hop"));
        assert_eq!(same_as_whole(&sample(), &after, |_| {}), 1);
        // A new album artist: the old artist gone.
        let after = with(sample(), |rows| {
            tag(&mut rows[2], "artist", "Orbital");
            tag(&mut rows[2], "albumartist", "Orbital");
        });
        assert_eq!(same_as_whole(&sample(), &after, |_| {}), 1);
    }

    /// As the catalogue has it, a retag changes an album's group and its record stays: `with_records` alone would give it
    /// another by hash, and these two retags would never meet a group new to a known record.
    #[test]
    fn a_retag_keeps_its_record_and_builds_as_a_whole_build_would() {
        let kinds = [(0, Kind::Main)];
        let before = || vec![in_folder(0, copy_rows(1, "A/Album", 5, "FLAC", 900))];
        let genre = with(before(), |rows| tag(&mut rows[1], "genre", "Electronic; Trip Hop"));
        assert_eq!(same_as_whole_in(&kinds, &before(), &genre), 1);
        let renamed = with(before(), |rows| {
            for r in rows.iter_mut() {
                tag(r, "artist", "Orbital");
                tag(r, "albumartist", "Orbital");
            }
        });
        assert_eq!(same_as_whole_in(&kinds, &before(), &renamed), 1);
        let lib = built_with(&kinds, &renamed);
        assert_eq!(lib.writer_for_tests().query_row("SELECT id FROM albums", [], |r| r.get::<_, String>(0)).unwrap(), "al-5", "a new group, the same record");
    }

    #[test]
    fn files_that_come_go_or_move_are_built_as_a_whole_build_would() {
        let new_one = |rows: &mut Vec<ServedRow>| {
            rows.push(row(4, "Björk/Homogenic (1997)/03 Unravel.flac", &[
                ("title", "Unravel"),
                ("artist", "Björk"),
                ("albumartist", "Björk"),
                ("album", "Homogenic"),
                ("tracknumber", "03"),
                ("genre", "Electronic"),
            ]))
        };
        assert_eq!(same_as_whole(&sample(), &with(sample(), new_one), |_| {}), 1);
        assert_eq!(same_as_whole(&sample(), &with(sample(), |rows| drop(rows.remove(0))), |_| {}), 1);
        // The Orb's album moved to another folder: the old one empty, the new one new.
        let moved = with(sample(), |rows| rows[2].rel = "The Orb/Adventures Beyond (1991)/01 Little Fluffy Clouds.mp3".into());
        assert_eq!(same_as_whole(&sample(), &moved, |_| {}), 2);
        // A whole album gone, and its artist with it; a new album by a new artist.
        let swapped = with(sample(), |rows| {
            rows.remove(2);
            rows.push(row(9, "New Order/Movement (1981)/01 Dreams Never End.flac", &[("title", "Dreams Never End"), ("artist", "New Order"), ("album", "Movement")]));
        });
        assert_eq!(same_as_whole(&sample(), &swapped, |_| {}), 2);
    }

    #[test]
    fn an_album_over_two_folders_is_built_again_whole() {
        let two_discs = |disc2: &str| {
            with(sample(), |rows| {
                for (t, d, title) in [(5, "CD1", "Hunter"), (6, "CD2", disc2)] {
                    rows.push(row(t, &format!("Björk/Live Box/{d}/01 {title}.flac"), &[
                        ("title", title),
                        ("artist", "Björk"),
                        ("albumartist", "Björk"),
                        ("album", "Live Box"),
                        ("discnumber", if d == "CD1" { "1" } else { "2" }),
                    ]));
                }
            })
        };
        // One file of the second disc changed: both discs' folders built again (the album's songs are in both).
        assert_eq!(same_as_whole(&two_discs("Jóga"), &two_discs("Jóga (Live)"), |_| {}), 2);
    }

    #[test]
    fn new_analyses_build_their_albums_again() {
        let analysed = with(sample(), |rows| {
            rows[0].analysis = Some(cratarr_catalogue::catalogue_ext::served::RowAnalysis { track_gain_db: -7.5, track_peak: 0.98, bpm: Some(92.0), album: Some((-7.0, 0.99)) })
        });
        assert_eq!(same_as_whole(&sample(), &analysed, |_| {}), 1);
    }

    /// An album knows the hashes 0.15 served it by, and of a folder that disagrees, the one the folder was settled to: the map is
    /// made of nothing else, so a wrong one reads as an old row that matched nothing.
    #[test]
    fn an_album_knows_the_ids_it_had_whatever_its_files_disagree_on() {
        let (roots, cat, _) = two_kept("old-ids");
        add_files_to(&cat, 1, &roots[1], &[("A/01 One.flac", "Most", "One"), ("A/02 Two.flac", "Most", "Two"), ("A/03 Odd.flac", "Odd", "Three")]);
        let albums = albums_now(&cat);
        let album = &albums[0];
        assert_eq!(albums.len(), 1, "one folder, one album");
        let by = album_pid_for_tests("Most", "Artist");
        assert_eq!((album.folder.number(), album.pid.as_str()), (1, by.as_str()), "the first track by place says Most, and so does the album");
        assert_eq!(album.old_id, ids::album_at(&by, cratarr_domain::ids::FolderKey::of_row(1)));
        assert_eq!(album.old_base, ids::album_at(&by, cratarr_domain::ids::FolderKey::of_row(0)));

        // The first by place is the odd one out: the pid is still the album's.
        cat.tag_for_tests(FolderKey::of_row(1), "A/01 One.flac", &[("album", "Odd"), ("albumartist", "Artist"), ("title", "One")]);
        cat.tag_for_tests(FolderKey::of_row(1), "A/03 Odd.flac", &[("album", "Most"), ("albumartist", "Artist"), ("title", "Three")]);
        cat.tag_for_tests(FolderKey::of_row(1), "A/02 Two.flac", &[("album", "Most"), ("albumartist", "Artist"), ("title", "Two")]);
        let albums = albums_now(&cat);
        assert_eq!((albums[0].pid.as_str(), albums[0].old_id.as_str()), (by.as_str(), ids::album_at(&by, cratarr_domain::ids::FolderKey::of_row(1)).as_str()));
        roots.iter().for_each(|r| drop(std::fs::remove_dir_all(r)));
    }

    /// What `ids::album` hashes, from an album's title and artist alone.
    fn album_pid_for_tests(album: &str, artist: &str) -> String {
        let file = row(1, "A/01.flac", &[("album", album)]);
        ids::album_pid(|t| file.first(t), artist)
    }

    /// The whole build gives every name its id: one without is a fault there, and must stop the write, not reach the lists.
    #[test]
    fn a_build_refuses_a_name_with_no_id() {
        let facts = Library::open(None).unwrap().facts();
        assert!(facts.artist("Nobody").unwrap_err().to_string().contains("Nobody"));
    }

    /// The other way to come by it, with one disc moved outside Cratarr: what is left and what moved are not the same tracks.
    #[test]
    fn two_groups_of_one_record_that_are_other_tracks_are_two_records() {
        use cratarr_catalogue::catalogue::identity::same_record;
        let rows = |first: i64, titles: [&str; 2], date: &str| -> Vec<ServedRow> {
            titles.iter().zip(first..).map(|(title, track)| ServedRow { record: Some(7), ..row(track, &format!("X/{date}/{track} {title}.flac"), &[("title", title), ("albumartist", "Artist"), ("album", "Album"), ("date", date)]) }).collect()
        };
        let copies = album_copies(&[in_folder(0, rows(1, ["One", "Two"], "1998")), in_folder(1, rows(3, ["Three", "Four"], "1999"))], &FolderRules::default());
        assert_eq!(copies.len(), 2);
        assert!(!same_record(&copies[0].facts, &copies[1].facts));
        assert!(copies.iter().all(|a| a.split), "worth the catalogue's reading, each held by one record though its tracks are unanimous");
        let copies = album_copies(&two_copies(), &FolderRules::default());
        assert!(copies.iter().all(|a| !a.split), "two copies of one record are as they should be");
    }

    /// The print a build notes: the one asked with, each part its own writes moved as they left it, where the asked print held it as
    /// they found it; a part another write moved first stays as asked (it still owes a build).
    #[test]
    fn a_build_notes_its_own_writes_and_no_other() {
        let print = |files: &str, ids: &str, analysis: &str| {
            format!("catalogue 3 [(0, \"/music\")] 10 originals 0 kinds [(0, Main)] rules ab files {files} covers 1/2/3/0/0 credits 0/0/0 names 1/1000/5 ids {ids} | analysis {analysis}")
        };
        let served = |files: &str, ids: &str| format!("{files} covers 1/2/3/0/0 credits 0/0/0 names 1/1000/5 ids {ids} analysis 4/99/2");
        let take = OwnWrite { before: served("2/30/40/3/0", "d41d"), after: served("2/30/40/7/0", "d41d") };
        let asked = print("2/30/40/3/0", "d41d", "4/99/2");
        assert_eq!(with_own_writes(&asked, &[]), asked, "no write of its own: as asked");
        assert_eq!(with_own_writes(&asked, std::slice::from_ref(&take)), print("2/30/40/7/0", "d41d", "4/99/2"), "a copy's tracks taken: the files' part as the take left it");
        let others = print("3/45/60/3/0", "d41d", "4/99/2");
        assert_eq!(with_own_writes(&others, std::slice::from_ref(&take)), others, "a file another wrote first: the files' part as asked, a build still owed");
        let names = OwnWrite { before: served("2/30/40/3/0", "d41d"), after: served("2/30/40/3/0", "beef") };
        assert_eq!(with_own_writes(&asked, &[take, names]), print("2/30/40/7/0", "beef", "4/99/2"), "two writes, two parts");
    }

    /// Folders have their ids for life: a second main library or someone's own music has an id above 0, and Incoming can
    /// have the lowest.
    #[test]
    fn a_later_folder_can_be_kept() {
        let lib = Library::open(None).unwrap();
        let mut folders = sample();
        let orb = folders[0].rows.pop().unwrap();
        folders.push(FolderRows { folder: FolderKey::of_row(3), root: "/more".into(), rows: vec![orb] });
        crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap();
        let waiting = |lib: &Library| lib.incoming_albums().unwrap().into_iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(waiting(&lib), ["Adventures Beyond the Ultraworld"], "with no word from the app, as it was");
        let orb: String = lib.writer_for_tests().query_row("SELECT album FROM copies WHERE folder = 3", [], |r| r.get(0)).unwrap();
        let bjork: String = lib.writer_for_tests().query_row("SELECT album FROM copies WHERE folder = 0", [], |r| r.get(0)).unwrap();
        for kept in [Kind::Main, Kind::Own] {
            lib.set_kinds(vec![(0, Kind::Main), (3, kept)]);
            assert!(waiting(&lib).is_empty(), "{kept:?}");
            assert!(!lib.in_incoming(&orb).unwrap(), "{kept:?}");
        }
        lib.set_kinds(vec![(3, Kind::Main), (0, Kind::Incoming)]);
        assert_eq!(waiting(&lib), ["Homogenic"], "the first folder is no longer kept");
        assert!(lib.in_incoming(&bjork).unwrap());
        assert_eq!(lib.kind_of(FolderKey::of_row(3)), (Kind::Main, 0), "its place in the libraries' order, not its id");
    }

    /// `covers::place`, `record_health` and `place_track` write where a record plays for most people, not in the lowest
    /// folder id.
    #[test]
    fn the_row_copy_is_the_best_kept_one_not_the_lowest_folder() {
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let album: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'Homogenic'", [], |r| r.get(0)).unwrap();
        lib.writer_for_tests()
            .execute_batch(
                "UPDATE copies SET format = 'MP3', min_kbps = 192, bits = NULL WHERE dir = 'Björk/Homogenic (1997)';
                 INSERT INTO copies SELECT album, 1, 'Better', 'FLAC', 900, size, added, tracks, 16, 44100, 0 FROM copies WHERE dir = 'Björk/Homogenic (1997)';
                 INSERT INTO copies SELECT album, 2, 'Waiting', 'FLAC', 900, size, added, tracks, 24, 96000, 0 FROM copies WHERE dir = 'Björk/Homogenic (1997)';",
            )
            .unwrap();
        lib.set_kinds(vec![(0, Kind::Main), (1, Kind::Main), (2, Kind::Incoming)]);
        assert_eq!(lib.row_copy(&album).unwrap().map(|c| (c.folder.number(), c.dir)), Some((1, "Better".to_string())));
        let copy = lib.copies_of(&album).unwrap().remove(1);
        assert_eq!((copy.kind, copy.order, copy.format.as_deref(), copy.min_kbps, copy.bits, copy.rate), (Kind::Main, 1, Some("FLAC"), Some(900), Some(16), Some(44_100)));
        assert_eq!(lib.row_copy("al-nothing").unwrap(), None);
    }

    /// The library's own grouping is what gets a record: tracks in disc and number order, whatever the paths say.
    #[test]
    fn an_album_goes_to_its_record_in_order() {
        let mut one = row(1, "A/2-01 Late.flac", &[("album", "Album"), ("albumartist", "Artist"), ("title", "Late"), ("discnumber", "2"), ("tracknumber", "1"), ("date", "2001-02-03")]);
        let mut two = row(2, "A/1-02 Early.flac", &[("album", "Album"), ("albumartist", "Artist"), ("title", "Early"), ("discnumber", "1"), ("tracknumber", "2"), ("musicbrainz_albumid", "ABC")]);
        one.duration_ms = Some(100_000);
        two.duration_ms = Some(200_000);
        let folders = [FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![one, two] }];
        let copies = album_copies(&folders, &FolderRules::default());
        let [album] = &copies[..] else { panic!("one album: {copies:?}") };
        assert_eq!(album.tracks, [(2, Some(1), Some(2)), (1, Some(2), Some(1))]);
        assert_eq!((album.title.as_str(), album.artist.as_str(), album.year), ("Album", "Artist", Some(2001)));
        assert_eq!(album.facts.release.as_deref(), Some("abc"));
        assert_eq!(album.facts.tracks[0].title, "early");
        assert_eq!(album.facts.tracks[0].duration_ms, 200_000);
    }

    /// `n` is the library's order: `all_song_ids`, a server's listing and the radio proof's accounts all read it. It follows
    /// the rows, never how record numbers sort as text.
    #[test]
    fn songs_are_numbered_in_the_order_of_the_rows_whatever_their_records() {
        // Record 9's rows first: as text "al-10" sorts before "al-9", so numbered by record these would swap.
        let mut rows = [copy_rows(1, "A/Album", 9, "FLAC", 900), copy_rows(3, "B/Album", 10, "FLAC", 900)].concat();
        rows[2..].iter_mut().for_each(|r| tag(r, "album", "Other"));
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, rows)]);
        assert_eq!(lib.all_song_ids().unwrap(), ["tr-1", "tr-2", "tr-3", "tr-4"]);
    }

    /// A retag can put two copies of one folder in one group, so two files of one track reach one group, and `songs.id` must
    /// hold for any input: a failed insert here stops the library updating for good.
    #[test]
    fn two_files_of_one_track_make_one_song() {
        let mut once = copy_rows(1, "A/Album", 5, "FLAC", 900);
        let mut twice = once.clone();
        twice.push(ServedRow { rel: "A/Album/01 One (again).flac".into(), ..once[0].clone() });
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, twice.clone())]);
        assert_eq!(lib.counts().unwrap().0, 2, "two tracks, one of them with two files");
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copy_files"), 3, "every file is built");
        assert_eq!(one_number(&lib, "SELECT tracks FROM copies"), 2);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM song_artists WHERE song_id = 'tr-1'"), 1);
        assert_eq!(lib.file_of("tr-1").unwrap(), Some((0, "A/Album/01 One (again).flac".to_string())), "the first by path, however they came");
        twice.reverse();
        assert_eq!(built_with(&[(0, Kind::Main)], &[in_folder(0, twice.clone())]).file_of("tr-1").unwrap(), lib.file_of("tr-1").unwrap());
        same_as_whole_in(&[(0, Kind::Main)], &[in_folder(0, once.clone())], &[in_folder(0, twice.clone())]);
        same_as_whole_in(&[(0, Kind::Main)], &[in_folder(0, twice)], &[in_folder(0, once.clone())]);
        // Over two folders of one group, as a copy over CD1 and CD2 can be.
        once[1].rel = "A/Album/CD2/02 Two.flac".into();
        once.push(ServedRow { rel: "A/Album/CD1/01 One.flac".into(), ..once[0].clone() });
        once[0].rel = "A/Album/CD2/01 One.flac".into();
        assert_eq!(built_with(&[(0, Kind::Main)], &[in_folder(0, once)]).counts().unwrap().0, 2);
    }

    /// A library's list says each copy as it is there, and goes by when that copy came: a new copy of an old record is news
    /// in Incoming, and with a limit it would otherwise be the first to fall off.
    #[test]
    fn a_library_lists_its_own_copy_of_a_record_by_when_it_came() {
        let mut old = copy_rows(1, "A/Album", 5, "MP3", 192);
        old.iter_mut().for_each(|r| r.born = Some(100));
        let mut other = copy_rows(21, "B/Other", 6, "FLAC", 900);
        other.iter_mut().for_each(|r| {
            r.born = Some(5_000);
            r.came = Some(5_000);
            tag(r, "album", "Other");
        });
        let mut new = copy_rows(1, "A/Album", 5, "FLAC", 900);
        new.iter_mut().for_each(|r| {
            r.born = Some(100);
            r.came = Some(9_000);
        });
        let lib = built_with(&[(0, Kind::Main), (1, Kind::Incoming)], &[in_folder(0, old), in_folder(1, [new, other].concat())]);
        let listed = lib.albums_in(FolderKey::of_row(1), 1).unwrap();
        assert_eq!(listed.len(), 1);
        let c = &listed[0];
        assert_eq!((c.album.id.as_str(), c.dir.as_str(), c.format.as_deref(), c.kbps, c.bits, c.rate, c.added), ("al-5", "A/Album", Some("FLAC"), Some(900), Some(16), Some(44_100), Some(9_000)));
        assert_eq!(c.size, 40_000_000, "its two files' bytes");
        assert_eq!(lib.albums_in(FolderKey::of_row(0), 10).unwrap()[0].format.as_deref(), Some("MP3"), "the other library's is its own");
    }

    /// Copies hold one set of tracks, so a record shows them once, each from the copy that plays.
    #[test]
    fn two_copies_are_one_album_with_one_set_of_songs() {
        let lib = built_with(&TWO_KEPT, &two_copies());
        assert_eq!(lib.counts().unwrap().0, 2);
        assert_eq!(lib.counts().unwrap().1, 1);
        assert_eq!(one_number(&lib, "SELECT record FROM albums"), 5);
        let album = lib.album("al-5").unwrap().expect("the record's id");
        assert_eq!(album.song_count, 2);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copy_files"), 4);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copies"), 2);
        let (format, kbps): (String, i64) = lib.writer_for_tests().query_row("SELECT format, min_kbps FROM albums", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((format.as_str(), kbps), ("FLAC", 900), "the copy that plays");
        assert_eq!(lib.file_of("tr-1").unwrap(), Some((1, "A/Album/01 One.flac".to_string())), "the row copy's file: `file_for` falls back on it");
        assert_eq!(lib.albums_of_files(&[(0, "A/Album/01 One.mp3".to_string())]).unwrap(), ["al-5"], "and the other copy's file says its record");
        let (folder, dir, _, first) = lib.album_art("al-5").unwrap().unwrap();
        assert_eq!((folder.number(), dir.as_str(), first.as_deref()), (1, "A/Album", Some("A/Album/01 One.flac")));
    }

    /// A track the copy that plays lacks is listed all the same, from the next copy that holds it, and a build where it changed
    /// must come to the same. `albums`' row stays that of the copy that plays, whichever file sorts first: a path from another
    /// library joined to its folder finds no cover, and its tags would name the record. Each copy lacks a track here, as a whole one
    /// would be the one that plays.
    #[test]
    fn a_record_lists_every_track_the_row_copys_file_first() {
        let mut lacking = two_copies();
        lacking[0].rows.remove(1);
        lacking[1].rows.remove(0);
        lacking[1].rows.iter_mut().for_each(|r| tag(r, "album", "Album (the one that plays)"));
        let lib = built_with(&TWO_KEPT, &lacking);
        assert_eq!(lib.file_of("tr-2").unwrap(), Some((1, "A/Album/02 Two.flac".to_string())), "the row copy's");
        assert_eq!(lib.file_of("tr-1").unwrap(), Some((0, "A/Album/01 One.mp3".to_string())), "the other copy's, as the row copy lacks it");
        assert_eq!(lib.album("al-5").unwrap().expect("one album").song_count, 2);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copy_files"), 2);
        let name: String = lib.writer_for_tests().query_row("SELECT name FROM albums", [], |r| r.get(0)).unwrap();
        assert_eq!(name, "Album (the one that plays)", "though the other copy's file sorts first");
        let ranked: i64 = lib.writer_for_tests().query_row("SELECT count(*) FROM copies WHERE tracks = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(ranked, 2, "each copy counts what it holds");
        same_as_whole_in(&TWO_KEPT, &two_copies(), &lacking);
        same_as_whole_in(&TWO_KEPT, &lacking, &two_copies());
    }

    /// A record's picture is found by the copy that plays, its print made from that copy's first file. Two copies can lie in one
    /// folder, and `songs` lists a track the row copy lacks from the other: that file sorts first, and is not its picture. The other
    /// lacks one too, as a whole copy would be the one that plays.
    #[test]
    fn a_records_art_is_its_row_copys_though_the_other_lies_beside_it() {
        let (mut plain, mut better) = (copy_rows(1, "B/Other", 5, "MP3", 192), copy_rows(1, "C/Row", 5, "FLAC", 900));
        plain.iter_mut().for_each(|r| tag(r, "date", "1999"));
        plain.remove(1);
        better.remove(0);
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, [shared(plain), shared(better)].concat())]);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copies"), 2, "two copies in one library, or this proves nothing");
        assert_eq!(lib.file_of("tr-1").unwrap(), Some((0, "B/Other/01 One.mp3".to_string())), "the track the row copy lacks");
        let (folder, dir, _, first) = lib.album_art("al-5").unwrap().unwrap();
        assert_eq!((folder.number(), dir.as_str(), first.as_deref()), (0, "C/Row", Some("C/Row/02 Two.flac")));
        // A copy at the top of its library has no folder to go by.
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, copy_rows(1, "x", 5, "FLAC", 900).into_iter().map(|r| ServedRow { rel: r.rel.trim_start_matches("x/").to_string(), ..r }).collect())]);
        assert_eq!(lib.album_art("al-5").unwrap().unwrap().3.as_deref(), Some("01 One.flac"));
    }

    /// An Incoming copy plays only when named, though it is the better, and it is no album of its own beside the kept one.
    #[test]
    fn an_incoming_copy_of_a_kept_record_is_a_copy_not_an_album() {
        let kinds = [(0, Kind::Main), (1, Kind::Incoming)];
        let lib = built_with(&kinds, &two_copies());
        assert_eq!(lib.counts().unwrap().1, 1);
        assert_eq!(lib.file_of("tr-1").unwrap(), Some((0, "A/Album/01 One.mp3".to_string())));
        assert_eq!(lib.incoming_albums().unwrap().iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["al-5"], "it waits to be looked at");
        assert!(!lib.in_incoming("al-5").unwrap(), "the record is kept: not \"unreviewed\"");
        assert_eq!(lib.album_in(FolderKey::of_row(1), "A/Album").unwrap().as_deref(), Some("al-5"));
        let only = built_with(&kinds, &[in_folder(1, copy_rows(11, "A/Album", 5, "FLAC", 900))]);
        assert!(only.in_incoming("al-5").unwrap(), "nothing else holds it");
        assert_eq!(only.file_of("tr-11").unwrap(), Some((1, "A/Album/01 One.flac".to_string())), "its one copy plays");
    }

    /// One rule per shown fact (FINDINGS-SF gap 5, red first): an album's disc count is counted from its record's places, the same
    /// ones that order it, not its files' disc tags. Red: a record its list places on two discs, its files tagged with none,
    /// counted one.
    #[test]
    fn the_disc_count_is_counted_from_the_records_places() {
        let mut rows = copy_rows(1, "A/Album", 5, "FLAC", 900);
        rows[0].place = Some((Some(1), Some(1)));
        rows[1].place = Some((Some(2), Some(1)));
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, rows)]);
        assert_eq!(one_number(&lib, "SELECT discs FROM albums"), 2, "two discs, as the record's places say");
    }

    #[test]
    fn a_cd1_cd2_album_stays_one_copy() {
        let discs = |first: i64, record: i64| {
            let mut rows = copy_rows(first, "A/Album", record, "FLAC", 900);
            rows[0].rel = "A/Album/CD1/01 One.flac".into();
            rows[1].rel = "A/Album/CD2/02 Two.flac".into();
            rows
        };
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, discs(1, 5))]);
        let dirs: Vec<(String, i64)> = lib.writer_for_tests().prepare("SELECT dir, tracks FROM copies").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(dirs, [("A/Album".to_string(), 2)]);
        assert_eq!(one_number(&lib, "SELECT count(DISTINCT dir) FROM copy_files"), 2);
        let lib = built_with(&[(0, Kind::Main), (1, Kind::Main)], &[in_folder(0, discs(1, 5)), in_folder(1, copy_rows(1, "Elsewhere", 5, "MP3", 192))]);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copies"), 2, "and a second copy beside it");
        assert_eq!(lib.counts().unwrap().0, 2);
    }

    /// A copy's key is (album, folder, dir), and a group's `dir` is only what its files share: two groups of one record can
    /// meet at one, where each was its own album before the flip.
    #[test]
    fn two_groups_of_one_record_at_one_place_are_one_copy() {
        let dated = |track: i64, rel: &str, date: &str| ServedRow {
            record: Some(5),
            ..row(track, rel, &[("title", "T"), ("artist", "Artist"), ("albumartist", "Artist"), ("album", "Album"), ("date", date)])
        };
        let rows = vec![dated(1, "P/a/1.flac", "2001"), dated(2, "P/b/2.flac", "2001"), dated(3, "P/c/3.flac", "2002"), dated(4, "P/d/4.flac", "2002")];
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, rows)]);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copies"), 1);
        assert_eq!(one_number(&lib, "SELECT tracks FROM copies"), 4);
        assert_eq!(lib.counts().unwrap().0, 4);
    }

    /// Which copy plays can change with any of them, so a record goes whole: built where it changed must still be what a
    /// whole build gives.
    #[test]
    fn a_record_of_two_copies_is_built_again_as_a_whole_build_would() {
        let retagged = |mut f: Vec<FolderRows>, folder: usize| {
            tag(&mut f[folder].rows[0], "genre", "Dub");
            f
        };
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &two_copies()), 0);
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &retagged(two_copies(), 0)), 2, "a copy that does not play: both are built");
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &retagged(two_copies(), 1)), 2, "the copy that plays");
        // A better copy comes, and the other goes: what plays, and with it every song, changes hands.
        let first = two_copies().swap_remove(0);
        let alone = || vec![in_folder(0, first.rows.clone())];
        assert_eq!(same_as_whole_in(&TWO_KEPT, &alone(), &two_copies()), 2);
        let second = two_copies().swap_remove(1);
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &alone()), 2, "the copy that played goes");
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &[in_folder(1, second.rows.clone())]), 2, "the one that did not");
        // One file of the copy that plays goes, and a copy with a track fewer is still the better.
        let mut short = two_copies();
        short[1].rows.pop();
        assert_eq!(same_as_whole_in(&TWO_KEPT, &two_copies(), &short), 2);
    }

    #[test]
    fn a_row_with_no_record_is_not_served() {
        let rules = FolderRules::default();
        let lib = Library::open(None).unwrap();
        lib.build_with(&sample(), &rules, &Covers::new()).unwrap();
        assert_eq!(lib.counts().unwrap(), (0, 0, 0));
        // One of a folder's files has none yet: it had its say in the grouping, and it waits. Nothing to build again for it.
        let mut rows = copy_rows(1, "A/Album", 5, "FLAC", 900);
        rows[1].record = None;
        let folders = [in_folder(0, rows)];
        crate::serve::served_library::testing::credit_in_tests(&lib, &folders, &rules);
        lib.build_with(&folders, &rules, &Covers::new()).unwrap();
        assert_eq!(lib.counts().unwrap().0, 1);
        assert_eq!(one_number(&lib, "SELECT count(*) FROM copy_files"), 1);
        assert_eq!(lib.update_rows(&folders, &rules, &Covers::new()).unwrap(), 0);
    }

    /// `update_rows` once looked at each copy with a print made from the one that plays. What shows of a record's cover is
    /// the copy that plays, so only its files count.
    #[test]
    fn a_cover_changed_in_a_copy_that_does_not_play_builds_nothing() {
        let rules = FolderRules::default();
        let folders = with_records(&two_copies(), &rules);
        let stamp = |print: &str| cratarr_catalogue::catalogue_ext::served::CoverDir { stamp: print.to_string(), files: Vec::new() };
        let covers = |at: i64, print: &str| Covers::from([((cratarr_domain::ids::FolderKey::of_row(at), "A/Album".to_string()), stamp(print))]);
        let lib = Library::open(None).unwrap();
        lib.set_kinds(TWO_KEPT.to_vec());
        crate::serve::served_library::testing::credit_in_tests(&lib, &folders, &rules);
        lib.build_with(&folders, &rules, &covers(1, "a")).unwrap();
        assert_eq!(lib.update_rows(&folders, &rules, &covers(1, "a")).unwrap(), 0);
        let both = Covers::from([((cratarr_domain::ids::FolderKey::of_row(0), "A/Album".to_string()), stamp("b")), ((cratarr_domain::ids::FolderKey::of_row(1), "A/Album".to_string()), stamp("a"))]);
        assert_eq!(lib.update_rows(&folders, &rules, &both).unwrap(), 0, "the other copy's");
        assert_eq!(lib.update_rows(&folders, &rules, &covers(1, "c")).unwrap(), 2, "the one that plays: the record goes whole");
    }

    /// S4.10: an album's cover print is made from what the catalogue's walk kept of its folder's cover files, the disk not read
    /// again (a whole build listed every album's folder over the music's mount: 126 of its 128 s on production's data). Red first:
    /// the folder not on this disk, the build found no cover.
    #[test]
    fn the_cover_is_the_catalogues_not_the_disks() {
        let rules = FolderRules::default();
        let folders = with_records(&[in_folder(0, copy_rows(1, "A/Album", 3, "FLAC", 900))], &rules);
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::testing::credit_in_tests(&lib, &folders, &rules);
        let ns: i64 = 1_795_000_000_123_456_789;
        let kept = |at: i64| Covers::from([((cratarr_domain::ids::FolderKey::of_row(0), "A/Album".to_string()), cratarr_catalogue::catalogue_ext::served::CoverDir { stamp: format!("cover.jpg:1200:{at};"), files: vec![("cover.jpg".into(), 1200, at)] })]);
        let cover = |lib: &Library| -> Option<String> { lib.writer_for_tests().query_row("SELECT cover FROM albums", [], |r| r.get(0)).unwrap() };
        lib.build_with(&folders, &rules, &kept(ns)).unwrap();
        let at = Path::new(&folders[0].root).join("A/Album").join("cover.jpg");
        let print = cratarr_media::serve::art::print_from(&at, 1200, ns as u128);
        assert!(cover(&lib).is_some_and(|c| c.ends_with(&format!("_{print}"))), "the kept cover's print, from the catalogue: {:?}", cover(&lib));
        // Kept before 0.18 (seconds): the disk asked as before; the folder is not on this one, so no cover, as a build gave then.
        lib.build_with(&folders, &rules, &kept(1_795_000_000)).unwrap();
        assert_eq!(cover(&lib), None, "kept in seconds: asked of the disk");
    }

    /// A record must not read as lacking what one of its copies has: staging's Trym has no year on the copy a list could show.
    #[test]
    fn a_record_takes_what_its_copy_that_plays_lacks_from_another() {
        let mut plain = copy_rows(1, "A/Album", 5, "MP3", 192);
        plain.iter_mut().for_each(|r| r.tags.retain(|(n, _)| n != "date"));
        let mut tagged = copy_rows(1, "A/Album", 5, "MP3", 128);
        for r in &mut tagged {
            r.tags.push(("date".into(), "2023".into()));
            r.tags.push(("musicbrainz_albumid".into(), "abc".into()));
            r.tags.push(("genre".into(), "Dub".into()));
        }
        let lib = built_with(&[(0, Kind::Main), (1, Kind::Incoming)], &[in_folder(0, plain), in_folder(1, tagged)]);
        let (mbid, year, genres): (String, i64, String) = lib.writer_for_tests().query_row("SELECT mbid, year, genres FROM albums", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!((mbid.as_str(), year, genres.as_str()), ("abc", 2023, "Dub"));
    }

    /// 12 albums on the real library have the date `0001-01-01`: L.A. Woman says 1971 in its original date, and the year 1
    /// beat it.
    #[test]
    fn a_placeholder_date_is_no_year() {
        assert_eq!(year_of("0001-01-01"), None);
        assert_eq!(year_of("0000"), None);
        assert_eq!(year_of("1971-04-19"), Some(1971));
        let mut rows = copy_rows(1, "A/Album", 5, "FLAC", 900);
        for r in &mut rows {
            r.tags.push(("date".into(), "0001-01-01".into()));
            r.tags.push(("originaldate".into(), "1971".into()));
        }
        let folders = [in_folder(0, rows)];
        // The copy and the album say one year, by the one rule (the original year): the placeholder date is none, its original 1971.
        assert_eq!(album_copies(&folders, &FolderRules::default())[0].year, Some(1971));
        assert_eq!(one_number(&built_with(&[(0, Kind::Main)], &folders), "SELECT year FROM albums"), 1971);
    }

    /// Two folders under one album id, as staging's Stellar - Tunnel: one group, one copy at what they share, every file built.
    #[test]
    fn one_group_in_two_artists_folders_is_one_copy_at_their_root() {
        let mut rows = copy_rows(1, "x", 5, "FLAC", 900);
        rows[0].rel = "One Artist/Album/01 One.flac".into();
        rows[1].rel = "Other Artist/Album/02 Two.flac".into();
        let lib = built_with(&[(0, Kind::Main)], &[in_folder(0, rows.clone())]);
        let dir: String = lib.writer_for_tests().query_row("SELECT dir FROM copies", [], |r| r.get(0)).unwrap();
        assert_eq!(dir, "", "the library's root");
        assert_eq!(one_number(&lib, "SELECT count(DISTINCT dir) FROM copy_files"), 2);
        let mut changed = rows.clone();
        tag(&mut changed[1], "genre", "Dub");
        assert_eq!(same_as_whole_in(&[(0, Kind::Main)], &[in_folder(0, rows)], &[in_folder(0, changed)]), 2, "both its folders");
    }

    #[test]
    fn songs_albums_and_artists_come_from_the_tags() {
        let lib = Library::open(None).unwrap();
        assert!(crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap());
        assert_eq!(lib.counts().unwrap(), (3, 2, 2));
        let db = lib.writer_for_tests();
        let (count, genres, dir, year, created): (i64, String, String, i64, i64) = db
            .query_row("SELECT a.song_count, a.genres, c.dir, a.year, a.created FROM albums a JOIN copies c ON c.album = a.id WHERE a.name = 'Homogenic'", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap();
        assert_eq!((count, genres.as_str(), dir.as_str(), year, created), (2, "Electronic\u{1f}Art Pop", "Björk/Homogenic (1997)", 1997, 1_700_000_001));
        let (track, disc): (i64, i64) =
            db.query_row("SELECT track_no, disc_no FROM songs WHERE title = 'Little Fluffy Clouds'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((track, disc), (1, 2));
        let order: String = db.query_row("SELECT order_name FROM artists WHERE name = 'The Orb'", [], |r| r.get(0)).unwrap();
        assert_eq!(order, "orb");
    }

    /// What a copy says of its files, and of each one apart. A file with no track yet serves nothing, so it is in neither.
    #[test]
    fn a_copy_is_one_folders_files() {
        let tags = |disc: &'static str| [("title", "t"), ("artist", "Björk"), ("albumartist", "Björk"), ("album", "Live Box"), ("discnumber", disc)];
        let mut one = row(1, "Björk/Live Box/CD1/01 Hunter.flac", &tags("1"));
        let mut two = row(2, "Björk/Live Box/CD2/01 Jóga.flac", &tags("2"));
        (one.size, one.kbps, one.came, one.bits, one.rate, one.record) = (30, Some(900), Some(200), Some(24), Some(96_000), Some(5));
        (two.size, two.kbps, two.came, two.bits, two.rate, two.record) = (20, Some(700), Some(100), Some(16), Some(44_100), Some(5));
        one.analysis = Some(cratarr_catalogue::catalogue_ext::served::RowAnalysis { track_gain_db: -4.0, track_peak: 0.5, bpm: Some(120.0), album: Some((-5.0, 0.75)) });
        let mut trackless = row(3, "Björk/Live Box/CD2/02 New.flac", &tags("2"));
        trackless.track = None;
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &[FolderRows { folder: FolderKey::of_row(4), root: "/music".into(), rows: vec![one.clone(), two.clone(), trackless] }], &FolderRules::default()).unwrap();
        let db = lib.writer_for_tests();
        let album: String = db.query_row("SELECT id FROM albums", [], |r| r.get(0)).unwrap();
        type Copy = (String, i64, String, Option<String>, Option<i64>, i64, Option<i64>, i64, Option<i64>, Option<i64>);
        let copies: Vec<Copy> = db
            .prepare("SELECT album, folder, dir, format, min_kbps, size, added, tracks, bits, rate FROM copies")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(copies, [(album.clone(), 4, "Björk/Live Box".to_string(), Some("FLAC".to_string()), Some(700), 50, Some(100), 2, Some(16), Some(44_100))], "two discs, one copy");
        type File = (String, String, String, String, i64, Option<String>, Option<i64>, Option<i64>, Option<i64>);
        let files: Vec<File> = db
            .prepare("SELECT rel, dir, song, src, size, suffix, kbps, duration_ms, bpm FROM copy_files WHERE folder = 4 AND album = ?1 ORDER BY rel")
            .unwrap()
            .query_map([&album], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let flac = || Some("flac".to_string());
        assert_eq!(files, [
            (one.rel.clone(), "Björk/Live Box/CD1".to_string(), cratarr_rules::ids::song(1), row_src(&one, None), 30, flac(), Some(900), Some(200_000), Some(120)),
            (two.rel.clone(), "Björk/Live Box/CD2".to_string(), cratarr_rules::ids::song(2), row_src(&two, None), 20, flac(), Some(700), Some(200_000), None),
        ]);
        let rg: (Option<f64>, Option<f64>, Option<f64>, Option<f64>) = db
            .query_row("SELECT rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak FROM copy_files WHERE rel = ?1", [&one.rel], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap();
        assert_eq!(rg, (Some(-4.0), Some(0.5), Some(-5.0), Some(0.75)));
    }

    /// `None` sorts first: this is the line between a copy read and one that ranks last until the reader gets there.
    #[test]
    fn one_unread_file_leaves_its_copy_unread() {
        let read = |r: ServedRow| ServedRow { bits: Some(16), rate: Some(44_100), ..r };
        let tags = [("title", "t"), ("artist", "A"), ("album", "X")];
        let (one, two) = (read(row(1, "A/X/01 t.flac", &tags)), row(2, "A/X/02 t.flac", &tags));
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &[FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![one, two] }], &FolderRules::default()).unwrap();
        let copy: (Option<i64>, Option<i64>) = lib.writer_for_tests().query_row("SELECT bits, rate FROM copies", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(copy, (None, None));
    }

    /// The same tags in two folders with tracks of their own are two records until something says otherwise: a file of one
    /// changing is that record's alone.
    #[test]
    fn the_same_album_in_two_folders_is_built_again_where_it_changed() {
        let second = |mut f: Vec<FolderRows>| {
            let rows = f[0].rows.iter().map(|r| ServedRow { track: r.track.map(|t| t + 10), ..r.clone() }).collect();
            f.push(FolderRows { folder: FolderKey::of_row(1), root: "/incoming".into(), rows });
            f
        };
        let before = second(sample());
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::testing::build(&lib, &before, &FolderRules::default()).unwrap();
        let copies: i64 = lib.writer_for_tests().query_row("SELECT count(*) FROM copies", [], |r| r.get(0)).unwrap();
        assert_eq!(copies, 4);
        let mut after = second(sample());
        tag(&mut after[1].rows[1], "genre", "Electronic; Trip Hop");
        assert_eq!(same_as_whole(&before, &after, |_| {}), 1);
    }

    /// What the flip does to a file of a copy that does not play: its row in `copy_files` stays, it has none in `songs`.
    fn off_the_songs(lib: &Library, rel: &str) {
        let db = lib.writer_for_tests();
        let (n, id): (i64, String) = db.query_row("SELECT n, id FROM songs WHERE rel = ?1", [rel], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        db.execute("DELETE FROM songs_fts WHERE rowid = ?1", [n]).unwrap();
        db.execute("DELETE FROM songs_tri_fts WHERE rowid = ?1", [n]).unwrap();
        db.execute("DELETE FROM song_artists WHERE song_id = ?1", [&id]).unwrap();
        db.execute("DELETE FROM songs WHERE n = ?1", [n]).unwrap();
    }

    /// Compared with `songs`, such a file would look new at every pass, and a folder of nothing else would have nothing
    /// to clear: its album would still stand, and writing it again would break `albums.id`.
    #[test]
    fn a_file_with_no_row_in_songs_is_neither_new_nor_left_behind() {
        let rules = FolderRules::default();
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::testing::build(&lib, &sample(), &rules).unwrap();
        off_the_songs(&lib, &sample()[0].rows[2].rel);
        assert_eq!(lib.update_rows(&with_records(&sample(), &rules), &rules, &Covers::new()).unwrap(), 0, "as it was built");
        let changed = with(sample(), |rows| tag(&mut rows[2], "genre", "Ambient"));
        assert_eq!(lib.update_rows(&with_records(&changed, &rules), &rules, &Covers::new()).unwrap(), 1);
        let whole = Library::open(None).unwrap();
        crate::serve::served_library::testing::build(&whole, &changed, &rules).unwrap();
        assert_eq!(dump(&lib), dump(&whole));
    }

    /// Once a copy holds the record's track, `songs` names the other file. The lookups by place read the file's own row,
    /// or Health's and a playlist's files in that copy would go blind.
    #[test]
    fn a_file_of_a_copy_that_does_not_play_is_found_by_its_place() {
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let (rel, other) = ("Björk/Homogenic (1997)/01 Hunter.flac", "Elsewhere/01 Hunter.flac");
        lib.writer_for_tests()
            .execute_batch(&format!(
                "INSERT INTO copy_files SELECT 1, '{other}', 'Elsewhere', song, album, src, size, suffix, kbps, duration_ms, bpm,
                   rg_track_gain, rg_track_peak, rg_album_gain, rg_album_peak FROM copy_files WHERE rel = '{rel}';
                 INSERT INTO copies SELECT album, 1, 'Elsewhere', format, min_kbps, size, added, tracks, bits, rate, short FROM copies WHERE dir = 'Björk/Homogenic (1997)';"
            ))
            .unwrap();
        let (song, album): (String, String) = lib.writer_for_tests().query_row("SELECT song, album FROM copy_files WHERE rel = ?1", [other], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(song, cratarr_rules::ids::song(1));
        assert_eq!(lib.song_at(FolderKey::of_row(1), other).unwrap(), Some((song.clone(), album.clone(), "Hunter".to_string())));
        assert_eq!(lib.albums_of_files(&[(1, other.to_string())]).unwrap(), [album.clone()]);
        let by_rel = lib.songs_by_rel(FolderKey::of_row(1)).unwrap();
        assert_eq!((by_rel.len(), by_rel[other].song.as_str(), by_rel[other].album.as_str()), (1, song.as_str(), album.as_str()));
        assert_eq!(by_rel[other].genres, ["Electronic", "Art Pop"], "its track's");
        assert_eq!(lib.songs_by_rel(FolderKey::of_row(0)).unwrap().len(), 3, "the other folder's as they were");
        let (copies, files) = lib.album_arrivals().unwrap();
        assert!(copies.contains(&(album.clone(), 1, Some(1_700_000_001))), "{copies:?}");
        assert!(files.contains(&(song, album, 1, other.to_string())), "{files:?}");
    }

    /// A library from before these tables is built again, as any of another layout is: nothing carries over to go wrong.
    #[test]
    fn a_library_of_the_layout_before_is_built_again_with_its_copies() {
        let dir = std::env::temp_dir().join(format!("cratarr-layout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.sqlite");
        let _ = std::fs::remove_file(&file);
        {
            let lib = Library::open(Some(file.as_path())).unwrap();
            assert!(crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap());
            lib.writer_for_tests().execute_batch(&format!("DROP TABLE copies; DROP TABLE copy_files; PRAGMA user_version = {}", LAYOUT - 1)).unwrap();
        }
        let lib = Library::open(Some(file.as_path())).unwrap();
        assert_eq!(lib.counts().unwrap(), (0, 0, 0), "emptied, not read as it was");
        assert!(crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap(), "and built");
        assert_eq!(lib.writer_for_tests().query_row("SELECT count(*) FROM copies", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_songs_tagged_total_is_kept_from_its_number_or_its_total_tag() {
        // The Orb's "1/10"; Homogenic's second track with TOTALTRACKS, its first with none.
        let tagged = with(sample(), |rows| rows[1].tags.push(("totaltracks".into(), "10".into())));
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &tagged, &FolderRules::default()).unwrap();
        let mut totals: Vec<Vec<u32>> = lib.track_totals(None).unwrap().into_values().collect();
        totals.sort();
        assert_eq!(totals, [vec![10], vec![10]]);
    }

    #[test]
    fn an_albums_length_is_its_songs_summed_and_unknown_when_one_is() {
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let listed = lib.albums_in(FolderKey::of_row(0), 10).unwrap();
        let homogenic = listed.iter().find(|c| c.album.name == "Homogenic").unwrap();
        assert_eq!(homogenic.secs, Some(400.0), "two songs of 200 s");
        assert_eq!(lib.album_facts(&homogenic.album.id).unwrap().unwrap().3, Some(400.0));
        let untimed = with(sample(), |rows| rows[1].duration_ms = None);
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &untimed, &FolderRules::default()).unwrap();
        let listed = lib.albums_in(FolderKey::of_row(0), 10).unwrap();
        let homogenic = listed.iter().find(|c| c.album.name == "Homogenic").unwrap();
        assert_eq!(homogenic.secs, None, "one song's length unknown: the album's is");
        assert_eq!(lib.album_facts(&homogenic.album.id).unwrap().unwrap().3, None);
        let orb = listed.iter().find(|c| c.album.name == "Adventures Beyond the Ultraworld").unwrap();
        assert_eq!(orb.secs, Some(200.0), "another album's is its own");
    }

    #[test]
    fn a_crates_ids_are_named_as_the_library_has_them_and_one_it_lacks_left_out() {
        // 0.13, decision 0088: an artist's name, an album's and a track's title.
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let homogenic: String = lib.writer_for_tests().query_row("SELECT id FROM albums WHERE name = 'Homogenic'", [], |r| r.get(0)).unwrap();
        let (bjork, hunter) = (ids::artist(artist_number_in_tests("Björk")), cratarr_rules::ids::song(1));
        let asked = [bjork.clone(), homogenic.clone(), hunter.clone(), "tr-999".to_string(), "ar-nobody".to_string(), "al-none".to_string(), "Björk".to_string()];
        let names = lib.names_of(&asked).unwrap();
        assert_eq!(names.len(), 3, "{names:?}");
        assert_eq!((names[&bjork].as_str(), names[&homogenic].as_str(), names[&hunter].as_str()), ("Björk", "Homogenic", "Hunter"));
    }

    #[test]
    fn a_songs_album_is_found_by_the_songs_id() {
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let all: HashMap<String, String> = {
            let db = lib.writer_for_tests();
            let mut st = db.prepare("SELECT id, album_id FROM songs").unwrap();
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
        };
        assert_eq!(all.values().collect::<std::collections::HashSet<_>>().len(), 2);
        let asked: Vec<String> = all.keys().cloned().chain(["tr-none".to_string()]).collect();
        assert_eq!(lib.albums_of(&asked).unwrap(), all, "each song with its album; one not in the library left out");
    }

    #[test]
    fn gains_come_from_the_analysis_once_there_else_from_the_files_tags() {
        let tagged = row(1, "A/X/01 t.flac", &[("replaygain_track_gain", "-6.53 dB"), ("replaygain_track_peak", "0.988123"), ("replaygain_album_gain", "-7 dB")]);
        assert_eq!(gains(&tagged), Gains { track_gain: Some(-6.53), track_peak: Some(0.988123), album_gain: Some(-7.0), album_peak: None });
        // Opus counts from -23 LUFS in 1/256 dB: 5 dB more for ReplayGain's -18.
        let opus = row(2, "A/X/02 t.opus", &[("r128_track_gain", "-512")]);
        assert_eq!(gains(&opus).track_gain, Some(3.0));
        let mut analysed = tagged.clone();
        analysed.analysis = Some(cratarr_catalogue::catalogue_ext::served::RowAnalysis { track_gain_db: -4.0, track_peak: 0.5, bpm: Some(127.6), album: None });
        let g = gains(&analysed);
        assert_eq!((g.track_gain, g.track_peak, g.album_gain), (Some(-4.0), Some(0.5), Some(-7.0)), "the album's waits for all its tracks");
        analysed.analysis.as_mut().unwrap().album = Some((-5.0, 0.9));
        assert_eq!((gains(&analysed).album_gain, gains(&analysed).album_peak), (Some(-5.0), Some(0.8999999761581421)));
        // Tempo: the file's own tag first, then the analysis'.
        assert_eq!(bpm_of(&analysed), Some(128));
        let mut tagged_bpm = analysed.clone();
        tagged_bpm.tags.push(("bpm".into(), "90".into()));
        assert_eq!(bpm_of(&tagged_bpm), Some(90));
    }

    #[test]
    fn a_song_carries_its_replay_gain() {
        let lib = Library::open(None).unwrap();
        let mut r = row(1, "A/X (2001)/01 t.flac", &[("title", "t"), ("artist", "A"), ("album", "X"), ("replaygain_track_gain", "-6.5 dB")]);
        r.analysis = Some(cratarr_catalogue::catalogue_ext::served::RowAnalysis { track_gain_db: -4.25, track_peak: 0.75, bpm: Some(120.0), album: Some((-5.0, 0.9)) });
        crate::serve::served_library::refresh(&lib, &[FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![r] }], &FolderRules::default()).unwrap();
        let id = cratarr_rules::ids::song(1);
        let song = lib.songs_by_id(&[id]).unwrap().pop().unwrap();
        let rg = song.replay_gain.unwrap();
        assert_eq!((rg.track_gain, rg.track_peak, rg.album_gain), (Some(-4.25), Some(0.75), Some(-5.0)));
        assert_eq!(song.bpm, Some(120));
        let json = serde_json::to_value(lib.songs_by_id(&[cratarr_rules::ids::song(1)]).unwrap().pop().unwrap()).unwrap();
        assert_eq!(json["replayGain"]["trackGain"], -4.25);
    }

    #[test]
    fn a_folder_is_one_album_even_when_its_tags_disagree() {
        let lib = Library::open(None).unwrap();
        let t = |n: i64, date: &str| row(n, &format!("A/X (2013)/0{n} t.flac"), &[("title", "t"), ("artist", "A"), ("album", "X"), ("date", date)]);
        let folders = vec![FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: vec![t(1, "2013"), t(2, "2013"), t(3, "2015")] }];
        crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap();
        assert_eq!(lib.counts().unwrap().1, 1);
        let year: i64 = lib.writer_for_tests().query_row("SELECT year FROM albums", [], |r| r.get(0)).unwrap();
        // Changed by design (T-COU-12, COU.3): a record fact is its files' by majority, a tie to the first in track order; was the
        // latest date of any file, 2015.
        assert_eq!(year, 2013, "the year most of its files name");
    }

    #[test]
    fn a_song_has_all_its_genres_and_is_found_by_each() {
        let lib = Library::open(None).unwrap();
        assert!(crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap());
        let found = lib.songs_by_genre("Art Pop", 10, 0, None).unwrap();
        assert_eq!(found.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Hunter", "Jóga"], "found by its second genre too");
        assert_eq!(found[0].genres.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Electronic", "Art Pop"]);
        assert_eq!(found[0].genre.as_deref(), Some("Electronic"), "the one-genre field keeps the first");
        assert_eq!(lib.songs_by_genre("art pop", 10, 0, None).unwrap().len(), 2, "regardless of capitals");
        assert_eq!(lib.random_songs(10, Some("Art Pop"), (None, None), None).unwrap().len(), 2);
        assert!(lib.songs_by_genre("Art", 10, 0, None).unwrap().is_empty(), "a whole genre, not a part of one");
        assert_eq!(lib.songs_by_rel(FolderKey::of_row(0)).unwrap()["Björk/Homogenic (1997)/01 Hunter.flac"].genres, ["Electronic", "Art Pop"]);
    }

    #[test]
    fn a_genre_is_found_by_its_aliases_in_search() {
        // 0.12: one matcher, genre aliases (the rules crate's hand-kept list).
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        lib.writer_for_tests().execute("INSERT INTO genres (name, song_count, album_count) VALUES ('Drum and Bass', 4, 1), ('Dub', 9, 2), ('R&B', 2, 1)", []).unwrap();
        let words = |q: &str| cratarr_domain::search::words(q);
        let f = lib.find(&words("dnb"), 10).unwrap();
        assert_eq!((f.genres, f.totals.genres), (vec![("Drum and Bass".to_string(), 4)], 1), "by its alias, Dub not by its letters");
        assert_eq!(lib.find(&words("rnb"), 10).unwrap().genres, [("R&B".to_string(), 2)]);
        assert!(lib.find(&words("jungle"), 10).unwrap().genres.is_empty());
    }

    #[test]
    fn built_again_only_when_the_files_change() {
        let lib = Library::open(None).unwrap();
        let mut folders = sample();
        assert!(crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap());
        assert!(!crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap());
        folders[0].rows[0].mtime = 2;
        assert!(crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap());
    }

    #[test]
    fn a_search_for_more_than_the_index_is_widened_to_finds_them_all() {
        // Show all's fifth page of 50 asks for 250: past `WIDEST`, where the release build's panic stopped the server.
        let lib = Library::open(None).unwrap();
        let cloud = |n: i64| row(n, &format!("The Orb/Adventures (1991)/{n:03} Cloud.flac"), &[("title", &format!("Cloud {n}")), ("artist", "The Orb"), ("album", "Adventures"), ("tracknumber", &n.to_string())]);
        crate::serve::served_library::refresh(&lib, &[FolderRows { folder: FolderKey::of_row(0), root: "/music".into(), rows: (1..=260).map(cloud).collect() }], &FolderRules::default()).unwrap();
        let f = lib.find(&cratarr_domain::search::words("cloud"), 250).unwrap();
        assert_eq!((f.tracks.len(), f.totals.tracks), (250, 260));
    }

    #[test]
    fn search_finds_words_and_their_beginnings_without_accents() {
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap();
        let db = lib.writer_for_tests();
        let found = |table: &str, q: &str| -> i64 {
            let q = fts_query(q).unwrap();
            db.query_row(&format!("SELECT count(*) FROM {table} WHERE {table} MATCH ?1"), [q], |r| r.get(0)).unwrap()
        };
        assert_eq!(found("songs_fts", "joga"), 1, "diacritics are ignored");
        assert_eq!(found("songs_fts", "fluff"), 1, "a word's beginning finds it");
        assert_eq!(found("albums_fts", "bjork homo"), 1);
        assert_eq!(found("artists_fts", "orb"), 1);
        assert_eq!(fts_query("\" *"), None, "nothing left to search for");
        drop(db);
        // Each kind counted in all, beyond the one shown: an album by its own name or by a track's title, an artist by
        // their name or an album's.
        let words = |q: &str| cratarr_domain::search::words(q);
        let f = lib.find(&words("bjork"), 1).unwrap();
        assert_eq!((f.tracks.len(), f.totals.tracks, f.totals.albums, f.totals.artists), (1, 2, 1, 1));
        assert_eq!(lib.find(&words("hunter"), 1).unwrap().totals.albums, 1, "by a track's title");
        assert_eq!(lib.find(&words("homogenic"), 1).unwrap().totals.artists, 1, "by an album's name");
        assert_eq!(lib.find(&words("art"), 1).unwrap().totals.genres, 1);
        // Several albums' tracks: the albums in the order asked for, each one's in its own; one asked twice once.
        let albums = lib.album_list(&cratarr_index::serve::read::AlbumOrder::ByName, 10, 0, None).unwrap();
        let id_of = |album: &str| albums.iter().find(|a| a.name == album).unwrap().id.clone();
        let (homogenic, orb) = (id_of("Homogenic"), id_of("Adventures Beyond the Ultraworld"));
        let songs = lib.songs_of_albums(&[orb.clone(), homogenic.clone(), "nothing".into(), orb]).unwrap();
        assert_eq!(songs.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Little Fluffy Clouds", "Hunter", "Jóga"]);
        assert_eq!(fts_query("a OR b").as_deref(), Some("(\"a\" OR \"a\"*) AND (\"OR\" OR \"OR\"*) AND (\"b\" OR \"b\"*)"), "quoted: a word, not an operator");
    }

    #[test]
    fn the_trigram_tables_keep_in_step_with_the_names() {
        let rules = FolderRules::default();
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::testing::build(&lib, &sample(), &rules).unwrap();
        tri_in_step(&lib);
        assert_eq!(tri_found(&lib, "songs_tri_fts", "littlefluffyclouds"), 1);
        assert_eq!(tri_found(&lib, "albums_tri_fts", "adventuresbeyondtheultraworld"), 1);
        assert_eq!(tri_found(&lib, "artists_tri_fts", "theorb"), 1);
        // A title and an artist changed: the new letters in, the old out.
        let changed = with(sample(), |rows| {
            tag(&mut rows[2], "title", "Perpetual Dawn");
            tag(&mut rows[2], "artist", "Orbital");
        });
        crate::serve::served_library::testing::credit_in_tests(&lib, &changed, &rules);
        lib.update_rows(&with_records(&changed, &rules), &rules, &Covers::new()).unwrap();
        tri_in_step(&lib);
        assert_eq!((tri_found(&lib, "songs_tri_fts", "littlefluffyclouds"), tri_found(&lib, "songs_tri_fts", "perpetualdawn")), (0, 1));
        assert_eq!((tri_found(&lib, "artists_tri_fts", "theorb"), tri_found(&lib, "artists_tri_fts", "orbital")), (0, 1));
        assert_eq!(tri_found(&lib, "albums_tri_fts", "adventuresbeyondtheultraworld"), 1, "built again, once");
        // The file gone: its song, album and artist out.
        let gone = with(changed, |rows| {
            rows.remove(2);
        });
        lib.update_rows(&with_records(&gone, &rules), &rules, &Covers::new()).unwrap();
        tri_in_step(&lib);
        assert_eq!(tri_found(&lib, "songs_tri_fts", "perpetualdawn"), 0);
        assert_eq!(tri_found(&lib, "albums_tri_fts", "adventuresbeyondtheultraworld"), 0);
        assert_eq!(tri_found(&lib, "artists_tri_fts", "orbital"), 0);
        assert_eq!(tri_found(&lib, "artists_tri_fts", "bjork"), 1);
        // Built whole again: nothing left over.
        crate::serve::served_library::testing::build(&lib, &sample(), &rules).unwrap();
        tri_in_step(&lib);
        assert_eq!((tri_found(&lib, "songs_tri_fts", "littlefluffyclouds"), tri_found(&lib, "songs_tri_fts", "perpetualdawn")), (1, 0));
    }

    #[test]
    fn a_library_from_before_the_trigram_tables_gets_them_on_open() {
        let dir = std::env::temp_dir().join(format!("cratarr-trigram-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.sqlite");
        let _ = std::fs::remove_file(&file);
        {
            let lib = Library::open(Some(file.as_path())).unwrap();
            assert!(crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap());
            lib.writer_for_tests().execute_batch("DROP TABLE songs_tri_fts; DROP TABLE albums_tri_fts; DROP TABLE artists_tri_fts;").unwrap();
        }
        let lib = Library::open(Some(file.as_path())).unwrap();
        assert!(!crate::serve::served_library::refresh(&lib, &sample(), &FolderRules::default()).unwrap(), "filled where it stood, not built again");
        tri_in_step(&lib);
        assert_eq!(tri_found(&lib, "songs_tri_fts", "littlefluffyclouds"), 1);
        assert_eq!(tri_found(&lib, "albums_tri_fts", "homogenic"), 1);
        assert_eq!(tri_found(&lib, "artists_tri_fts", "bjork"), 1);
        drop(lib);
        // Opened again: made once, left as they are.
        let lib = Library::open(Some(file.as_path())).unwrap();
        assert_eq!(tri_found(&lib, "artists_tri_fts", "bjork"), 1);
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_finds_names_however_spelled_or_spaced() {
        let t = |n: i64, artist: &str, album: &str, title: &str| {
            row(n, &format!("{artist}/{album}/{n:02} {title}.flac"), &[("title", title), ("artist", artist), ("albumartist", artist), ("album", album), ("tracknumber", "1")])
        };
        let folders = vec![FolderRows {
            folder: FolderKey::of_row(0),
            root: "/music".into(),
            rows: vec![
                t(1, "Hip Hop Orchestra", "Big Band Nights", "Opening"),
                t(2, "Trip Hop Express", "Downtempo Sessions", "Night Train"),
                t(3, "Radiohead", "OK Computer", "Airbag"),
                t(4, "Night Owls", "Lo-Fi Beats", "Rainy Window"),
            ],
        }];
        let lib = Library::open(None).unwrap();
        crate::serve::served_library::refresh(&lib, &folders, &FolderRules::default()).unwrap();
        let words = |q: &str| cratarr_domain::search::words(q);
        let artists = |q: &str| lib.find(&words(q), 10).unwrap().artists.into_iter().map(|(a, _)| a.name).collect::<Vec<_>>();
        let albums = |q: &str| lib.find(&words(q), 10).unwrap().albums.into_iter().map(|(a, h)| (a.name, h.on)).collect::<Vec<_>>();
        // Separators don't count: the words run together find the name (no FTS term holds "hiphop").
        assert_eq!(artists("hiphop"), ["Hip Hop Orchestra"]);
        assert_eq!(lib.find(&words("hiphop"), 10).unwrap().totals.artists, 1);
        // Trip Hop Express is a candidate (it shares hip hop's trigrams) the matcher keeps out: below its floor.
        let tq = cratarr_domain::search::trigram_query(&words("hiphop")).unwrap();
        let candidates: Vec<String> = lib
            .writer_for_tests()
            .prepare("SELECT a.name FROM artists_tri_fts f JOIN artists a ON a.n = f.rowid WHERE artists_tri_fts MATCH ?1")
            .unwrap()
            .query_map([&tq], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(candidates.iter().any(|c| c == "Trip Hop Express"), "{candidates:?}");
        assert_eq!(cratarr_rules::matcher::score("hiphop", "Trip Hop Express"), None);
        // A typo: the FTS's typo terms find it already, once; a wrong first letter only the trigrams.
        assert_eq!(artists("radiohed"), ["Radiohead"]);
        assert_eq!(artists("xadiohead"), ["Radiohead"]);
        // Spaced or run together, the album by its name.
        assert_eq!(albums("lo fi"), [("Lo-Fi Beats".to_string(), "name")]);
        assert_eq!(albums("lofi"), [("Lo-Fi Beats".to_string(), "name")]);
        let f = lib.find(&words("lofi"), 10).unwrap();
        assert_eq!((f.totals.albums, f.totals.artists, f.totals.tracks), (1, 0, 0));
        // A track by its title, run together.
        let f = lib.find(&words("rainywindow"), 10).unwrap();
        assert_eq!((f.tracks.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), f.totals.tracks), (vec!["Rainy Window"], 1));
        // Under three letters the trigram tables are not asked: what the FTS finds only.
        assert!(lib.find(&words("lf"), 10).unwrap().albums.is_empty());
    }
}
