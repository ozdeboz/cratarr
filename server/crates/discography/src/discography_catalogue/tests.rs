//! The tests of discography's methods on the catalogue, moved with them.

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod credits_testing {
    use super::super::*;
    use cratarr_domain::credits::Said;
    use cratarr_store::catalogue::credits::testing::library;
    use crate::discography_catalogue::CatalogueCredits;

    pub fn said(cat: &Catalogue, record: i64) -> Vec<Said> {
        cat.credits_read(record, &library).unwrap().said
    }
}

#[cfg(test)]
mod credits_tests {
    use super::super::*;
    use cratarr_domain::credits::{On, Said};
    use super::credits_testing::said;
    use cratarr_store::catalogue::credits::testing::IN;
    use cratarr_store::catalogue::credits::testing::OWN_A;
    use cratarr_store::catalogue::credits::testing::record;
    use cratarr_store::catalogue::credits::testing::MUSIC;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueTracks};

    fn mixers(s: &[Said]) -> Vec<(String, String)> {
        s.iter().filter(|x| x.word == "mixer").map(|x| (x.source.clone(), x.name.clone())).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }

    /// CRED.4 (the app's half), T-CRED-3: the files' credits are the deciding copy's, track by track. (c) alice's own copy says
    /// PRODUCER "G. Arzel": it changes nothing anyone sees, MUSIC's copy decides; (d) a copy in IN says MIXER "Tom Lerat" while
    /// MUSIC's says "Gwen Arzel": MUSIC's while it is present, IN's once it is gone. Never an own copy's role tags deciding for others;
    /// never the files' credits read from whichever copy was read last. Red first: no reader reads a role tag.
    #[test]
    fn the_deciding_copys_files_are_the_files_credits() {
        let cat = Catalogue::open(None).unwrap();
        let record = record(
            &cat,
            3,
            &[(OWN_A, vec![("producer", "G. Arzel"), ("mixer", "Gwen Arzel")]), (IN, vec![("mixer", "Tom Lerat")]), (MUSIC, vec![("mixer", "Gwen Arzel"), ("composer", "Yann Tiersen")])],
        );
        let s = said(&cat, record);
        assert_eq!(mixers(&s), [("files@0".to_string(), "Gwen Arzel".to_string())], "(d) MUSIC's copy decides while present");
        assert!(!s.iter().any(|x| x.name == "G. Arzel"), "(c) an own copy speaks for no one while a main copy names the record");
        assert!(s.iter().filter(|x| x.word == "composer").all(|x| matches!(&x.on, On::Tracks(t) if t.len() == 1)), "track by track");
        cat.db().execute("UPDATE files SET gone_at = 5 WHERE folder = ?1", [MUSIC]).unwrap();
        assert_eq!(mixers(&said(&cat, record)), [("files@1".to_string(), "Tom Lerat".to_string())], "(d) IN's copy decides once MUSIC's is gone");
    }

    /// CRED.19 (the owner, 2026-12-11, by question): a role tag listing people with a bare "/" (ID3v2.3's list, "John Lennon/Paul
    /// McCartney") names each, as Jellyfin and Navidrome read every name tag: composer, lyricist, writer and remixer. The other role
    /// tags as before.
    #[test]
    fn a_role_tags_bare_slash_list_names_each_person() {
        let cat = Catalogue::open(None).unwrap();
        let tags = vec![("composer", "John Lennon/Paul McCartney"), ("remixer", "Ame/Dixon"), ("arranger", "George Martin/Geoff Emerick")];
        let record = record(&cat, 1, &[(MUSIC, tags)]);
        let s = said(&cat, record);
        let names = |w: &str| s.iter().filter(|x| x.word == w).map(|x| x.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names("composer"), ["John Lennon", "Paul McCartney"]);
        assert_eq!(names("remixer"), ["Ame", "Dixon"]);
        assert_eq!(names("arranger"), ["George Martin/Geoff Emerick"], "another role tag as before");
    }

    /// CRED.17's re-read, T-CRED-26: reader 10 marks every read file due a re-read apart from its state (no column a change log reads),
    /// and a file whose tags read the same owes nothing: no `record` row, no `index_log` row; it is due no more. A file that gained a
    /// role tag owes its record once. Red first: a reader's bump set every file PENDING (an `index_log` column), and each batch deleted
    /// and re-inserted its tag rows whatever changed.
    #[test]
    fn a_reread_owes_nothing_for_an_unchanged_file() {
        use cratarr_catalogue::tags::fixtures;
        use lofty::prelude::AudioFile;
        let d = fixtures::dir("cred-reread");
        let album = d.join("Yann Tiersen - ALL");
        std::fs::create_dir_all(&album).unwrap();
        for name in ["one", "two"] {
            let f = fixtures::flac(&album, name);
            let mut file = lofty::flac::FlacFile::read_from(&mut std::fs::File::open(&f).unwrap(), lofty::config::ParseOptions::new()).unwrap();
            let mut vc = file.remove_vorbis_comments().unwrap_or_default();
            for (k, v) in [("ARTIST", "Yann Tiersen"), ("ALBUM", "ALL"), ("TITLE", name), ("COMPOSER", "Yann Tiersen")] {
                vc.push(k.into(), v.into());
            }
            file.set_vorbis_comments(vc);
            file.save_to_path(&f, lofty::config::WriteOptions::default()).unwrap();
        }
        let cat = crate::discography_catalogue::testing::open_with_owed(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        while cat.read_tags_batch(100).unwrap() > 0 {}
        cat.file().write_blocking(|cat_tx| cat.identify(cat_tx)).unwrap();
        {
            // Its tracks a record's, as a build leaves them.
            let db = cat.db();
            db.execute("INSERT INTO records (born, title, artist) VALUES (1, 'ALL', 'Yann Tiersen')", []).unwrap();
            let record = db.last_insert_rowid();
            db.execute("UPDATE tracks SET record = ?1", [record]).unwrap();
        }
        let count = |sql: &str| -> i64 { cat.db().query_row(sql, [], |r| r.get(0)).unwrap() };
        // As reader 10's bump marks them: every read file due again.
        cat.db().execute("INSERT OR IGNORE INTO tags_due (folder, rel) SELECT folder, rel FROM files WHERE state = 1", []).unwrap();
        cat.db().execute("DELETE FROM record_owed", []).unwrap();
        let (logged, due) = (count("SELECT count(*) FROM index_log"), count("SELECT count(*) FROM tags_due"));
        assert_eq!(due, 2, "both files due");
        let index_before = count("SELECT COALESCE(max(rev), 0) FROM index_log");
        assert_eq!(cat.read_tags_batch(100).unwrap(), 2, "both read again");
        assert_eq!(count("SELECT count(*) FROM tags_due"), 0, "due no more");
        assert_eq!(count("SELECT count(*) FROM record_owed"), 0, "an unchanged file owes its record nothing");
        assert_eq!((count("SELECT count(*) FROM index_log"), count("SELECT COALESCE(max(rev), 0) FROM index_log")), (logged, index_before), "nor the library's log");
        // One file gains a role tag: owed once.
        let f = album.join("one.flac");
        let mut file = lofty::flac::FlacFile::read_from(&mut std::fs::File::open(&f).unwrap(), lofty::config::ParseOptions::new()).unwrap();
        let mut vc = file.remove_vorbis_comments().unwrap_or_default();
        vc.push("PRODUCER".into(), "Gwen Arzel".into());
        file.set_vorbis_comments(vc);
        file.save_to_path(&f, lofty::config::WriteOptions::default()).unwrap();
        cat.db().execute("INSERT OR IGNORE INTO tags_due (folder, rel) SELECT folder, rel FROM files WHERE state = 1", []).unwrap();
        cat.read_tags_batch(100).unwrap();
        assert_eq!(count("SELECT count(*) FROM record_owed"), 1, "a file that gained a role tag owes its record once");
        std::fs::remove_dir_all(&d).ok();
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod labels_testing {
    use super::super::*;
    use crate::discography_catalogue::CatalogueLabels;

    /// A label as a view names it (LBL.5): (name, number, namesakes).
    pub fn numbered(cat: &Catalogue, label: i64) -> (String, Option<i64>, bool) {
        let n = cat.label_named(label).unwrap().unwrap_or_else(|| panic!("la-{label} known"));
        (n.name, n.number, n.namesakes)
    }
}

#[cfg(test)]
mod labels_tests {
    use super::super::*;
    use super::labels_testing::numbered;
    use crate::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueLabels, CatalogueReferences, CatalogueRecordRows, CatalogueForgetting};
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// CR3, for labels as for records and artists: in a catalogue made anew, `la-12` named anywhere must not quietly name
    /// another label.
    #[test]
    fn a_lost_catalogue_lifts_labels_too() {
        let cat = Catalogue::open(None).unwrap();
        assert_eq!(ids::highest_named(r#"{"label":"la-3000005","of":"al-12"}"#), 3_000_005, "a label's id is read where it is named");
        assert_eq!(ids::highest_named("ola-99 la-7x"), 0, "a word that only ends in it, or runs on, names nothing");
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 3_000_005)).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "New")).unwrap(), 3_000_006);
        assert_eq!(cat.top_id().unwrap(), 3_000_006, "what the user data remembers next");
        let fresh = Catalogue::open(None).unwrap();
        assert_eq!(fresh.file().write_blocking(|cat_tx| fresh.label_for(cat_tx, "New")).unwrap(), 1);
        assert_eq!(fresh.top_id().unwrap(), 1, "a label counts though nothing else was given");
    }

    /// F11.2 (the owner's word: an outside album never shows beside a record the house has), a label's page: Discogs' row of "Night
    /// Walks" by Kite Theory, which the house has untagged (credited to them, tied to no label), is that record's row, had; opened
    /// (`keep_listing(None, …)`, as `labels::open_record` keeps it) it is that record, its master added. A name two had records share
    /// (X8): the row stays a row of its own, and opened is a record of its own.
    #[test]
    fn a_labels_row_joins_the_record_the_house_has() {
        let cat = Catalogue::open(None).unwrap();
        let label = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let had_named = |title: &str| {
            let record = cat.record_for_tests(title, 2);
            cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [record]).unwrap();
            cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![record, artist]).unwrap();
            record
        };
        let had = had_named("Night Walks");
        let orbital = [had_named("Orbital"), had_named("Orbital")];
        let row = |title: &str, master: &str| labels::LabelListed {
            reference: Ref::new("discogs", "master", master),
            title: title.into(),
            artist: "Kite Theory".into(),
            year: Some(2020),
            catno: "LTR-040".into(),
            kind: Some("ep".into()),
            cover: None,
            also: Vec::new(),
        };
        let rows = [row("Night Walks", "3001"), row("Orbital", "3002")];
        cat.file().write_blocking(|cat_tx| cat.keep_label_rows(cat_tx, label, "discogs", &rows, None, true, 1)).unwrap();
        let kept = cat.label_kept(label).unwrap().expect("a label");
        let named: Vec<(&str, Option<i64>)> = kept.rows.iter().map(|(l, r)| (l.title.as_str(), *r)).collect();
        assert_eq!(named, [("Night Walks", Some(had)), ("Orbital", None)], "the row of the record the house has is its; a name two share stays its own");
        assert_eq!(kept.records.get(&had).and_then(|q| q.holder), Some(had), "had");
        let opened = |l: &labels::LabelListed| {
            let listing = records::Listing { title: l.title.clone(), artist: l.artist.clone(), kind: l.kind.clone(), refs: vec![l.reference.clone()], ..records::Listing::default() };
            cat.record(cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, None, &[listing], "link")).unwrap()[0]).unwrap().unwrap().id
        };
        assert_eq!(opened(&rows[0]), had, "opened: the record the house has");
        assert!(cat.references_of(&ids::record(had)).unwrap().iter().any(|(r, row)| r.value == "3001" && row.how == "link"), "its master added");
        let own = opened(&rows[1]);
        assert!(!orbital.contains(&own), "a name two had records share: a record of its own");
    }

    /// SCENARIOS-DC3 LBL.9 (H8, T-DC3-33), the store's half: a label kept by nothing is forgotten a day after its last keeper went, as
    /// RT01 forgets an unkept artist. `la-308` "Warp Films", made at t by an open (a reference, no record, no heart): kept at t + 12 h,
    /// forgotten at t + 1 day: a tombstone, its references dropped, its number kept reserved. `la-304` Leaving Records, tied to a
    /// record: kept while tied; its tie gone at t2, it is kept a day more, then forgotten. `la-305` with a heart and `la-302` named by a
    /// crate condition (`protected`, the user data's, gathered by the caller) stay. The references a label holds keep nothing. A later
    /// open of `la-308`'s reference makes a new label: a new id, the next number. Never a label forgotten while a record is tied to it
    /// or the user data names it; a number given twice; a forgotten id reused. Red first: labels are never forgotten.
    #[test]
    fn a_label_kept_by_nothing_is_forgotten() {
        let cat = Catalogue::open(None).unwrap();
        let t = now();
        let films_ref = Ref::new("discogs", "label", "500");
        let films = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &films_ref, "Warp Films", true)).unwrap();
        let leaving = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &Ref::new("discogs", "label", "4"), "Leaving Records", true)).unwrap();
        let hearted = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &Ref::new("musicbrainz", "label", "00000000-0000-4000-8000-000000000305"), "Macadam Mambo", true)).unwrap();
        let named = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Ninja Tune")).unwrap();
        let record = cat.record_for_tests("Two Labels", 0);
        cat.file().write_blocking(|cat_tx| cat.tie_label(cat_tx, record, leaving, "LR-1")).unwrap();
        let protected: BTreeSet<i64> = [hearted, named].into();
        assert!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_labels(cat_tx, t + 12 * 3_600, &protected)).unwrap().is_empty(), "nothing a day old yet");
        let gone = cat.file().write_blocking(|cat_tx| cat.forget_quiet_labels(cat_tx, t + 86_400 + 1, &protected)).unwrap();
        assert_eq!(gone, [films], "la-308: kept by nothing, a day on");
        assert_eq!(cat.forgotten_at(&ids::label(films)).unwrap(), Some(t + 86_400 + 1), "its tombstone");
        assert!(cat.label(films).unwrap().is_none(), "no longer known");
        assert!(cat.references_of(&ids::label(films)).unwrap().is_empty(), "its references dropped");
        for kept in [leaving, hearted, named] {
            assert!(cat.label(kept).unwrap().is_some(), "la-{kept}: kept by a tie or by what the user data names");
        }
        // `la-304`'s tie goes at t2 (any writer: the record pass, a record forgotten): a day's grace from then.
        cat.db().execute("DELETE FROM record_labels WHERE record = ?1", [record]).unwrap();
        let t2 = now();
        assert!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_labels(cat_tx, t2 + 12 * 3_600, &protected)).unwrap().is_empty(), "a day's grace from its last tie");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_labels(cat_tx, t2 + 86_400 + 1, &protected)).unwrap(), [leaving], "then forgotten");
        assert!(cat.label(hearted).unwrap().is_some() && cat.label(named).unwrap().is_some(), "protected stay");
        // A later open of `la-308`'s reference: a new label, a new id, the next number.
        let again = cat.file().write_blocking(|cat_tx| cat.open_label(cat_tx, &films_ref, "Warp Films", true)).unwrap();
        assert!(again > films, "a forgotten id never given again");
        assert_eq!(numbered(&cat, again), ("Warp Films".to_string(), Some(2), false), "its number kept reserved: the next");
    }
}

#[cfg(test)]
mod lists_tests {
    use super::super::*;
            use cratarr_domain::facts::Reference;
    use crate::discography_catalogue::{CatalogueTracklists, CatalogueRecordRows};

    /// VR5 (the store's half): a pick names its reference, never a source alone; Reset chooses none, nothing worked out in its
    /// place. Red first: `counting` a source name.
    #[test]
    fn a_pick_names_its_reference() {
        let cat = Catalogue::open(None).unwrap();
        let r = cat.record_for_tests("Answered", 0);
        let d7 = Reference::new("discogs", "release", "D7");
        assert!(cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, r, Some(&d7))).unwrap());
        assert_eq!(cat.picked(r).unwrap(), Some(d7.clone()));
        let row = cat.record(r).unwrap().unwrap();
        assert_eq!((row.counting.as_deref(), row.counted_by_hand), (Some("discogs"), true));
        assert!(!cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, r, Some(&d7))).unwrap(), "the same pick again changes nothing");
        assert!(cat.file().write_blocking(|cat_tx| cat.pick_list(cat_tx, r, None)).unwrap());
        assert_eq!(cat.picked(r).unwrap(), None);
        let row = cat.record(r).unwrap().unwrap();
        assert_eq!((row.counting, row.counted_by_hand), (None, false), "Reset: none, and nothing worked out");
    }
}

/// Test helpers, for this module's tests and those moved up to the crates above (SPLIT-PLAN 3.2).
#[cfg(any(test, feature = "test-utils"))]
pub mod catalogue_testing {
    use super::super::*;

    /// Every artist with no number given theirs, numbered (`artists::number_all`), for the tests here and the crates' above.
    pub fn number_all(db: &rusqlite::Connection) -> anyhow::Result<usize> {
        cratarr_store::catalogue::artists::number_all(db)
    }
    use anyhow::Result;
    use rusqlite::params;
    use std::sync::Arc;
    use std::path::PathBuf;
    use cratarr_domain::facts::{RefTrack, Reference};
    use cratarr_rules::holding::Library;
    use cratarr_store::catalogue::Catalogue;
    use cratarr_domain::ids::served as ids;
    use cratarr_store::catalogue::testing::IN;
    use cratarr_catalogue::catalogue_ext::CatalogueFolders;
    use crate::discography_catalogue::{CatalogueReferences, CatalogueTracklists, CatalogueHoldings};

    /// A catalogue opened with every owner's steps as the top lists them (`open_steps::testing::for_tests`), its `folders` set
    /// in use, and the records following its tracks (discography's `Follow`), as the top attaches them.
    pub fn open_with_owed(file: Option<&std::path::Path>, folders: Vec<PathBuf>) -> Result<Catalogue> {
        let cat = Catalogue::open_as_is_with(file, &super::super::open_steps::testing::for_tests())?;
        cat.file().write_blocking(|cat_tx| cat.set_folders(cat_tx, folders))?;
        records_follow(&cat);
        Ok(cat)
    }

    /// The records following `cat`'s tracks (discography's `Follow`), as the top attaches them: a track's retiring or coming
    /// back retires or brings back its record.
    pub fn records_follow(cat: &Catalogue) {
        cat.file().write_blocking(|cat_tx| cat.attach_follow(cat_tx, Arc::new(crate::records::Follow))).unwrap();
    }

    /// A list kept under its reference, the reference held with `how` (none: the list alone).
    pub fn judging_keep(cat: &Catalogue, record: i64, r: &Reference, how: Option<&str>, tracks: &[RefTrack]) {
        if let Some(how) = how {
            cat.db()
                .execute(
                    "INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                    params![ids::record(record), r.source, r.kind, r.value, how],
                )
                .unwrap();
        }
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, record, r, tracks, 1)).unwrap();
    }

    pub fn judging_library(folder: i64) -> Library {
        match folder {
            IN => Library::Incoming { fetcher: cratarr_rules::holding::Fetcher::Lidarr, uploader: None },
            _ => Library::Main,
        }
    }

    pub fn of(cat: &Catalogue, record: i64) -> holding::Copies {
        cat.copies_of(&[record], &judging_library).unwrap().remove(&record).unwrap_or_default()
    }

    /// A record not had, of `title` by "A" (as `album` names its albums), holding `refs`.
    pub fn not_had(cat: &Catalogue, title: &str, refs: &[(&str, &str)]) -> i64 {
        cat.db().execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, 'A')", [title]).unwrap();
        let record = cat.db().last_insert_rowid();
        for (kind, value) in refs {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &cratarr_domain::ids::served::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", kind, value), "link")).unwrap());
        }
        record
    }

    /// A list kept under a reference held `how` (the request's group: "asked").
    pub fn keep(cat: &Catalogue, record: i64, value: &str, tracks: &[RefTrack]) {
        let r = Reference::new("musicbrainz", "release", value);
        cat.db()
            .execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, ?2, ?3, ?4, 1, 'asked')", params![ids::record(record), r.source, r.kind, r.value])
            .unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, record, &r, tracks, 1)).unwrap();
    }
}

#[cfg(test)]
mod catalogue_tests {
    use super::super::*;
    use super::catalogue_testing::not_had;
    use cratarr_store::catalogue::testing::tracks;
    use cratarr_store::catalogue::testing::GONE_KEEP_SECS;
    use cratarr_catalogue::catalogue::testing::identified;
    use crate::discography_catalogue::{CataloguePlacing, CatalogueRecordRows};

    /// The owner's Prism (2026-12-06): Soulseek placed it in Incoming (folder 1, `expect_record`), its 11 files listed there and not yet
    /// read (state 0, no track). Its read says its placing, with the files under its folder; files beside its folder, or gone, or a
    /// placing in a main library, count nothing.
    #[test]
    fn a_records_read_says_its_placing_in_incoming_with_the_files_under_its_folder() {
        use cratarr_rules::holding::{Fetcher, Library, Placed};
        let cat = tracks(0);
        let wanted = not_had(&cat, "Fallen Angel", &[]);
        let dir = "Prism/Fallen Angel (1997)";
        cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, cratarr_domain::ids::FolderKey::of_row(1), dir, wanted)).unwrap();
        let at: i64 = cat.db().query_row("SELECT at FROM expected", [], |r| r.get(0)).unwrap();
        let file = |folder: i64, rel: String, gone: Option<i64>| {
            cat.db().execute("INSERT INTO files (folder, rel, size, mtime, gone_at) VALUES (?1, ?2, 1, 1, ?3)", params![folder, rel, gone]).unwrap();
        };
        for n in [1, 2, 3, 4, 6, 7, 9, 10, 11, 12, 13] {
            file(1, format!("{dir}/{n:02} - Track.flac"), None);
        }
        file(1, format!("{dir} (Bonus)/01 - Other.flac"), None);
        file(1, format!("{dir}/14 - Gone.flac"), Some(at));
        file(0, format!("{dir}/01 - Elsewhere.flac"), None);
        let library = |f: i64| if f == 1 { Library::Incoming { fetcher: Fetcher::Soulseek, uploader: None } } else { Library::Main };
        assert_eq!(cat.record_read(wanted, &library).unwrap().unwrap().placed, Some(Placed { at, files: 11 }));
        let main = |_: i64| Library::Main;
        assert_eq!(cat.record_read(wanted, &main).unwrap().unwrap().placed, None, "a placing outside Incoming says nothing");
    }

    /// The same-answers run of 0.19 (2026-12-03): a record retires when its last track does, wherever that track retires (here a
    /// pass's files gone too long), not only where `assign_records` runs: with S4.14's orphans retired a whole build no longer runs
    /// it, and 8 records whose every track retired stayed live (0.18.8 retired them; Discover's was_until). One live track keeps
    /// its record.
    #[test]
    fn a_record_retires_with_its_last_track_wherever_it_retires() {
        let cat = crate::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap();
        let long_ago = now() - GONE_KEEP_SECS - 100;
        cat.db()
            .execute_batch(&format!(
                "INSERT INTO records (id, born, title) VALUES (10, 1, 'All gone'), (11, 1, 'One left');
                 INSERT INTO tracks (id, born, record) VALUES (1, 0, 10), (2, 0, 10), (3, 0, 11), (4, 0, 11);
                 INSERT INTO files (folder, rel, size, mtime, state, track, gone_at) VALUES
                   (0, 'a.flac', 1, 1, 1, 1, {long_ago}), (0, 'b.flac', 1, 1, 1, 2, {long_ago}), (0, 'c.flac', 1, 1, 1, 3, {long_ago});
                 INSERT INTO files (folder, rel, size, mtime, state, track) VALUES (0, 'd.flac', 1, 1, 1, 4);"
            ))
            .unwrap();
        identified(&cat);
        let track_retired = |t: i64| cat.db().query_row("SELECT retired_at IS NOT NULL FROM tracks WHERE id = ?1", [t], |r| r.get::<_, bool>(0)).unwrap();
        assert!(track_retired(1) && track_retired(2) && track_retired(3) && !track_retired(4), "the gone tracks retired, the held one kept");
        let record_retired = |r: i64| cat.db().query_row("SELECT retired_at IS NOT NULL FROM records WHERE id = ?1", [r], |x| x.get::<_, bool>(0)).unwrap();
        assert!(record_retired(10), "its every track retired: the record retires with the last");
        assert!(!record_retired(11), "a track of it still lives: the record lives");
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod records_testing {
    use super::super::*;
    use cratarr_store::catalogue::records::testing::NOW;
    use crate::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueReferences, CatalogueRecordRows, CatalogueForgetting};

    /// "Kite Theory (2)" as Beyond opens them (Z2: not sure, so an artist of their own), holding `id` by `search`, with three
    /// records their list made (credited `listing`).
    pub fn beyond_kite(cat: &Catalogue, id: &str) -> (i64, Vec<i64>) {
        let second = cat.file().write_blocking(|cat_tx| cat.artist_by_reference(cat_tx, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", id), "Kite Theory", "search", false)).unwrap();
        let rows: Vec<records::Listing> = ["Lamplight", "Morning", "Undertow"].iter().map(|t| records::Listing { title: t.to_string(), artist: "Kite Theory".into(), kind: Some("album".into()), ..records::Listing::default() }).collect();
        (second, cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(second)), &rows, "link")).unwrap())
    }

    /// A record not had of `artist`'s, as their list keeps one: an album, titled `title`, holding `refs`.
    pub fn credited(cat: &Catalogue, artist: i64, title: &str, refs: &[(&str, &str, &str)]) -> i64 {
        let l = records::Listing { title: title.into(), artist: "Glass Harbour".into(), kind: Some("album".into()), refs: refs.iter().map(|(s, k, v)| cratarr_catalogue::catalogue::identity::Ref::new(s, k, v)).collect(), ..records::Listing::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0]
    }

    /// The record `record` answers as now, its merges followed.
    pub fn end_of(cat: &Catalogue, record: i64) -> i64 {
        cat.record(record).unwrap().unwrap().id
    }

    /// What the forgetting takes at `NOW`, nothing kept from outside the catalogue.
    pub fn forget(cat: &Catalogue) -> Vec<i64> {
        cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, NOW, &std::collections::BTreeSet::new())).unwrap()
    }

    /// `rows` kept as `artist`'s own list (`keep_listing(Some(artist), …)`): their records, in order.
    pub fn kept_as_theirs(cat: &Catalogue, artist: i64, rows: &[records::Listing]) -> Vec<i64> {
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), rows, "link")).unwrap()
    }

    /// A record not had of `title` by Kite Theory (credited `listing`), holding `refs`.
    pub fn kites(cat: &Catalogue, artist: i64, title: &str, refs: &[(&str, &str, &str)]) -> i64 {
        let record = cat.record_for_tests(title, 0);
        cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [record]).unwrap();
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![record, artist]).unwrap();
        for (s, k, v) in refs {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &cratarr_catalogue::catalogue::identity::Ref::new(s, k, v), "link")).unwrap());
        }
        record
    }

    /// A record not had of `title` that a list made, of `kind` (none: a list that says none, Bandcamp's), holding `refs`.
    pub fn listed_not_had(cat: &Catalogue, title: &str, kind: Option<&str>, refs: &[(&str, &str, &str)]) -> i64 {
        let r = cat.record_for_tests(title, 0);
        cat.db().execute("UPDATE records SET kind = ?2 WHERE id = ?1", params![r, kind]).unwrap();
        for (s, k, v) in refs {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &cratarr_catalogue::catalogue::identity::Ref::new(s, k, v), "link")).unwrap());
        }
        r
    }

    /// A record's references, as (source, kind, value).
    pub fn refs_held(cat: &Catalogue, record: i64) -> Vec<(String, String, String)> {
        cat.references_of(&ids::record(record)).unwrap().into_iter().map(|(r, _)| (r.source, r.kind, r.value)).collect()
    }

    /// A row of Kite Theory's own list: `title`, of `kind`, holding `refs`.
    pub fn their_row(title: &str, kind: Option<&str>, refs: &[(&str, &str, &str)]) -> records::Listing {
        records::Listing { title: title.into(), artist: "Kite Theory".into(), kind: kind.map(str::to_string), refs: refs.iter().map(|(s, k, v)| cratarr_catalogue::catalogue::identity::Ref::new(s, k, v)).collect(), ..records::Listing::default() }
    }
}

#[cfg(test)]
mod records_tests {
    use super::super::*;
    use super::records_testing::{beyond_kite, credited, end_of, forget, kept_as_theirs, kites, listed_not_had, refs_held, their_row};
    use cratarr_store::catalogue::records::testing::MONTH;
    use cratarr_store::catalogue::records::testing::NOW;
    use cratarr_store::catalogue::records::testing::credits_of;
    use cratarr_store::catalogue::records::testing::had_by;
    use cratarr_store::catalogue::records::testing::minutes;
    use cratarr_store::catalogue::records::testing::record;
    use cratarr_store::catalogue::records::testing::two_of_a_kind;
    use cratarr_store::catalogue::records::testing::unseen_for;
    use cratarr_store::catalogue::records::testing::untyped;
    use cratarr_store::catalogue::records::testing::{ID_B, ID_C};
    use crate::discography_catalogue::records::MASTER_RECORD;
    use crate::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueCredits, CatalogueLabels, CatalogueReferences, CatalogueTracklists, CataloguePlacing, CatalogueRecordRows, CatalogueForgetting};
    use cratarr_catalogue::catalogue_ext::CatalogueTracks;

    /// 0.18.1, the production stall of 2026-12-02: `missing_everywhere` asks `master_record_in` once for every Discogs master its
    /// artists' list rows name that no record holds by a reference (6,956 times on production's catalogue), and each asking scanned
    /// every record: 3.7 ms on the NAS's warm cache, many times that inside the 768 MB. It reads `records` by id alone now, from the
    /// master's references and the release memory, and answers as before: by the master's own reference, by a release the memory
    /// gives that master, never a merged, retired or had record, never `except`.
    #[test]
    fn a_masters_record_is_found_from_its_references_never_by_reading_every_record() {
        let cat = Catalogue::open(None).unwrap();
        let db = cat.db();
        let record = |title: &str| -> i64 {
            db.execute("INSERT INTO records (born, title, artist, year, kind, seen_at) VALUES (1, ?1, 'Kite Theory', 2019, 'album', 100)", [title]).unwrap();
            db.last_insert_rowid()
        };
        let discogs = |id: i64, kind: &str, value: &str| {
            db.execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'discogs', ?2, ?3, 1, 'link')", params![format!("al-{id}"), kind, value])
                .unwrap();
        };
        for i in 0..50 {
            record(&format!("Other {i}"));
        }
        let undertow = record("Undertow");
        discogs(undertow, "master", "3001");
        let lanterns = record("Lanterns");
        discogs(lanterns, "release", "9005");
        db.execute("INSERT INTO discogs_masters (release, master, at) VALUES (9005, 3005, 1)", []).unwrap();
        let merged = record("Merged");
        discogs(merged, "master", "3007");
        db.execute("UPDATE records SET merged_into = ?1 WHERE id = ?2", params![undertow, merged]).unwrap();
        let retired = record("Retired");
        discogs(retired, "master", "3009");
        db.execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [retired]).unwrap();
        let had = record("Had");
        discogs(had, "master", "3008");
        db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, 1)", [had]).unwrap();
        assert_eq!(records::master_record_in(&db, "3001", 0).unwrap(), Some(undertow), "by the master's own reference");
        assert_eq!(records::master_record_in(&db, "3001", undertow).unwrap(), None, "never `except`");
        assert_eq!(records::master_record_in(&db, "3005", 0).unwrap(), Some(lanterns), "by a release the memory gives that master");
        assert_eq!(records::master_record_in(&db, "3007", 0).unwrap(), None, "never a merged record");
        assert_eq!(records::master_record_in(&db, "3009", 0).unwrap(), None, "never a retired record");
        assert_eq!(records::master_record_in(&db, "3008", 0).unwrap(), None, "never a had record");
        assert_eq!(records::master_record_in(&db, "4004", 0).unwrap(), None, "a master no record holds");
        let plan: Vec<String> = db
            .prepare(&format!("EXPLAIN QUERY PLAN {MASTER_RECORD}"))
            .unwrap()
            .query_map(params!["3001", 0], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(!plan.iter().any(|l| l.starts_with("SCAN") && (l.ends_with(" r") || l.contains("records"))), "never every record read: {plan:?}");
    }

    /// R4: what an album's files name is what most of them name, folded to lower case, the lower of two named as often; a
    /// blank names nothing. Not the first file's: its tag may be the odd one out.
    #[test]
    fn what_the_files_name_is_what_most_of_them_name() {
        let (a, b) = ("00000000-0000-4000-8000-000000000001", "ABCDEF00-0000-4000-8000-000000000002");
        assert_eq!(records::most_named([a, b, b]).as_deref(), Some("abcdef00-0000-4000-8000-000000000002"));
        assert_eq!(records::most_named([b, a]).as_deref(), Some(a), "as often: the lower");
        assert_eq!(records::most_named(["", " "]), None);
    }

    /// R17 (R9's rest): two records not had merge into the live one: a retired one, older or not, is never the end.
    #[test]
    fn a_merge_goes_into_the_live_record() {
        let cat = Catalogue::open(None).unwrap();
        let (gone, live) = (cat.record_for_tests("Undertow", 0), cat.record_for_tests("Undertow (asked for)", 0));
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.merge(cat_tx, gone, live)).unwrap(), live);
    }

    /// R14 (F6), W2 (B1): a Want for an album the library has finds it by its own names, folded as the had rule folds them, never by
    /// looser ones: "Tide Tables (Deluxe Edition)" is another album than the owned "Tide Tables".
    #[test]
    fn a_request_for_an_album_had_by_a_loose_name_is_another() {
        let cat = Catalogue::open(None).unwrap();
        let had = cat.record_for_tests("Tide Tables", 2);
        assert_ne!(crate::discography_catalogue::records::record_of_album(&cat, None, "The Glass Harbour", "Tide Tables (Deluxe Edition)", None, None).unwrap(), had);
        assert_eq!(crate::discography_catalogue::records::record_of_album(&cat, None, "GLASS HARBOUR", "Tide Tables", None, None).unwrap(), had, "its own names, folded");
    }

    fn missing_titles(cat: &Catalogue, artist: i64) -> Vec<String> {
        cat.missing_of(ArtistId::from_raw(artist)).unwrap().into_iter().map(|q| q.row.title).collect()
    }

    /// C53a: a record not had whose release group a live, had record holds is had by it, so it is not on its artist's list.
    #[test]
    fn have_by_references() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let (held, other) = ("00000000-0000-4000-8000-000000000160", "00000000-0000-4000-8000-000000000161");
        credited(&cat, artist, "Tide Tables (Deluxe)", &[("musicbrainz", "release-group", held)]);
        credited(&cat, artist, "Undertow", &[("musicbrainz", "release-group", other)]);
        assert_eq!(missing_titles(&cat, artist), ["Tide Tables (Deluxe)", "Undertow"]);
        let had = cat.record_for_tests("Tide Tables", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(had), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", held), "files")).unwrap());
        assert_eq!(missing_titles(&cat, artist), ["Undertow"]);
    }

    /// Z3: a record made at open and credited to nobody (a label's page, Beyond: `keep_listing(None, …)`) joins the artist whose
    /// list later names it by its reference: credited to them, and on their list. One credited already takes no other list's.
    #[test]
    fn a_record_opened_from_a_label_joins_its_artist_when_their_list_names_it() {
        let cat = Catalogue::open(None).unwrap();
        let [theirs, other] = ["Kite Theory", "Noor Field"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        let group = [("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000165")];
        let label_row = records::Listing { title: "Night Walks".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new(group[0].0, group[0].1, group[0].2)], ..records::Listing::default() };
        let opened = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, None, &[label_row], "link")).unwrap()[0];
        assert!(cat.record_artists(opened).unwrap().is_empty(), "opened from a label's page: credited to nobody");
        assert_eq!(credited(&cat, theirs, "Night Walks", &group), opened, "their list finds it by its reference");
        assert_eq!(cat.record_artists(opened).unwrap(), [theirs], "and credits them");
        assert_eq!(missing_titles(&cat, theirs), ["Night Walks"], "on their list");
        assert_eq!(credited(&cat, other, "Night Walks", &group), opened);
        assert_eq!(cat.record_artists(opened).unwrap(), [theirs], "credited already: no other list's");
    }

    /// C53a: a record not had of its artist's title, folded, that a live, had record has too is had by it where no reference
    /// contradicts; where two Bandcamp pages differ they are two records, and it stays on the list.
    #[test]
    fn have_by_names_where_nothing_contradicts() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        credited(&cat, artist, "Tide Tables", &[("discogs", "master", "3010")]);
        credited(&cat, artist, "Two Rooms", &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms")]);
        cat.record_for_tests("TIDE TABLES", 2);
        let live = cat.record_for_tests("Two Rooms", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(live), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms-live"), "link")).unwrap());
        assert_eq!(missing_titles(&cat, artist), ["Two Rooms"]);
    }

    /// C53a, OQ16: a retired record is on its artist's list as not had, with when it went, and once: a list naming its release group
    /// again keeps to it; a live record of its group takes its place.
    #[test]
    fn a_retired_record_is_listed_once() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let group = "00000000-0000-4000-8000-000000000162";
        let gone = credited(&cat, artist, "Partial Shore", &[("musicbrainz", "release-group", group)]);
        cat.db().execute("UPDATE records SET retired_at = 1790000000 WHERE id = ?1", [gone]).unwrap();
        assert_eq!(credited(&cat, artist, "Partial Shore", &[("musicbrainz", "release-group", group)]), gone, "listed again: the same record");
        let listed: Vec<(i64, Option<i64>)> = cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().map(|q| (q.row.id, q.row.retired_at)).collect();
        assert_eq!(listed, [(gone, Some(1790000000))]);
        let live = cat.record_for_tests("Partial Shore (Remaster)", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(live), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "link")).unwrap());
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![live, artist]).unwrap();
        assert_eq!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().map(|q| q.row.id).collect::<Vec<_>>(), [live], "the live record of its group in its place");
    }

    /// C53b: Discover's missing list is one query on one reader, never the writer's lock: while a build holds it, the records not
    /// had of every artist with albums here are read at once; an artist with none here has no row.
    #[test]
    fn discover_missing_is_one_query() {
        let dir = std::env::temp_dir().join(format!("cratarr-missing-everywhere-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let cat = std::sync::Arc::new(Catalogue::open(Some(&dir.join("catalogue.sqlite"))).unwrap());
        let (here, elsewhere) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Orbit Lane")).unwrap());
        let had = cat.record_for_tests("Tide Tables", 2);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![had, here]).unwrap();
        credited(&cat, here, "Undertow", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000163")]);
        credited(&cat, elsewhere, "Quiet Lanes", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000164")]);
        let opened = cat.readers_for_tests();
        let build = cat.writer_for_tests();
        let (tx, rx) = std::sync::mpsc::channel();
        let c = cat.clone();
        std::thread::spawn(move || tx.send(c.missing_everywhere().unwrap()).ok());
        let (rows, _) = rx.recv_timeout(std::time::Duration::from_secs(5)).expect("answered while a build holds the writer");
        drop(build);
        assert_eq!(rows.iter().map(|(artist, q)| (*artist, q.title())).collect::<Vec<_>>(), [(here, "Undertow")]);
        assert_eq!(cat.readers_for_tests() - opened, 1, "one reader for every artist");
        drop(cat);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// R21 (N1), W2 (B1): a Want for "Tide Tables (Remixes)" by its own release group is not the owned "Tide Tables", whose files
    /// name another group, though the loose names agree: it is a record of its own, holding the group asked for. Nor is a Want by
    /// its names only: the owned album is found by its own names, folded, never loosely.
    #[test]
    fn a_want_for_a_remix_album_is_not_the_owned_album_of_its_name() {
        let cat = Catalogue::open(None).unwrap();
        let (owned_group, asked) = ("00000000-0000-4000-8000-000000000200", "00000000-0000-4000-8000-000000000201");
        let owned = cat.record_for_tests("Tide Tables", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", owned_group), "files")).unwrap());
        let wanted = crate::discography_catalogue::records::record_of_album(&cat, Some(asked), "Glass Harbour", "Tide Tables (Remixes)", None, None).unwrap();
        assert_ne!(wanted, owned);
        assert!(cat.references_of(&ids::record(wanted)).unwrap().iter().any(|(r, _)| r.value == asked));
        let untagged = crate::discography_catalogue::records::record_of_album(&cat, None, "Glass Harbour", "Tide Tables (Deluxe)", None, None).unwrap();
        assert_ne!(untagged, owned, "by its names only, not the owned album its loose names match (W2)");
        assert_eq!(crate::discography_catalogue::records::record_of_album(&cat, None, "Glass Harbour", "TIDE TABLES", None, None).unwrap(), owned, "its own names, folded");
    }

    /// W6 (H): a Want credited to two artists credits each, as the record pass credits a file's, the first its artist; not one
    /// artist named "A / B" for life.
    #[test]
    fn a_want_credited_to_two_artists_credits_each() {
        let cat = Catalogue::open(None).unwrap();
        let wanted = records::Wanted { artist: "Noor Field / Kite Theory".into(), artists: vec!["Noor Field".into(), "Kite Theory".into()], title: "Together".into(), ..records::Wanted::default() };
        let record = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap();
        let names: Vec<String> = cat
            .db()
            .prepare("SELECT a.name FROM record_artists ra JOIN artists a ON a.id = ra.artist WHERE ra.record = ?1 ORDER BY ra.position")
            .unwrap()
            .query_map([record], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(names, ["Noor Field", "Kite Theory"]);
    }

    /// W2: a Want whose Bandcamp page is another than the one an owned album of its names holds is not that album: its page says
    /// they are two.
    #[test]
    fn a_want_whose_page_is_another_is_not_the_owned_album_of_its_name() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Two Rooms", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms"), "link")).unwrap());
        let wanted = records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), page: Some("https://glassharbour.bandcamp.com/album/two-rooms-live".into()), ..records::Wanted::default() };
        assert_ne!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap(), owned);
    }

    /// 1.2's cut on production's copy (2026-11-19): a request naming its label with a company word ("Warp Records") credits the
    /// label of its bare name (A2.4), the key the labels are kept by, never an artist's key: the upgrade's requests part stopped
    /// Cratarr there, "no entry found for key".
    #[test]
    fn a_request_naming_its_label_with_a_company_word_credits_that_label() {
        let cat = Catalogue::open(None).unwrap();
        let wanted = records::Wanted { artist: "Glass Harbour".into(), title: "Low Tide".into(), label: Some("Warp Records".into()), ..records::Wanted::default() };
        let record = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap();
        let label: i64 = cat.db().query_row("SELECT label FROM record_labels WHERE record = ?1", [record], |r| r.get(0)).unwrap();
        assert_eq!(label, cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Warp")).unwrap(), "one label for its bare name");
    }

    /// X8 (the rehearsal's request 89, "Orbital"): a name two live records of the artist share, had or not had, finds neither by
    /// its names: the request takes its own record, its release group's where it has one, and says its names are shared.
    #[test]
    fn a_request_for_a_self_titled_album_with_two_of_that_name_is_not_found_by_names() {
        let asked = |cat: &Catalogue, w: &records::Wanted| {
            let mut db = cat.db();
            let tx = db.transaction().unwrap();
            let r = records::request_record_in(&tx, w, 1).unwrap();
            tx.commit().unwrap();
            (r.record, r.made, r.by_names, r.shared)
        };
        let named = records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() };
        let cat = Catalogue::open(None).unwrap();
        let had = [cat.record_for_tests("Glass Harbour", 2), cat.record_for_tests("Glass Harbour", 3)];
        let (record, made, by_names, shared) = asked(&cat, &named);
        assert!(!had.contains(&record) && made && !by_names && shared, "its own record, its names said to be shared");
        let group = "00000000-0000-4000-8000-000000000204";
        let (record, ..) = asked(&cat, &records::Wanted { group: Some(group.into()), ..named.clone() });
        assert!(!had.contains(&record));
        assert!(records::refs_in(&cat.db(), &ids::record(record)).unwrap().iter().any(|(s, k, v)| (s.as_str(), k.as_str(), v.as_str()) == ("musicbrainz", "release-group", group)), "by its group");
        // One had, one not had of another release group (a discography's): two still. The one not had holding no MusicBrainz
        // reference (a list's, a request's) is no album of its own (V3): the had one is found by its names.
        let cat = Catalogue::open(None).unwrap();
        let both = [cat.record_for_tests("Glass Harbour", 2), cat.record_for_tests("Glass Harbour", 0)];
        let (record, _, by_names, shared) = asked(&cat, &named);
        assert!(record == both[0] && by_names && !shared, "V3: the had one, by its names");
        // The one not had of a release group (a discography's) beside an untagged had one: the had one holds it by its names, one
        // album (U2). A second of another group (the discography's other album of the name): two, nothing says which.
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(both[1]), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000205"), "link")).unwrap());
        let (record, _, by_names, shared) = asked(&cat, &named);
        assert!(record == both[0] && by_names && !shared, "U2: one album");
        let second = cat.record_for_tests("Glass Harbour", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(second), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000206"), "link")).unwrap());
        let (record, _, by_names, shared) = asked(&cat, &named);
        assert!(![both[0], both[1], second].contains(&record) && !by_names && shared);
    }

    /// X8: a name one live record of the artist alone has is still found by it, had or not had.
    #[test]
    fn a_request_whose_name_is_unique_is_still_found_by_names() {
        let cat = Catalogue::open(None).unwrap();
        let (had, not_had) = (cat.record_for_tests("Tide Tables", 2), cat.record_for_tests("Open Water", 0));
        let w = |title: &str| records::Wanted { artist: "Glass Harbour".into(), title: title.into(), ..records::Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &w("Tide Tables"))).unwrap(), had);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &w("Open Water"))).unwrap(), not_had);
    }

    /// X9: records holding one MusicBrainz release group are one album's copies or editions, no clash of names (X8): a request by its
    /// names takes the oldest of them; a record of the name with another group makes it a clash again.
    #[test]
    fn records_sharing_a_group_are_one_album_for_names() {
        let cat = Catalogue::open(None).unwrap();
        let grouped = |record: i64, group: &str| {
            cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'release-group', ?2, 1, 'files')", params![ids::record(record), group]).unwrap();
        };
        let copies = [cat.record_for_tests("Glass Harbour", 2), cat.record_for_tests("Glass Harbour", 2)];
        for c in copies {
            grouped(c, "00000000-0000-4000-8000-000000000301");
        }
        let named = records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap(), copies[0], "two copies of one album: the oldest, by its names");
        let other = cat.record_for_tests("Glass Harbour", 3);
        grouped(other, "00000000-0000-4000-8000-000000000302");
        let record = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap();
        assert!(!copies.contains(&record) && record != other, "another album of the name: a clash again, its own record");
    }

    /// X9: requests by their names alone that meet one clash of names share the record made for the first: two accounts asking for
    /// "Orbital" are one record's, not one each. One asked by its own release group takes that group's.
    #[test]
    fn two_requests_for_a_shared_name_share_one_record() {
        let cat = Catalogue::open(None).unwrap();
        let had = [cat.record_for_tests("Glass Harbour", 2), cat.record_for_tests("Glass Harbour", 3)];
        let named = records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() };
        let first = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap();
        assert!(!had.contains(&first));
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "GLASS HARBOUR".into(), ..named.clone() })).unwrap(), first, "the second asker, its names folded alike");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap(), first, "and a third");
        let by_group = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { group: Some("00000000-0000-4000-8000-000000000303".into()), ..named.clone() })).unwrap();
        assert!(![had[0], had[1], first].contains(&by_group), "one asked by its group: that group's own record");
    }

    /// X9, Y1: an album held as two copies (a release group in common) reads had through the had rule (`holders_in`), so no
    /// fetcher takes it: its request takes the older copy by its names. Two had records nothing tells apart are two albums of one
    /// name (X8's clash), no longer one owned twice: the request takes a record of its own, which neither holds by its names, and
    /// stays Wanted (Y1, the triage's rule).
    #[test]
    fn a_request_for_an_album_owned_twice_reads_had() {
        for grouped in [true, false] {
            let cat = Catalogue::open(None).unwrap();
            let twice = [cat.record_for_tests("Two Rooms", 2), cat.record_for_tests("Two Rooms", 2)];
            if grouped {
                for r in twice {
                    cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'release-group', '00000000-0000-4000-8000-000000000304', 1, 'files')", [ids::record(r)]).unwrap();
                }
            }
            let record = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), ..records::Wanted::default() })).unwrap();
            assert_eq!(cat.requested(&[record]).unwrap()[&record].holder, grouped.then_some(twice[0]), "grouped {grouped}: held by the older copy; else Wanted");
        }
    }

    /// Y1 (the review's finding 1, the rehearsal's request 89): of two albums of one name, one had and one not (Orbital's 1991
    /// album owned, its 1993 one a discography's), a request for the name is not had by the owned one: by its names alone it takes
    /// X9's shared record, by a group no record holds a record of its own (X8), and neither is held by names. Both stay Wanted.
    /// The owned album is tagged with its group, as Lidarr tags it: an untagged one beside a single record of the name not had is
    /// that record's album (U2), and beside both of the discography's (`an_untagged_owned_album_holds_…`) still a clash.
    #[test]
    fn a_request_for_one_of_two_same_named_albums_is_not_had_by_the_other() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Glass Harbour", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000319"), "files")).unwrap());
        let listed = cat.record_for_tests("Glass Harbour", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(listed), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000320"), "link")).unwrap());
        let named = records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() };
        let alone = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap();
        let by_group = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { group: Some("00000000-0000-4000-8000-000000000321".into()), ..named })).unwrap();
        assert!(![owned, listed].contains(&alone) && ![owned, listed, alone].contains(&by_group), "each its own record (X8, X9)");
        let read = cat.requested(&[alone, by_group]).unwrap();
        assert_eq!((read[&alone].holder, read[&by_group].holder), (None, None), "neither had by the owned album");
    }

    /// Y1: a record made for a clash of names (`shared_name_records`, X9) is never held by its names, though the clash is over: the
    /// album of the two that went from the library may be the one its request meant. It stays Wanted.
    #[test]
    fn a_record_made_for_a_clash_of_names_is_not_held_by_its_names() {
        let cat = Catalogue::open(None).unwrap();
        let had = [cat.record_for_tests("Glass Harbour", 2), cat.record_for_tests("Glass Harbour", 3)];
        let record = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() })).unwrap();
        assert!(shared_names(&cat).iter().any(|(_, r)| *r == record), "made for the clash");
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [had[1]]).unwrap();
        assert_eq!(cat.requested(&[record]).unwrap()[&record].holder, None, "one album of its name left, and not had by it");
    }

    /// Y1, X9: two copies of one album (a release group in common) are one album of their name, so a record not had of that name
    /// that no reference ties to them (a Discogs list's) is still held by names, by the older copy; two had records nothing tells
    /// apart are two albums, and hold it no longer.
    #[test]
    fn two_copies_of_one_album_still_hold_by_names() {
        for grouped in [true, false] {
            let cat = Catalogue::open(None).unwrap();
            let copies = [cat.record_for_tests("Two Rooms", 2), cat.record_for_tests("Two Rooms", 2)];
            if grouped {
                for c in copies {
                    assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(c), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000322"), "files")).unwrap());
                }
            }
            let listed = cat.record_for_tests("Two Rooms", 0);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(listed), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "3020"), "link")).unwrap());
            assert_eq!(cat.requested(&[listed]).unwrap()[&listed].holder, grouped.then_some(copies[0]), "grouped {grouped}");
        }
    }

    /// V3 (the review of run 8b, finding 3): a record not had holding no MusicBrainz release or release group, a Bandcamp list's or a
    /// Discogs list's, is no album of its own: beside an owned album of the name, untagged or of a release group a discography's
    /// record holds too, both list records are held by it, a Beyond row of the name is had, and a request by the names alone takes
    /// the owned album.
    #[test]
    fn a_bandcamp_and_a_discogs_list_record_of_an_owned_album_read_had() {
        for tagged in [false, true] {
            let cat = Catalogue::open(None).unwrap();
            let owned = cat.record_for_tests("Two Rooms", 2);
            if tagged {
                let listed = cat.record_for_tests("Two Rooms", 0);
                for r in [owned, listed] {
                    cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'release-group', '00000000-0000-4000-8000-000000000330', 1, 'files')", [ids::record(r)]).unwrap();
                }
            }
            let bandcamp = cat.record_for_tests("Two Rooms", 0);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(bandcamp), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms"), "link")).unwrap());
            let discogs = cat.record_for_tests("Two Rooms", 0);
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(discogs), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "3030"), "link")).unwrap());
            let read = cat.requested(&[bandcamp, discogs]).unwrap();
            assert_eq!((read[&bandcamp].holder, read[&discogs].holder), (Some(owned), Some(owned)), "tagged {tagged}: both lists' records had");
            let row = (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "3031"), "Glass Harbour", "Two Rooms");
            assert_eq!(cat.by_reference(&[row], &[]).unwrap().named, [Some(owned)], "tagged {tagged}: Beyond's row had");
            let asked = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), ..records::Wanted::default() })).unwrap();
            assert_eq!(asked, owned, "tagged {tagged}: no clash of names, the owned album by its names");
        }
    }

    /// U2 (the review of 8c/8d, finding 2): an untagged owned album beside the record MusicBrainz's discography made of it (its
    /// group) and the records Bandcamp's and Discogs' lists made of it: the discography's record is the owned album's by its names,
    /// so the three read had, a request by the names alone takes the owned album, and Beyond's Discogs row of it is had. A list's
    /// record that contradicts the discography's (another Discogs master) is another album, held by none. A second discography
    /// record of another group (Orbital's two self-titled albums): nothing says which the owned one is, and none is held.
    #[test]
    fn an_untagged_owned_album_holds_its_list_records_beside_its_musicbrainz_record() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Two Rooms", 2);
        let listed = |kind: Option<&str>, refs: &[(&str, &str, &str)]| {
            let r = cat.record_for_tests("Two Rooms", 0);
            cat.db().execute("UPDATE records SET kind = ?2 WHERE id = ?1", params![r, kind]).unwrap();
            for (s, k, v) in refs {
                assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &cratarr_catalogue::catalogue::identity::Ref::new(s, k, v), "link")).unwrap());
            }
            r
        };
        let group = "00000000-0000-4000-8000-000000000340";
        let discography = listed(Some("album"), &[("musicbrainz", "release-group", group), ("discogs", "master", "3040")]);
        let bandcamp = listed(None, &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms")]);
        let discogs = listed(Some("album"), &[("discogs", "release", "3041")]);
        let read = cat.requested(&[discography, bandcamp, discogs]).unwrap();
        assert_eq!((read[&discography].holder, read[&bandcamp].holder, read[&discogs].holder), (Some(owned), Some(owned), Some(owned)), "all three had");
        let row = (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "3040"), "Glass Harbour", "Two Rooms");
        let other_row = (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "3042"), "Glass Harbour", "Two Rooms");
        assert_eq!(cat.by_reference(&[row.clone(), other_row.clone()], &[]).unwrap().named, [None, Some(owned)], "the master's row is the discography's record's; a release's row had");
        let named = records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), ..records::Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap(), owned, "no clash: the owned album by its names");
        let another = listed(None, &[("discogs", "master", "3043")]);
        assert_eq!(cat.requested(&[another]).unwrap()[&another].holder, None, "another master than the discography's: another album");
        // Orbital: the discography's second album of the name.
        let second = listed(Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000341")]);
        let read = cat.requested(&[discography, bandcamp, discogs, second]).unwrap();
        assert_eq!([read[&discography].holder, read[&bandcamp].holder, read[&discogs].holder, read[&second].holder], [None; 4], "three albums: none held by names");
        let alone = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &named)).unwrap();
        assert!(![owned, discography, bandcamp, discogs, second].contains(&alone), "a clash of names again");
    }

    /// A label's rows are releases at Discogs, each one issue of its album: a row of another pressing than the had record's is had (by its
    /// names, for display alone), as an artist's page has it. A row of another master is not.
    #[test]
    fn a_labels_row_of_another_pressing_is_had() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Two Rooms", 2);
        for (kind, value) in [("release", "3060"), ("master", "3061")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", kind, value), "files")).unwrap());
        }
        let row = |kind: &str, value: &str| (cratarr_catalogue::catalogue::identity::Ref::new("discogs", kind, value), "Glass Harbour", "Two Rooms");
        assert_eq!(cat.by_reference(&[row("release", "3062"), row("master", "3063")], &[]).unwrap().named, [Some(owned), None]);
    }

    /// U2: a single of an album's name is no second album of it (the kind class). A tagged owned album, its discography record, and a
    /// single of the name MusicBrainz lists (opened from Beyond or a label's page): Bandcamp's and Discogs' records of the album read
    /// had, a request by the names takes the owned album, and Beyond's row is had; the single is held by no album.
    #[test]
    fn a_single_of_an_albums_name_is_no_second_album() {
        let cat = Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000350";
        let owned = cat.record_for_tests("Two Rooms", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "files")).unwrap());
        let listed = |kind: Option<&str>, refs: &[(&str, &str, &str)]| {
            let r = cat.record_for_tests("Two Rooms", 0);
            cat.db().execute("UPDATE records SET kind = ?2 WHERE id = ?1", params![r, kind]).unwrap();
            for (s, k, v) in refs {
                assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &cratarr_catalogue::catalogue::identity::Ref::new(s, k, v), "link")).unwrap());
            }
            r
        };
        listed(Some("album"), &[("musicbrainz", "release-group", group)]);
        let single = listed(Some("single"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000351")]);
        let bandcamp = listed(None, &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms")]);
        let discogs = listed(Some("album"), &[("discogs", "master", "3050")]);
        let read = cat.requested(&[bandcamp, discogs, single]).unwrap();
        assert_eq!((read[&bandcamp].holder, read[&discogs].holder, read[&single].holder), (Some(owned), Some(owned), None), "the album's lists had; the single not");
        let row = (cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "3051"), "Glass Harbour", "Two Rooms");
        assert_eq!(cat.by_reference(&[row], &[]).unwrap().named, [Some(owned)]);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), ..records::Wanted::default() })).unwrap(), owned);
    }

    /// U2: an untagged owned record beside an album and a single of its name that MusicBrainz lists may be either where the release
    /// type rule cannot place it (two tracks, their lengths not read: T10): it holds neither by its names, and a request by the names
    /// alone is a clash, as before the kind class was counted.
    #[test]
    fn an_untagged_record_beside_an_album_and_a_single_of_its_name_holds_neither() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Two Rooms", 2);
        let listed = |kind: &str, group: &str| {
            let r = cat.record_for_tests("Two Rooms", 0);
            cat.db().execute("UPDATE records SET kind = ?2 WHERE id = ?1", params![r, kind]).unwrap();
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(r), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "link")).unwrap());
            r
        };
        let album = listed("album", "00000000-0000-4000-8000-000000000360");
        let single = listed("single", "00000000-0000-4000-8000-000000000361");
        let read = cat.requested(&[album, single]).unwrap();
        assert_eq!((read[&album].holder, read[&single].holder), (None, None));
        let asked = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Two Rooms".into(), ..records::Wanted::default() })).unwrap();
        assert!(![owned, album, single].contains(&asked), "a clash of names");
    }

    /// The albums of a name's records as the had rule counts them (`albums_of`) for a record of the class `single`, each record read
    /// as the had rule reads it (`classes_of` among them).
    fn counted(cat: &Catalogue, named: &[i64], single: bool) -> records::Albums {
        let db = cat.db();
        let (refs, had, none) = (records::refs_of(&db, named).unwrap(), records::live_had_of(&db, named).unwrap(), Vec::new());
        let classes = records::classes_of(&db, named, &had).unwrap();
        let records: Vec<records::Counted> = named.iter().map(|id| (*id, refs.get(id).unwrap_or(&none).as_slice(), had.contains(id), classes[id])).collect();
        records::albums_of(&records, single)
    }

    /// The class the had rule reads a record by (`classes_of`).
    fn class_of(cat: &Catalogue, record: i64) -> records::Class {
        let db = cat.db();
        let had = records::live_had_of(&db, &[record]).unwrap();
        records::classes_of(&db, &[record], &had).unwrap()[&record]
    }

    /// Each album's records, in id order.
    fn sorted(albums: &records::Albums) -> Vec<Vec<i64>> {
        albums
            .of
            .iter()
            .map(|a| {
                let mut a = a.clone();
                a.sort_unstable();
                a
            })
            .collect()
    }

    /// T10.1 (run 10's review, finding 10): an untagged owned album (no kind, ten tracks, 48 minutes) beside the album MusicBrainz's
    /// discography lists of its name (D, its group), the single of its title track (S, kind single, its own group), and the records
    /// Bandcamp's (B) and Discogs' (L) lists made of it, neither with a group: by the release type rule it is an album, so it counts
    /// once and is never either class's; B, D and L are its album's and read had; S stays apart, not had.
    #[test]
    fn an_untagged_owned_album_beside_its_title_single_holds_its_list_records() {
        let cat = Catalogue::open(None).unwrap();
        let owned = untyped(&cat, "Two Rooms", &[minutes(4.8); 10]);
        let discography = listed_not_had(&cat, "Two Rooms", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001001")]);
        let single = listed_not_had(&cat, "Two Rooms", Some("single"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001002")]);
        let bandcamp = listed_not_had(&cat, "Two Rooms", None, &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms")]);
        let discogs = listed_not_had(&cat, "Two Rooms", Some("album"), &[("discogs", "master", "4001")]);
        let all = [owned, discography, single, bandcamp, discogs];
        let albums = counted(&cat, &all, false);
        assert_eq!((sorted(&albums), albums.unsure.len()), (vec![vec![owned, discography]], 0), "one album, the owned one counted once");
        assert_eq!([albums.apart(bandcamp), albums.apart(discography), albums.apart(discogs)], [1, 0, 1], "B and L beside one album, D in it");
        let singles = counted(&cat, &all, true);
        assert_eq!((sorted(&singles), singles.unsure.len()), (vec![vec![single]], 0), "the single apart; the owned album not of its class");
        let read = cat.requested(&[bandcamp, discography, discogs, single]).unwrap();
        assert_eq!([read[&bandcamp].holder, read[&discography].holder, read[&discogs].holder], [Some(owned); 3], "B, D and L had");
        assert_eq!(read[&single].holder, None, "the single not had");
    }

    /// T10.2: the owned record untagged, two tracks of eight minutes in all: a single by the rule. It and S are one single, so S
    /// reads had; the album D and the Discogs list's album L read missing. Changed by design (RF1): Bandcamp's record B, of no kind,
    /// counts in either class, and of the single class the owned single (and S) is the name's one album: B reads had.
    #[test]
    fn an_untagged_owned_single_holds_the_single() {
        let cat = Catalogue::open(None).unwrap();
        let owned = untyped(&cat, "Two Rooms", &[minutes(4.0); 2]);
        let discography = listed_not_had(&cat, "Two Rooms", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001003")]);
        let single = listed_not_had(&cat, "Two Rooms", Some("single"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001004")]);
        let bandcamp = listed_not_had(&cat, "Two Rooms", None, &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/two-rooms")]);
        let discogs = listed_not_had(&cat, "Two Rooms", Some("album"), &[("discogs", "master", "4002")]);
        let all = [owned, discography, single, bandcamp, discogs];
        let singles = counted(&cat, &all, true);
        assert_eq!((sorted(&singles), singles.unsure.len()), (vec![vec![owned, single]], 0), "the owned single and S one, counted once");
        let albums = counted(&cat, &all, false);
        assert_eq!((sorted(&albums), albums.unsure.len()), (vec![vec![discography]], 0), "the owned single is no album of the name");
        let read = cat.requested(&[bandcamp, discography, discogs, single]).unwrap();
        assert_eq!(read[&single].holder, Some(owned), "the single had");
        assert_eq!([read[&discography].holder, read[&discogs].holder], [None; 2], "D and L missing: an album kind is set apart from a single");
        assert_eq!(read[&bandcamp].holder, Some(owned), "B, of no kind, either class's (RF1)");
    }

    /// VER.5 (kind 6, RF1, T10): an owned record no build typed yet is classed by the release type rule over its files' titles
    /// beside their lengths, so it and the build agree. Deep Harbour, four versions of one song in 16:44, is a single, not an EP.
    #[test]
    fn the_had_rule_reads_one_song_in_versions_from_the_files_titles() {
        let cat = Catalogue::open(None).unwrap();
        let owned = untyped(&cat, "Deep Harbour", &[Some(251_000); 4]);
        let titles = ["Deep Harbour (Original Mix)", "Deep Harbour (Misty Bay Mix)", "Deep Harbour (Anz Safe Place Mix)", "Deep Harbour (Anz Defensive Mix)"];
        {
            let db = cat.db();
            let files: Vec<(i64, String)> = db
                .prepare("SELECT f.folder, f.rel FROM files f JOIN tracks t ON t.id = f.track WHERE t.record = ?1 ORDER BY t.number")
                .unwrap()
                .query_map([owned], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            assert_eq!(files.len(), 4);
            for ((folder, rel), title) in files.iter().zip(titles) {
                db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, 0, 'TITLE', 'title', ?3)", params![folder, rel, title]).unwrap();
            }
        }
        // The same four tracks with no titles read: an EP by the 4–6 rule, as before VERSIONS.
        let untitled = untyped(&cat, "Deep Harbour", &[Some(251_000); 4]);
        let db = cat.db();
        let had = records::live_had_of(&db, &[owned, untitled]).unwrap();
        let classes = records::classes_of(&db, &[owned, untitled], &had).unwrap();
        assert_eq!((classes[&owned], classes[&untitled]), (records::Class::Single, records::Class::Ep), "a single by its files' titles; without them an EP");
    }

    /// T10.3: the rule's edges, by the rule itself (`library::type_by_files`, on `release_type_of`, as the next test holds). An
    /// untagged owned record of five tracks and 20 minutes is an EP; of two and 16 minutes, an EP; named "... EP" with two short
    /// tracks, an EP: none a single, so beside an album and a single of its name each counts once and holds the album. Two tracks
    /// whose lengths are not read yet the rule cannot place: it may be either class (`unsure`), as before, and holds nothing.
    #[test]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn the_untagged_record_is_classed_by_the_release_type_rule() {
        let cases: [(&str, Vec<Option<i64>>, Option<bool>); 4] = [
            ("Two Rooms", vec![minutes(4.0); 5], Some(false)),
            ("Two Rooms", vec![minutes(8.0); 2], Some(false)),
            ("Two Rooms EP", vec![minutes(4.0); 2], Some(false)),
            ("Two Rooms", vec![None; 2], None),
        ];
        for (n, (title, lengths, single)) in cases.into_iter().enumerate() {
            let cat = Catalogue::open(None).unwrap();
            let owned = untyped(&cat, title, &lengths);
            let discography = listed_not_had(&cat, title, Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001011")]);
            let listed_single = listed_not_had(&cat, title, Some("single"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000001012")]);
            assert_eq!(class_of(&cat, owned).single(), single, "case {n}: as the rule places it");
            let albums = counted(&cat, &[owned, discography, listed_single], false);
            let placed = single.is_some();
            assert_eq!(albums.unsure.is_empty(), placed, "case {n}: unsure only where the rule cannot place it");
            assert_eq!(albums.apart(0), if placed { 1 } else { 3 }, "case {n}: one album, or the owned one counted twice beside the album");
            assert_eq!(cat.requested(&[discography]).unwrap()[&discography].holder, placed.then_some(owned), "case {n}: the album held where placed");
        }
    }

    /// T10.3: the had rule classes an untagged owned record as the library's rule types its files (`library::type_by_files`, the
    /// rule every build types albums by), never by a second classifier: for each shape, T10.3's edges and an album, a single and an
    /// EP by its name, the class `classes_of` gives is the library's type of the same tracks.
    #[test]
    fn the_had_rule_classes_an_untagged_record_as_the_library_types_its_files() {
        let shapes: [(&str, Vec<Option<i64>>); 7] = [
            ("Two Rooms", vec![minutes(4.0); 5]),
            ("Two Rooms", vec![minutes(8.0); 2]),
            ("Two Rooms EP", vec![minutes(4.0); 2]),
            ("Two Rooms", vec![None; 2]),
            ("Two Rooms", vec![minutes(4.0); 10]),
            ("Two Rooms", vec![minutes(4.0); 1]),
            ("Two Rooms EP", vec![minutes(4.0); 3]),
        ];
        for (n, (title, lengths)) in shapes.into_iter().enumerate() {
            let cat = Catalogue::open(None).unwrap();
            let owned = untyped(&cat, title, &lengths);
            // Its files carry no title tags: the library reads each track's title as empty, as `lengths_of` does.
            let read: Vec<Option<u64>> = lengths.iter().map(|l| l.map(|ms| ms as u64)).collect();
            let titles = vec![""; read.len()];
            let library = crate::serve::library::type_by_files(title, &titles, &read);
            assert_eq!(class_of(&cat, owned), library.as_deref().map_or(records::Class::Unknown, records::Class::built), "case {n}: {title}, {lengths:?}");
        }
    }

    /// T10.4, the census's 156 (production's shape): a had album, untagged and of ten tracks, shadowed by the record of its name that
    /// MusicBrainz's discography made (D, its group). 1. By the rule an album: it and D are one album, D reads had and is off its
    /// artist's missing list. 2. An EP of the name listed too (E): three albums of one class (an EP is no single), and U2 joins none
    /// of three, so D and E read missing. 3. The owned record a two-track single by the rule. Changed by design (RF1): only an album
    /// kind is set apart from a single, so D reads missing and the EP, of either class, is the owned single's and reads had. Never
    /// merged by the name, and the owned record never counted twice, by either class.
    #[test]
    fn an_untagged_had_album_holds_the_not_had_record_of_its_name() {
        for case in 1..=3 {
            let cat = Catalogue::open(None).unwrap();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
            let owned = if case == 3 { untyped(&cat, "Two Rooms", &[minutes(4.0); 2]) } else { untyped(&cat, "Two Rooms", &[minutes(4.5); 10]) };
            let listed = |kind: &str, group: &str| {
                let l = records::Listing { title: "Two Rooms".into(), artist: "Glass Harbour".into(), kind: Some(kind.into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group)], ..records::Listing::default() };
                cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[l], "link")).unwrap()[0]
            };
            let discography = listed("album", "00000000-0000-4000-8000-000000001021");
            let ep = (case > 1).then(|| listed("ep", "00000000-0000-4000-8000-000000001022"));
            let named: Vec<i64> = [owned, discography].into_iter().chain(ep).collect();
            for single in [false, true] {
                assert!(counted(&cat, &named, single).unsure.is_empty(), "case {case}, single {single}: the owned record never counted twice");
            }
            let missing: Vec<i64> = cat.missing_of(ArtistId::from_raw(artist)).unwrap().iter().map(|q| q.row.id).collect();
            let holder = cat.requested(&[discography]).unwrap()[&discography].holder;
            if case == 1 {
                assert_eq!(sorted(&counted(&cat, &named, false)), [vec![owned, discography]], "one album, listed once");
                assert_eq!((holder, missing), (Some(owned), Vec::new()), "D had, not missing beside the owned album");
            } else if case == 2 {
                assert_eq!((holder, missing), (None, [Some(discography), ep].into_iter().flatten().collect::<Vec<_>>()), "case {case}: D and E missing");
            } else {
                let ep = ep.unwrap();
                assert_eq!((holder, missing), (None, vec![discography]), "case 3: D missing beside the owned single");
                assert_eq!(cat.requested(&[ep]).unwrap()[&ep].holder, Some(owned), "case 3: the EP the owned single's (RF1)");
            }
            let merged: i64 = cat.db().query_row("SELECT count(*) FROM records WHERE merged_into IS NOT NULL", [], |r| r.get(0)).unwrap();
            assert_eq!(merged, 0, "case {case}: nothing merged by the name");
        }
    }

    /// V3: two albums of one name, each of its own release group (Orbital's 1991 album owned, its 1993 one a discography's), are two
    /// still: a Bandcamp list's record of the name is held by neither, and a request by the names alone takes a record of its own
    /// (X8, X9), held by neither (Y1).
    #[test]
    fn two_albums_of_one_name_by_their_groups_are_still_a_clash() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Glass Harbour", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000331"), "files")).unwrap());
        let listed = cat.record_for_tests("Glass Harbour", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(listed), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000332"), "link")).unwrap());
        let bandcamp = cat.record_for_tests("Glass Harbour", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(bandcamp), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/glass-harbour"), "link")).unwrap());
        let alone = cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &records::Wanted { artist: "Glass Harbour".into(), title: "Glass Harbour".into(), ..records::Wanted::default() })).unwrap();
        assert!(![owned, listed, bandcamp].contains(&alone), "a clash of names: its own record");
        let read = cat.requested(&[bandcamp, alone]).unwrap();
        assert_eq!((read[&bandcamp].holder, read[&alone].holder), (None, None), "neither held by the owned album");
    }

    /// R21 (N1): a self-titled Want by its release group is not another self-titled album of the artist the library holds.
    #[test]
    fn a_self_titled_want_is_not_another_self_titled_album() {
        let cat = Catalogue::open(None).unwrap();
        let owned = cat.record_for_tests("Glass Harbour", 2);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(owned), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000202"), "files")).unwrap());
        let wanted = crate::discography_catalogue::records::record_of_album(&cat, Some("00000000-0000-4000-8000-000000000203"), "Glass Harbour", "Glass Harbour", None, None).unwrap();
        assert_ne!(wanted, owned);
    }

    /// W1: a Want's Bandcamp page finds the live record that holds it, merges followed, before its names: the record its list
    /// showed, whatever it is called there.
    #[test]
    fn a_wants_page_finds_the_record_that_holds_it() {
        let cat = Catalogue::open(None).unwrap();
        let page = "https://kitetheory.bandcamp.com/album/night-walks";
        let held = cat.record_for_tests("Night Walks (Live)", 0);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(held), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", page), "link")).unwrap());
        let wanted = records::Wanted { artist: "Kite Theory".into(), title: "Night Walks".into(), page: Some(page.into()), ..records::Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &wanted)).unwrap(), held);
        assert_eq!(cat.record_named_by(None, Some(page)).unwrap(), Some(held));
    }

    /// R26 (N8): a request's record holding a release group and its own release (a deluxe edition from a label's list) is not had
    /// by the standard edition the library holds, which names another release of the group; a record of the group alone is had by it.
    #[test]
    fn a_deluxe_request_is_not_had_by_the_standard_edition() {
        let cat = Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000220";
        let (deluxe, standard) = ("00000000-0000-4000-8000-000000000221", "00000000-0000-4000-8000-000000000222");
        let refs = |record: i64, of: &[(&str, &str)], how: &str| {
            for (kind, value) in of {
                assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", kind, value), how)).unwrap());
            }
        };
        let owned = cat.record_for_tests("Tide Tables", 2);
        refs(owned, &[("release-group", group), ("release", standard)], "files");
        let asked = cat.record_for_tests("Tide Tables (Deluxe Edition)", 0);
        refs(asked, &[("release-group", group), ("release", deluxe)], "link");
        let plain = cat.record_for_tests("Tide Tables (asked for)", 0);
        refs(plain, &[("release-group", group)], "link");
        let read = cat.requested(&[asked, plain]).unwrap();
        assert_eq!((read[&asked].holder, read[&plain].holder), (None, Some(owned)));
    }

    /// R14 (run 7): a request's record is kept for good, so it never takes another artist's album by its title alone, though the
    /// library holds one album of that title (the import matcher's last step, which the request does without).
    #[test]
    fn a_request_never_takes_another_artists_album_by_its_title() {
        let cat = Catalogue::open(None).unwrap();
        let had = cat.record_for_tests("Tide Tables", 2);
        let asked = crate::discography_catalogue::records::record_of_album(&cat, None, "Orbit Lane", "Tide Tables", None, None).unwrap();
        assert_ne!(asked, had);
        assert!(!cat.record(asked).unwrap().unwrap().had);
    }

    /// R13 (F2): a Want by a release group a retired record holds (the owner rejected its copy) names the live record that holds
    /// it, had before not had; the retired one only where no live record holds the group (OQ16).
    #[test]
    fn a_request_names_the_live_record_of_its_group_over_a_retired_one() {
        let cat = Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000141";
        let want = || crate::discography_catalogue::records::record_of_album(&cat, Some(group), "Glass Harbour", "Undertow", None, None).unwrap();
        let holding = |record: i64, how: &str| assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), how)).unwrap());
        let gone = cat.record_for_tests("Undertow", 2);
        holding(gone, "files");
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        assert_eq!(want(), gone, "no live record holds it: the retired one");
        let wanted = cat.record_for_tests("Undertow (asked for)", 0);
        holding(wanted, "link");
        assert_eq!(want(), wanted, "a live one over the retired");
        let back = cat.record_for_tests("Undertow", 2);
        holding(back, "files");
        assert_eq!(want(), back, "had before not had");
    }

    /// 0.18.12's catalogue (FX18), opened by today's: the references' tables there, its records' rows as they were, and a
    /// second opening the same.
    #[test]
    fn the_tables_open_on_a_0_18_catalogue() {
        let d = std::env::temp_dir().join(format!("cratarr-records-0-18-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        crate::discography_catalogue::records::data_0_18(&d).unwrap();
        let file = d.join("catalogue.sqlite");
        let rows = |db: &Connection| -> Vec<(i64, String, Option<i64>)> {
            db.prepare("SELECT id, title, retired_at FROM records ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
        };
        let before = rows(&Connection::open(&file).unwrap());
        assert!(before.len() >= 6, "{before:?}");
        for _ in 0..2 {
            // Its library in use (A3.1: a copy in a library no longer in use is not had).
            let cat = cratarr_catalogue::catalogue::testing::open_with_folders(Some(&file), vec![std::path::PathBuf::from("/music")]).unwrap();
            assert_eq!(rows(&cat.db()), before);
            for table in ["references", "reference_tracks"] {
                assert!(cat.db().prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1").unwrap().exists([table]).unwrap(), "{table}");
            }
            let tide = cat.record(1).unwrap().unwrap();
            assert_eq!((tide.title.as_str(), tide.artist.as_str(), tide.year, tide.had), ("Tide Tables", "Glass Harbour", Some(2012), true));
            let retired = cat.record(6).unwrap().unwrap();
            assert!(retired.retired_at.is_some() && !retired.had, "a retired record keeps its row, and has no track there");
            assert_eq!(cat.record(999).unwrap(), None);
        }
        std::fs::remove_dir_all(&d).ok();
    }

    /// G1: a deluxe edition and the standard one are two records of one release group and one master.
    #[test]
    fn two_records_may_share_a_release_group() {
        let cat = Catalogue::open(None).unwrap();
        let (standard, deluxe) = (record(&cat, "Tide Tables"), record(&cat, "Tide Tables (Deluxe)"));
        for shared in [cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "rg-1"), cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "1000001")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &standard, &shared, "files")).unwrap());
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &deluxe, &shared, "search")).unwrap(), "{shared:?}");
            assert_eq!(cat.subject_of(&shared).unwrap(), [standard.clone(), deluxe.clone()]);
        }
        // Each its own release.
        let (one, two) = (cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r-1"), cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r-2"));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &standard, &one, "files")).unwrap() && cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &deluxe, &two, "files")).unwrap());
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &deluxe, &one, "files")).unwrap(), "a release is one record's: the first keeps it");
        assert_eq!(cat.subject_of(&one).unwrap(), [standard.clone()]);
        assert_eq!(cat.references_of(&deluxe).unwrap().iter().map(|(r, _)| r.kind.as_str()).collect::<Vec<_>>(), ["master", "release", "release-group"]);
    }

    /// A link finds the one subject it names, a record's, an artist's or a label's, and finding it again changes nothing but
    /// for a surer way.
    #[test]
    fn a_reference_finds_its_subject() {
        let cat = Catalogue::open(None).unwrap();
        let (tide, other) = (record(&cat, "Tide Tables"), record(&cat, "Another"));
        let page = cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/tide-tables");
        let artist = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", "00000000-0000-4000-8000-000000000201");
        let label = cratarr_catalogue::catalogue::identity::Ref::new("discogs", "label", "23528");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &tide, &page, "search")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, "ar-4", &artist, "files")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, "la-2", &label, "link")).unwrap());
        assert_eq!(cat.subject_of(&page).unwrap(), [tide.clone()]);
        assert_eq!(cat.subject_of(&artist).unwrap(), ["ar-4"]);
        assert_eq!(cat.subject_of(&label).unwrap(), ["la-2"]);
        assert!(cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://elsewhere.bandcamp.com/album/x")).unwrap().is_empty());
        assert!(cat.subject_of(&cratarr_catalogue::catalogue::identity::Ref::new("discogs", "artist", "23528")).unwrap().is_empty(), "the kind is part of it");

        let how = |subject: &str| cat.references_of(subject).unwrap().into_iter().map(|(r, row)| (r.value, row.how)).collect::<Vec<_>>();
        let first = cat.references_of(&tide).unwrap()[0].1.at;
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &tide, &page, "files")).unwrap();
        assert_eq!(how(&tide), [(page.value.clone(), "files".to_string())], "a surer way");
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &tide, &page, "search")).unwrap();
        assert_eq!(how(&tide), [(page.value.clone(), "files".to_string())], "a guess does not take its place");
        assert_eq!(cat.references_of(&tide).unwrap()[0].1.at, first, "found when it was first found");

        assert!(!cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &other, &page, "search")).unwrap(), "held by another: a guess is no link");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &other, &page, "hand")).unwrap(), "a link pasted by hand names what it names");
        assert_eq!(cat.subject_of(&page).unwrap(), [other.clone()]);
        assert!(how(&tide).is_empty(), "the other let go of it");
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &tide, &page, "files")).unwrap(), "and a file's tag does not take it back");
    }

    /// A list's records found by their references, else by a link of the record's name, else records not had of their own,
    /// credited to the list's artist; read again, the same ones (C47, C48b).
    #[test]
    fn a_listing_finds_its_record_by_a_link_and_is_a_record_not_had_otherwise() {
        let cat = Catalogue::open(None).unwrap();
        let tide = cat.record_for_tests("Tide Tables", 2);
        cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(tide), &cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "2000001"), "search")).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let listing = |title: &str, group: &str, says: &[cratarr_catalogue::catalogue::identity::Ref]| records::Listing {
            title: title.into(),
            artist: "Glass Harbour".into(),
            year: Some(2016),
            kind: Some("album".into()),
            released: Some("2016-09-30".into()),
            genres: vec!["ambient".into()],
            refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group)],
            says: says.to_vec(),
            ..records::Listing::default()
        };
        let list = [listing("Tide Tables", "g1", &[cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", "2000001")]), listing("Deep Water", "g2", &[]), listing("Tide Tables", "g3", &[])];
        let kept = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &list, "link")).unwrap();
        assert_eq!(kept[0], tide, "MusicBrainz's link to the record's Discogs release");
        assert!(kept[1] != tide && kept[2] != tide && kept[1] != kept[2], "a name alone is no link: Tide Tables of another group is a record of its own");
        let deep = cat.record(kept[1]).unwrap().unwrap();
        assert_eq!((deep.title.as_str(), deep.year, deep.kind.as_deref(), deep.had), ("Deep Water", Some(2016), Some("album"), false));
        assert_eq!(cat.record_artists(kept[1]).unwrap(), [artist]);
        assert!(cat.references_of(&ids::record(tide)).unwrap().iter().any(|(r, row)| r.value == "g1" && row.how == "link"), "the record found learns its group");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &list, "link")).unwrap(), kept, "read again: the same records");
    }

    /// Each source's list kept by record, and the count's source: worked out until chosen by hand, then the hand's.
    #[test]
    fn a_records_lists_and_the_one_that_counts_are_kept() {
        let cat = Catalogue::open(None).unwrap();
        let id: i64 = record(&cat, "Tide Tables")[3..].parse().unwrap();
        let track = |position: u32, title: &str, length_ms: Option<i64>, recording: Option<&str>| RefTrack { side: None, disc: 1, position, title: title.into(), length_ms, recording: recording.map(str::to_string) };
        let mb = vec![track(1, "Slack Water", Some(181_000), Some("00000000-0000-4000-8000-000000000301")), track(2, "Neap", None, None)];
        let discogs = vec![track(1, "Slack Water", None, None)];
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, id, "musicbrainz", &mb)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, id, "discogs", &discogs)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, id, "discogs", &mb[..1])).unwrap();
        assert_eq!(cat.reference_tracks(id).unwrap(), [("discogs".to_string(), mb[..1].to_vec()), ("musicbrainz".to_string(), mb.clone())], "read again, the new list");
        assert!(cat.reference_tracks(id + 1).unwrap().is_empty());

        let counts = || cat.record(id).unwrap().map(|r| (r.counting, r.counted_by_hand)).unwrap();
        // VR10, changed by design: nothing is worked out; a count is a hand's pick alone.
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, id, Some("musicbrainz"), false)).unwrap(), "worked out: nothing written");
        assert_eq!(counts(), (None, false));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, id, Some("discogs"), true)).unwrap());
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, id, Some("bandcamp"), false)).unwrap(), "worked out, it never replaces the hand's");
        assert_eq!(counts(), (Some("discogs".to_string()), true));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, id, None, true)).unwrap());
        assert_eq!(counts(), (None, false), "taken back by hand: none, nothing worked out in its place");
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, id, Some("bandcamp"), false)).unwrap());
        assert_eq!(counts(), (None, false));
    }

    /// RT01: a record not had that no list showed and nobody opened for six months is forgotten, with its references, lists and
    /// credits, and leaves a tombstone; one seen or opened since stays, a had one always, and one from before 0.17 (not seen
    /// since) until six months after the first pass; one never seen made since, six months after it was made. Its id is never
    /// given again.
    #[test]
    fn a_record_nobody_touched_for_six_months_is_forgotten() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let had = cat.record_for_tests("Tide Tables", 2);
        cat.db().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", params![had, NOW - 7 * MONTH]).unwrap();
        let (recent, opened, before) = (unseen_for(&cat, "Two Rooms", Some(5)), unseen_for(&cat, "Partial Shore", Some(7)), unseen_for(&cat, "Ferry Lights", None));
        cat.db().execute("UPDATE records SET opened_at = ?2 WHERE id = ?1", params![opened, NOW - MONTH]).unwrap();
        // The last made, so an id given again would be its own.
        let stale = credited(&cat, artist, "Undertow", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000310")]);
        let label = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
        cat.db().execute("INSERT INTO record_labels (record, label, catno, how) VALUES (?1, ?2, 'LT-2', 'listing')", params![stale, label]).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_reference_tracks(cat_tx, stale, "musicbrainz", &[RefTrack { side: None, disc: 1, position: 1, title: "Neap".into(), length_ms: None, recording: None }])).unwrap();
        cat.db().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", params![stale, NOW - 7 * MONTH]).unwrap();

        assert_eq!(forget(&cat), [stale]);
        assert_eq!(cat.forgotten_at(&ids::record(stale)).unwrap(), Some(NOW), "its tombstone");
        assert!(cat.record(stale).unwrap().is_none());
        assert!(cat.references_of(&ids::record(stale)).unwrap().is_empty() && cat.reference_tracks(stale).unwrap().is_empty(), "its references and lists gone");
        assert!(cat.record_artists(stale).unwrap().is_empty() && cat.label_records(label).unwrap().is_empty(), "its credits gone");
        for kept in [had, recent, opened, before] {
            assert!(cat.record(kept).unwrap().is_some() && cat.forgotten_at(&ids::record(kept)).unwrap().is_none(), "{kept} kept");
        }
        // Made a month after the first pass, never seen.
        let since = unseen_for(&cat, "Open Water", None);
        cat.db().execute("UPDATE records SET born = ?2 WHERE id = ?1", params![since, NOW + MONTH]).unwrap();
        assert!(since > stale, "its id never given again");
        let later = cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, NOW + 7 * MONTH, &std::collections::BTreeSet::new())).unwrap();
        assert!(later.contains(&before) && !later.contains(&had), "from before 0.17: six months after the first pass");
        assert!(!later.contains(&since), "made since: six months after it was made");
    }

    /// Z5: a Want opens the record it names, in the transaction that names it, so the forgetting, which gathers the requests that
    /// keep a record before its own transaction, keeps it six months from the Want; a record no one wanted goes.
    #[test]
    fn a_want_opens_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let group = "00000000-0000-4000-8000-000000000315";
        let (wanted, other) = (cat.record_for_tests("Undertow", 0), cat.record_for_tests("Open Water", 0));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(wanted), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "link")).unwrap());
        let before = now();
        cat.db().execute("UPDATE records SET seen_at = ?1 WHERE id IN (?2, ?3)", params![before - 7 * MONTH, wanted, other]).unwrap();
        let w = records::Wanted { group: Some(group.into()), artist: "Glass Harbour".into(), title: "Undertow".into(), ..records::Wanted::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.record_for_request(cat_tx, &w)).unwrap(), wanted);
        let opened: Option<i64> = cat.db().query_row("SELECT opened_at FROM records WHERE id = ?1", [wanted], |r| r.get(0)).unwrap();
        assert!(opened.is_some_and(|at| at >= before), "opened by the Want");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, before + 5 * MONTH, &std::collections::BTreeSet::new())).unwrap(), [other], "kept six months from the Want");
    }

    /// RT01: a reference pasted or chosen by hand keeps its record not had, however long nobody saw it; one a link found does not.
    #[test]
    fn a_hand_reference_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let (pasted, linked) = (unseen_for(&cat, "Undertow", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(pasted), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/undertow"), "hand")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(linked), &cratarr_catalogue::catalogue::identity::Ref::new("bandcamp", "album", "https://glassharbour.bandcamp.com/album/open-water"), "link")).unwrap());
        assert_eq!(forget(&cat), [linked]);
    }

    /// RT01: a count or a check chosen by hand (0.14's "Use this", "Checked by hand") keeps its record not had.
    #[test]
    fn a_choice_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let [counted, checked, other] = ["Undertow", "Open Water", "Two Rooms"].map(|t| unseen_for(&cat, t, Some(7)));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_counting(cat_tx, counted, Some("musicbrainz"), true)).unwrap());
        cat.file().write_blocking(|cat_tx| cat.set_checked_by_hand(cat_tx, checked, true)).unwrap();
        assert_eq!(forget(&cat), [other]);
    }

    /// RT01: a guess confirmed once (0.14's "That's it") keeps its record not had; one never confirmed does not.
    #[test]
    fn a_confirmation_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let (confirmed, guessed) = (unseen_for(&cat, "Undertow", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        for (record, group) in [(confirmed, "00000000-0000-4000-8000-000000000311"), (guessed, "00000000-0000-4000-8000-000000000312")] {
            assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::record(record), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", group), "search")).unwrap());
        }
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.confirm_reference(cat_tx, &ids::record(confirmed), "musicbrainz")).unwrap(), 1);
        assert_eq!(forget(&cat), [guessed]);
    }

    /// RT01, C50: a folder a fetcher placed for a record not had keeps it while the folder is expected.
    #[test]
    fn an_expected_folder_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let (expected, other) = (unseen_for(&cat, "Undertow", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        assert!(cat.file().write_blocking(|cat_tx| cat.expect_record(cat_tx, FolderKey::of_row(1), "soulseek/Glass Harbour - Undertow", expected)).unwrap());
        assert_eq!(forget(&cat), [other]);
    }

    /// RT01: an id from before 0.16 that went to a record (`album_moved`) keeps it: an old link opens it.
    #[test]
    fn a_link_from_before_0_16_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let (moved, other) = (unseen_for(&cat, "Undertow", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        cat.db().execute("INSERT INTO album_moved (old, form, record, folder, rank) VALUES ('5f2b9c', 'id', ?1, 0, 0)", [moved]).unwrap();
        assert_eq!(forget(&cat), [other]);
    }

    /// RT01, OQ16: a retired record ("Was in Music until…") is never forgotten.
    #[test]
    fn a_retired_record_is_never_forgotten() {
        let cat = Catalogue::open(None).unwrap();
        let (retired, other) = (unseen_for(&cat, "Undertow", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [retired]).unwrap();
        assert_eq!(forget(&cat), [other]);
    }

    /// Y12: the records of a Want's names are found by the names each row keeps, as X8 found them by folding every live record:
    /// their artist and title folded; a row renamed found by its new names and no longer by its old; a retired one left out.
    #[test]
    fn a_wants_names_find_their_records_by_the_kept_names() {
        let cat = Catalogue::open(None).unwrap();
        let db = cat.db();
        let made = |artist: &str, title: &str| {
            db.execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, ?2)", params![title, artist]).unwrap();
            db.last_insert_rowid()
        };
        let (a, b, other, gone) = (made("Glass Harbour", "Two Rooms"), made("GLASS-HARBOUR", "Two Rooms!"), made("Glass Harbour", "Open Water"), made("Glass Harbour", "Two Rooms"));
        db.execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [gone]).unwrap();
        let names = records::names_of("glass harbour", "two rooms");
        assert_eq!(records::live_named_in(&db, &names).unwrap(), [a, b], "folded, as the clash folds them; the retired one left out");
        db.execute("UPDATE records SET title = 'Two Rooms' WHERE id = ?1", [other]).unwrap();
        db.execute("UPDATE records SET title = 'Open Water' WHERE id = ?1", [a]).unwrap();
        assert_eq!(records::live_named_in(&db, &names).unwrap(), [b, other], "renamed: by its new names, no longer by its old");
    }

    /// The shared names (X9) as kept: (names, record).
    fn shared_names(cat: &Catalogue) -> Vec<(String, i64)> {
        let db = cat.db();
        let mut st = db.prepare("SELECT names, record FROM shared_name_records ORDER BY names").unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }

    /// RT01, X9: the record a request's shared name names is kept: the next request by that name takes it.
    #[test]
    fn a_shared_name_row_keeps_its_record() {
        let cat = Catalogue::open(None).unwrap();
        let (named, other) = (unseen_for(&cat, "Glass Harbour", Some(7)), unseen_for(&cat, "Open Water", Some(7)));
        cat.db().execute("INSERT INTO shared_name_records (names, record) VALUES ('glass harbour|glass harbour', ?1)", [named]).unwrap();
        assert_eq!(forget(&cat), [other]);
        assert_eq!(shared_names(&cat), [("glass harbour|glass harbour".to_string(), named)]);
    }

    /// RT01, X9: a shared name whose record is gone, however it went, is let go of by the forgetting; a live record's stays.
    #[test]
    fn shared_name_rows_of_gone_records_are_pruned() {
        let cat = Catalogue::open(None).unwrap();
        let live = unseen_for(&cat, "Open Water", Some(1));
        for (names, record) in [("glass harbour|open water", live), ("glass harbour|lost tapes", live + 100)] {
            cat.db().execute("INSERT INTO shared_name_records (names, record) VALUES (?1, ?2)", params![names, record]).unwrap();
        }
        assert!(forget(&cat).is_empty());
        assert_eq!(shared_names(&cat), [("glass harbour|open water".to_string(), live)]);
    }

    /// RT01: a list read sees what it lists (`keep_listing`), read again too, and never makes a record seen earlier than it was;
    /// what was seen is kept from the forgetting.
    #[test]
    fn a_list_read_refreshes_what_it_shows() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).unwrap();
        let group = [("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000313")];
        let read_at = now();
        let listed = credited(&cat, artist, "Undertow", &group);
        let seen_at = || cat.db().query_row("SELECT seen_at FROM records WHERE id = ?1", [listed], |r| r.get::<_, Option<i64>>(0)).unwrap();
        assert!(seen_at().is_some_and(|at| at >= read_at), "a list read: seen now");
        cat.db().execute("UPDATE records SET seen_at = 5 WHERE id = ?1", [listed]).unwrap();
        assert_eq!(credited(&cat, artist, "Undertow", &group), listed, "read again: the same record");
        assert!(seen_at().is_some_and(|at| at >= read_at), "and seen again");
        // Seen later than this read, a month ahead of the real clock (Z7: not the tests' fixed one, which the real clock passes in
        // January 2027): read again, it stays.
        let later = now() + MONTH;
        cat.db().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", params![listed, later]).unwrap();
        assert_eq!(credited(&cat, artist, "Undertow", &group), listed);
        assert_eq!(seen_at(), Some(later), "never seen earlier than it was");
        assert!(cat.file().write_blocking(|cat_tx| cat.forget_quiet(cat_tx, later + 5 * MONTH, &std::collections::BTreeSet::new())).unwrap().is_empty(), "seen five months before: kept");
    }

    /// RT01b: an artist a record credits, a reference pasted by hand or confirmed names, or an id from before 0.16 went to is
    /// kept, and so is one given an id within the day; one with nothing goes, their tombstone written, and their name credited
    /// again is a new artist.
    #[test]
    fn an_artist_a_record_a_hand_or_an_old_id_names_is_kept() {
        let cat = Catalogue::open(None).unwrap();
        let [credited, pasted, confirmed, moved, new, lonely] =
            ["Glass Harbour", "Orbit Lane", "Tape Club", "Kite Theory", "Noor Field", "Paper Lantern"].map(|n| cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, n)).unwrap());
        // Born a month before the tests' clock, whatever the real one says (Z7); `new` within the day, below.
        cat.db().execute("UPDATE artists SET born = ?1", [NOW - MONTH]).unwrap();
        let record = cat.record_for_tests("Tide Tables", 0);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'listing')", params![record, credited]).unwrap();
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::artist(pasted), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", "00000000-0000-4000-8000-000000000401"), "hand")).unwrap());
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &ids::artist(confirmed), &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", "00000000-0000-4000-8000-000000000402"), "search")).unwrap());
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.confirm_reference(cat_tx, &ids::artist(confirmed), "musicbrainz")).unwrap(), 1);
        cat.db().execute("INSERT INTO artist_moved (old, id) VALUES ('ar-5vcUvYmuWJAgyxLXEUmaPz', ?1)", [moved]).unwrap();
        cat.db().execute("UPDATE artists SET born = ?2 WHERE id = ?1", params![new, NOW - 3600]).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, NOW, &std::collections::BTreeSet::new())).unwrap(), [lonely]);
        assert_eq!(cat.forgotten_at(&ids::artist(lonely)).unwrap(), Some(NOW), "their tombstone");
        assert_eq!(cat.artist_of("Paper Lantern").unwrap(), None, "their row gone");
        assert!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Paper Lantern")).unwrap() > lonely, "named again: a new id, never theirs");
    }

    /// Air's MusicBrainz id in T7's tests.
    const AIR_ID: &str = "00000000-0000-4000-8000-000000000701";

    /// T7's shape (the review of run 10, finding 7): the library's "Air", credited on a had record where `air_had`; "Air (2)", made as
    /// a card's open makes them (G7: not sure, so a new artist of the name), holding Air's id found `how`, credited on two records
    /// their list made and, where `theirs_had`, on a had record. Air and Air (2).
    fn air_and_air_2(cat: &Catalogue, reference: &cratarr_catalogue::catalogue::identity::Ref, air_had: bool, how: &str, theirs_had: bool) -> (i64, i64) {
        let credit = |record: i64, artist: i64| {
            cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![record, artist]).unwrap();
        };
        let air = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Air")).unwrap();
        if air_had {
            credit(cat.record_for_tests("Moon Safari", 2), air);
        }
        let second = cat.file().write_blocking(|cat_tx| cat.artist_by_reference(cat_tx, reference, "Air", how, false)).unwrap();
        assert_ne!(second, air, "not sure: Air (2)");
        let listing = |title: &str| records::Listing { title: title.into(), artist: "Air".into(), kind: Some("album".into()), ..records::Listing::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(second)), &[listing("Talkie Walkie"), listing("Pocket Symphony")], "link")).unwrap().len(), 2);
        if theirs_had {
            credit(cat.record_for_tests("Le Voyage Dans La Lune", 2), second);
        }
        (air, second)
    }

    /// The monthly read's put of the id it found by the artist's name (`discover::read_one`'s `set_reference`, `search`), as it ends.
    fn monthly_read(cat: &Catalogue, artist: i64, reference: &cratarr_catalogue::catalogue::identity::Ref) -> records::Put {
        let mut db = cat.db();
        let tx = db.transaction().unwrap();
        let put = records::put_reference(&tx, &ids::artist(artist), reference, "search", NOW, false).unwrap();
        tx.commit().unwrap();
        put
    }

    /// Who holds a reference, and how each found it.
    fn holders_of(cat: &Catalogue, r: &cratarr_catalogue::catalogue::identity::Ref) -> Vec<(String, String)> {
        let db = cat.db();
        let mut st = db.prepare("SELECT subject, how FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 ORDER BY subject").unwrap();
        st.query_map(params![r.source, r.kind, r.value], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }

    /// T7.1 (the review of run 10, finding 7), changed by design by A2.1.3 (a name match never moves an id between artists of one
    /// name): the monthly read finds the library's "Air" by their name, and Air's id is held by "Air (2)" (a card's open, G7) by
    /// `search` with no had record. Refused (`Put::Held`): one artist holds the id, Air (2), with the records their list made.
    #[test]
    fn a_cards_artist_is_the_library_artist_where_the_name_is_sure() {
        let cat = Catalogue::open(None).unwrap();
        let reference = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", AIR_ID);
        let (air, second) = air_and_air_2(&cat, &reference, true, "search", false);
        let listed: Vec<(i64, String)> = credits_of(&cat, second);
        assert!(listed.len() == 2 && listed.iter().all(|(_, how)| how == "listing"), "two listing credits: {listed:?}");
        let air_credits = credits_of(&cat, air);
        assert_eq!(monthly_read(&cat, air, &reference), records::Put::Held);
        assert_eq!(holders_of(&cat, &reference), [(ids::artist(second), "search".to_string())], "Air (2) holds it, alone");
        assert_eq!(credits_of(&cat, second), listed, "Air (2)'s listing credits stay");
        assert_eq!(credits_of(&cat, air), air_credits, "nothing moves to Air");
    }

    /// T7.2: the monthly read takes nothing where "Air (2)" is credited on a had record, or holds the id by hand or by their files;
    /// nor (T7's default) for a library "Air" with no had record of their own. `Put::Held` each time, and nothing moves.
    #[test]
    fn an_id_held_by_an_artist_with_a_had_record_stays() {
        let cases = [
            ("Air (2) credited on a had record", true, "search", true),
            ("held by hand", true, "hand", false),
            ("held by their files", true, "files", false),
            ("Air with no had record", false, "search", false),
        ];
        for (case, air_had, how, theirs_had) in cases {
            let cat = Catalogue::open(None).unwrap();
            let reference = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", AIR_ID);
            let (air, second) = air_and_air_2(&cat, &reference, air_had, how, theirs_had);
            let before = (credits_of(&cat, air), credits_of(&cat, second));
            assert_eq!(monthly_read(&cat, air, &reference), records::Put::Held, "{case}");
            assert_eq!(holders_of(&cat, &reference), [(ids::artist(second), how.to_string())], "{case}: still Air (2)'s");
            assert_eq!((credits_of(&cat, air), credits_of(&cat, second)), before, "{case}: nothing moves");
        }
    }

    // ---- F2: an album read from an artist's own list joins the record of its names

    /// The live records (merged into none): a row joined to a had record keeps a record of its own, merged into it (F2.9-hand).
    fn records_count(cat: &Catalogue) -> i64 {
        cat.db().query_row("SELECT count(*) FROM records WHERE merged_into IS NULL", [], |r| r.get(0)).unwrap()
    }

    /// F2.3 (X8): a name several albums share joins nothing. (a) Two records not had "Orbital" (1991, 1993): Bandcamp's row is a
    /// record of its own. (b) One MusicBrainz list naming two "Orbital" beside an untagged had "Orbital": the list's own rows count,
    /// so neither joins it and it holds no group. (c) "Two Rooms" and "Two Rooms EP": one key, two albums; Bandcamp's "Two Rooms"
    /// joins neither. (d) One Bandcamp list naming "Answered" and "Answered EP" beside "Answered": neither row joins. (e) An untagged
    /// had "Kyverdale Road" and a record not had of it are one album (U2): Bandcamp's row joins the had one, had first. (f) "EP"
    /// alone, an empty key, joins nothing. Never a record holding two release groups.
    #[test]
    fn a_name_several_albums_share_joins_nothing() {
        const G1: &str = "00000000-0000-4000-8000-000000002301";
        const G2: &str = "00000000-0000-4000-8000-000000002302";
        const P1: &str = "https://kitetheory.bandcamp.com/album/answered";
        const P2: &str = "https://kitetheory.bandcamp.com/album/answered-ep";
        let fresh = || {
            let cat = Catalogue::open(None).unwrap();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            (cat, artist)
        };
        let paged = |cat: &Catalogue, record: i64| refs_held(cat, record).iter().any(|(s, ..)| s == "bandcamp");
        // (a)
        let (cat, artist) = fresh();
        let first = kept_as_theirs(&cat, artist, &[records::Listing { year: Some(1991), ..their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", G1)]) }])[0];
        let second = kept_as_theirs(&cat, artist, &[records::Listing { year: Some(1993), ..their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", G2)]) }])[0];
        assert_ne!(first, second, "(a) two albums");
        let page = kept_as_theirs(&cat, artist, &[their_row("Orbital", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/orbital")])])[0];
        assert!(![first, second].contains(&page), "(a) a record of its own");
        assert!(!paged(&cat, first) && !paged(&cat, second), "(a) neither holds the page");
        assert!(two_of_a_kind(&cat).is_empty(), "(a)");
        // (b)
        let (cat, artist) = fresh();
        let owned = had_by(&cat, artist, "Orbital");
        let rows = kept_as_theirs(&cat, artist, &[their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", G1)]), their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", G2)])]);
        assert!(!rows.contains(&owned) && rows[0] != rows[1], "(b) two records not had made: {rows:?}");
        assert!(refs_held(&cat, owned).is_empty(), "(b) the had record holds no group");
        assert!(two_of_a_kind(&cat).is_empty(), "(b)");
        // (c)
        let (cat, artist) = fresh();
        let rooms = kept_as_theirs(&cat, artist, &[their_row("Two Rooms", Some("album"), &[("musicbrainz", "release-group", G1)])])[0];
        let ep = kept_as_theirs(&cat, artist, &[their_row("Two Rooms EP", Some("ep"), &[("musicbrainz", "release-group", G2)])])[0];
        assert_ne!(rooms, ep, "(c) two albums of one key");
        let page = kept_as_theirs(&cat, artist, &[their_row("Two Rooms", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/two-rooms")])])[0];
        assert!(![rooms, ep].contains(&page) && !paged(&cat, rooms) && !paged(&cat, ep), "(c) joins neither");
        assert!(two_of_a_kind(&cat).is_empty(), "(c)");
        // (d)
        let (cat, artist) = fresh();
        let answered = kept_as_theirs(&cat, artist, &[their_row("Answered", Some("ep"), &[("musicbrainz", "release-group", G1)])])[0];
        let pages = kept_as_theirs(&cat, artist, &[their_row("Answered", None, &[("bandcamp", "album", P1)]), their_row("Answered EP", None, &[("bandcamp", "album", P2)])]);
        assert!(!pages.contains(&answered) && pages[0] != pages[1], "(d) two rows of one name in one list: neither joins");
        assert!(!paged(&cat, answered), "(d)");
        // (e)
        let (cat, artist) = fresh();
        let listed = kept_as_theirs(&cat, artist, &[their_row("Kyverdale Road", Some("album"), &[("musicbrainz", "release-group", G1)])])[0];
        let owned = had_by(&cat, artist, "Kyverdale Road");
        let page = kept_as_theirs(&cat, artist, &[their_row("Kyverdale Road", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/kyverdale-road")])])[0];
        assert_eq!(end_of(&cat, page), owned, "(e) one album (U2): the had record, had first");
        assert!(paged(&cat, owned) && !paged(&cat, listed), "(e) the page on the had record alone");
        assert!(two_of_a_kind(&cat).is_empty(), "(e)");
        // (f)
        let (cat, artist) = fresh();
        let bare = kept_as_theirs(&cat, artist, &[their_row("EP", Some("ep"), &[("musicbrainz", "release-group", G1)])])[0];
        let page = kept_as_theirs(&cat, artist, &[their_row("LP", None, &[("bandcamp", "album", P1)])])[0];
        assert_ne!(page, bare, "(f) an empty key matches nothing");
    }

    /// F2.4: beside "Night Walks" (its group, its page, Discogs' master 3002), a row of its name that another group, another page or
    /// another master contradicts, a single's row (U2's kind class), and a row of another artist of the same name (C55) each make a
    /// record of their own, credited to their list's artist; "Night Walks" holds nothing new. Never a record holding two values of
    /// one identifying kind, nor a join across artists by name.
    #[test]
    fn what_contradicts_or_is_another_class_or_artist_stays_two() {
        const G1: &str = "00000000-0000-4000-8000-000000002401";
        let cases = [
            ("another release group", their_row("Night Walks", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000002402")]), false),
            ("another page", their_row("Night Walks", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks-2")]), false),
            ("another master", their_row("Night Walks", None, &[("discogs", "master", "3001")]), false),
            ("a single", their_row("Night Walks", Some("single"), &[("discogs", "release", "5001")]), false),
            ("another artist of the name", their_row("Night Walks", None, &[("bandcamp", "album", "https://kitetheory2.bandcamp.com/album/night-walks")]), true),
        ];
        for (case, row, apart) in cases {
            let cat = Catalogue::open(None).unwrap();
            let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
            let refs = [("musicbrainz", "release-group", G1), ("bandcamp", "album", "https://kitetheory.bandcamp.com/album/night-walks"), ("discogs", "master", "3002")];
            let walks = kept_as_theirs(&cat, artist, &[their_row("Night Walks", Some("album"), &refs)])[0];
            let held = refs_held(&cat, walks);
            let lister = if apart { cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Kite Theory")).unwrap() } else { artist };
            assert_ne!(lister == artist, apart, "{case}");
            let made = kept_as_theirs(&cat, lister, &[row])[0];
            assert_ne!(made, walks, "{case}: a record of its own");
            assert_eq!(refs_held(&cat, walks), held, "{case}: Night Walks holds nothing new");
            assert_eq!(cat.record_artists(made).unwrap(), [lister], "{case}: credited to its list's artist");
            assert!(two_of_a_kind(&cat).is_empty(), "{case}");
        }
    }

    /// F2.9 (the had rule): MusicBrainz's row of an untagged had record's names joins it: its group on the had record (how `link`),
    /// no record not had made, nothing on the missing list, its title and count as they were. The had rule's names clause is
    /// unchanged: a record not had "Kyverdale Road EP" made otherwise is not held by it. Never a row's group on a had record where X8
    /// counts several albums.
    #[test]
    fn a_list_row_joins_a_had_record_of_its_names() {
        const G: &str = "00000000-0000-4000-8000-000000002501";
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let owned = had_by(&cat, artist, "Kyverdale Road");
        let before = records_count(&cat);
        let joined = kept_as_theirs(&cat, artist, &[their_row("Kyverdale Road", Some("album"), &[("musicbrainz", "release-group", G)])])[0];
        assert_eq!(end_of(&cat, joined), owned, "joined the had record: the row's record answers as it");
        assert_eq!(records_count(&cat), before, "no record not had made");
        let how: Vec<(String, String)> = cat.references_of(&ids::record(owned)).unwrap().into_iter().map(|(r, row)| (r.value, row.how)).collect();
        assert_eq!(how, [(G.to_string(), "link".to_string())], "its group, found how link, never files");
        assert_eq!(cat.record(owned).unwrap().unwrap().counting, None, "nothing counts by the joined reference");
        assert!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().is_empty(), "not on the missing list");
        // Staging's had halves: Bandcamp's row of a had album joins it, and MusicBrainz's after it; Bandcamp's of the one MusicBrainz's
        // joined, too. None made, none on the missing list.
        let fourth = had_by(&cat, artist, "Fourth: The Golden Eagle");
        let pages = kept_as_theirs(
            &cat,
            artist,
            &[
                their_row("Fourth: The Golden Eagle", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/fourth-the-golden-eagle")]),
                their_row("Kyverdale Road", None, &[("bandcamp", "album", "https://kitetheory.bandcamp.com/album/kyverdale-road")]),
            ],
        );
        assert_eq!(pages.iter().map(|p| end_of(&cat, *p)).collect::<Vec<_>>(), [fourth, owned], "Bandcamp's rows join the had albums");
        let after = kept_as_theirs(&cat, artist, &[their_row("Fourth The Golden Eagle", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000002505")])])[0];
        assert_eq!(end_of(&cat, after), fourth, "and MusicBrainz's after");
        assert_eq!(records_count(&cat), before + 1, "none made");
        assert!(cat.missing_of(ArtistId::from_raw(artist)).unwrap().is_empty(), "none on the missing list");
        let row = cat.record(owned).unwrap().unwrap();
        assert_eq!((row.title.as_str(), row.counting), ("Kyverdale Road", None), "its title kept; nothing counts by the joined reference");
        let ep = cat.record_for_tests("Kyverdale Road EP", 0);
        cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [ep]).unwrap();
        assert_eq!(cat.requested(&[ep]).unwrap()[&ep].holder, None, "the had rule's names: exact folded names, as before");
        // Three albums of a name (X8): the had "Orbital" takes no group.
        let first = kept_as_theirs(&cat, artist, &[their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000002502")])])[0];
        let second = kept_as_theirs(&cat, artist, &[their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000002503")])])[0];
        let orbital = had_by(&cat, artist, "Orbital");
        let third = kept_as_theirs(&cat, artist, &[their_row("Orbital", Some("album"), &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000002504")])])[0];
        assert!(![first, second, orbital].contains(&third), "a record of its own");
        assert!(refs_held(&cat, orbital).is_empty(), "the had record takes no group");
    }

    /// A2.1.3: Kite Theory #1 (no MusicBrainz id, a had record) and #2 (opened from Beyond, B by `search`, three records their list
    /// made). The monthly re-read finds B by #1's name, a sure match: refused, B stays #2's with their records. (Changed by design:
    /// T7 no longer takes a `search` id from another artist of the same name.) An open from Beyond of B is #2.
    #[test]
    fn a_name_match_never_takes_an_id_from_an_artist_of_the_same_name() {
        let cat = Catalogue::open(None).unwrap();
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let had = cat.record_for_tests("Moon", 2);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![had, first]).unwrap();
        let (second, listed) = beyond_kite(&cat, ID_B);
        let before = credits_of(&cat, second);
        let reference = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_B);
        assert_eq!(monthly_read(&cat, first, &reference), records::Put::Held, "refused");
        assert_eq!(holders_of(&cat, &reference), [(ids::artist(second), "search".to_string())], "B stays #2's");
        assert_eq!(credits_of(&cat, second), before, "#2's credits stay");
        assert!(credits_of(&cat, first).iter().all(|(r, _)| !listed.contains(r)), "#1 is given none of #2's records");
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.artist_by_reference(cat_tx, &reference, "Kite Theory", "search", true)).unwrap(), second, "an open from Beyond of B is #2");
        // Another name's artist is no namesake: T7 still takes an id held by `search` for an artist with a had record.
        let air = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Air")).unwrap();
        let had = cat.record_for_tests("Moon Safari", 2);
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![had, air]).unwrap();
        let other = cat.file().write_blocking(|cat_tx| cat.artist_by_reference(cat_tx, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_C), "Air Band", "search", false)).unwrap();
        assert_eq!(monthly_read(&cat, air, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "artist", ID_C)), records::Put::Kept(vec![ids::artist(other)]), "of another name: T7 as before");
    }

    /// F15.3 (a pin, 0100): records not had "Two Rooms" (group G1) and "Two Rooms (Deluxe)" (group G2), both linking master 5000003: the
    /// a list of the master keeps them two.
    #[test]
    fn two_groups_sharing_a_master_stay_two() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let one = kites(&cat, kite, "Two Rooms", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000f31"), ("discogs", "master", "5000003")]);
        let two = kites(&cat, kite, "Two Rooms (Deluxe)", &[("musicbrainz", "release-group", "00000000-0000-4000-8000-000000000f32"), ("discogs", "master", "5000003")]);
        let row = records::Listing { title: "Two Rooms".into(), artist: "Kite Theory".into(), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000003")], ..records::Listing::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(kite)), &[row], "link")).unwrap();
        for r in [one, two] {
            assert_eq!(cat.record(r).unwrap().unwrap().id, r, "never two release groups on one record");
        }
    }

    // ---- A3.1: only a present copy is had

    /// A3.1.1: a record whose one copy's files went (deleted outside Cratarr: `gone_at`, its tracks within their day) and one whose one
    /// copy sits in a parked library (a negative folder) are not had: `requested` and `record` say so, and both stand in their artist's
    /// list of records not in the library (`missing_of`); a copy there, in a library in use, is had. Never a copy no one can play
    /// counted as had.
    #[test]
    fn a_copy_gone_or_parked_is_not_had() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let made = |title: &str, release: &str, folder: i64| -> i64 {
            let row = records::Listing { title: title.into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release)], ..records::Listing::default() };
            let record = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0];
            for n in 1..=2 {
                cat.db().execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, n]).unwrap();
            }
            cat.copy_for_tests(record, FolderKey::of_row(folder));
            record
        };
        let (gone, parked, there) = (made("Gone Copy", "3600501", 0), made("Parked Copy", "3600502", -1), made("Copy There", "3600503", 0));
        cat.db().execute("UPDATE files SET gone_at = ?2 WHERE track IN (SELECT id FROM tracks WHERE record = ?1)", params![gone, now()]).unwrap();
        let q = cat.requested(&[gone, parked, there]).unwrap();
        assert_eq!((q[&gone].row.had, q[&parked].row.had, q[&there].row.had), (false, false, true), "gone, parked, there");
        assert!(!cat.record(gone).unwrap().unwrap().had && !cat.record(parked).unwrap().unwrap().had);
        let mut missing: Vec<String> = cat.missing_of(ArtistId::from_raw(artist)).unwrap().into_iter().map(|q| q.row.title).collect();
        missing.sort();
        assert_eq!(missing, ["Gone Copy", "Parked Copy"], "listed as not in the library");
    }

    /// A3.1.2 (K3: a behavior fixture): a copy whose files went and one in a parked library count as had nowhere a had reader asks,
    /// a copy there does: `live_had` and `live_had_of`, a holder's present tracks and copies (`holding_in`), and Discover's missing
    /// list (`missing_everywhere`), beside A3.1.1's `requested`, `record` and `missing_of`.
    #[test]
    fn a_copy_gone_or_parked_is_had_nowhere() {
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let made = |title: &str, release: &str, folder: i64| -> i64 {
            let row = records::Listing { title: title.into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release)], ..records::Listing::default() };
            let record = cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(artist)), &[row], "link")).unwrap()[0];
            for n in 1..=2 {
                cat.db().execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, n]).unwrap();
            }
            cat.copy_for_tests(record, FolderKey::of_row(folder));
            record
        };
        let (gone, parked, there) = (made("Gone Copy", "3600511", 0), made("Parked Copy", "3600512", -1), made("Copy There", "3600513", 0));
        cat.db().execute("UPDATE files SET gone_at = ?2 WHERE track IN (SELECT id FROM tracks WHERE record = ?1)", params![gone, now()]).unwrap();
        {
            let db = cat.db();
            let had = |r: i64| records::live_had(&db, r).unwrap();
            assert_eq!((had(gone), had(parked), had(there)), (false, false, true), "live_had: gone, parked, there");
            assert_eq!(records::live_had_of(&db, &[gone, parked, there]).unwrap(), std::collections::HashSet::from([there]), "live_had_of");
            let held = |r: i64| {
                let (copies, present, _) = records::holding_in(&db, r, r).unwrap();
                (copies.iter().map(|(_, n)| *n).sum::<usize>(), present)
            };
            assert_eq!((held(gone), held(parked), held(there)), ((0, 0), (0, 0), (2, 2)), "holding_in: copies' tracks and present tracks");
        }
        let (rows, _) = cat.missing_everywhere().unwrap();
        let mut missing: Vec<&str> = rows.iter().map(|(_, q)| q.title()).collect();
        missing.sort_unstable();
        assert_eq!(missing, ["Gone Copy", "Parked Copy"], "missing_everywhere");
    }

    /// A3.1.2 (K3: checked on the statements themselves, not their text): a request's name lookups (`request_record_in`) and a
    /// build's `wanted_record` read had as present files: each one's statements read a file's `folder`,
    /// `gone_at` and `trashed` (`PRESENT_F`), as SQLite prepares them under the catalogue's fence.
    #[test]
    fn had_reads_present_files_alone() {
        let cat = Catalogue::open(None).unwrap();
        let record = cat.record_for_tests("Harbour Sessions", 2);
        let present = ["files.folder", "files.gone_at", "files.trashed"];
        let reads = |what: &str, part: &dyn Fn(&Catalogue)| {
            let fence = cat.fence_for_tests(cratarr_core::db::fence::Fence::default());
            part(&cat);
            let seen = fence.seen();
            drop(fence);
            for column in present {
                assert!(seen.columns.contains(column), "{what}: had read without {column}: {seen:?}");
            }
        };
        let in_tx = |cat: &Catalogue, f: &dyn Fn(&rusqlite::Transaction)| {
            let mut db = cat.db();
            let tx = db.transaction().unwrap();
            f(&tx);
            // Read, never kept.
            drop(tx);
        };
        reads("request_record_in", &|cat| {
            in_tx(cat, &|tx| {
                let w = records::Wanted { artist: "Glass Harbour".into(), title: "Harbour Sessions".into(), ..records::Wanted::default() };
                records::request_record_in(tx, &w, 1).unwrap();
            });
        });
        reads("wanted_record", &|cat| {
            in_tx(cat, &|tx| {
                records::wanted_record(tx, &cratarr_catalogue::catalogue_ext::served::AlbumCopy::default(), Some(record), &mut None).unwrap();
            });
        });
    }
}

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod bandcamp_testing {

    /// `shown_all_if`: `shown_all`, Bandcamp switched `on` or not.
    pub fn shown_all_if<'a>(cat: &dyn cratarr_core::serve::pages::BandcampPages, pages: impl IntoIterator<Item = &'a mut Option<String>>, on: bool) {
        cratarr_outside::bandcamp::shown_all_if(cat, pages, on)
    }
}

#[cfg(test)]
mod bandcamp_tests {
    /// CN4: an answer's pages, at one read: a page read with nothing to hear is not shown (its normal form, whatever the answer
    /// carries); one with a track to hear, or never read, is. G1: none at all while Bandcamp is switched off.
    #[test]
    fn a_page_read_with_nothing_to_hear_is_not_shown() {
        let cat = cratarr_store::catalogue::Catalogue::open(None).unwrap();
        let (silent, heard, unread) = ("https://quay.bandcamp.com/album/silent", "https://quay.bandcamp.com/album/heard", "https://quay.bandcamp.com/album/unread");
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, silent, 0, 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, heard, 2, 1)).unwrap();
        let mut pages = [Some(format!("{silent}?from=discover")), Some(heard.to_string()), Some(unread.to_string()), None];
        crate::discography_catalogue::testing::shown_all_if(&crate::discography_catalogue::bandcamp_pages::Pages(&cat), pages.iter_mut(), true);
        assert_eq!(pages, [None, Some(heard.to_string()), Some(unread.to_string()), None]);
        let mut off = [Some(heard.to_string())];
        crate::discography_catalogue::testing::shown_all_if(&crate::discography_catalogue::bandcamp_pages::Pages(&cat), off.iter_mut(), false);
        assert_eq!(off, [None], "switched off");
    }

    use crate::discography_catalogue::CatalogueBandcampPages;
}

#[cfg(test)]
mod changed_files {
    use cratarr_catalogue::catalogue::changed_files::testing::cat;
    use crate::discography_catalogue::CatalogueRecordRows;

    /// S4.14 (red first, from production's catalogue: 57 tracks with no record and no file): a track no present file holds leaves
    /// nothing unsettled for a build to give; one a file holds does, as does one back from retirement.
    #[test]
    fn a_track_no_file_holds_leaves_nothing_unsettled() {
        let cat = cat();
        cat.db().execute_batch("INSERT INTO tracks (id, born) VALUES (1, 0); INSERT INTO files (folder, rel, size, mtime, state, track) VALUES (0, 'gone.flac', 1, 1, 1, 1);").unwrap();
        cat.db().execute_batch("UPDATE files SET gone_at = 5 WHERE rel = 'gone.flac'").unwrap();
        assert!(cat.records_unsettled(), "as before: any track with no record");
        assert!(!cat.records_unsettled_held(), "its file gone: no copy's, nothing a build can give");
        cat.db().execute_batch("INSERT INTO tracks (id, born) VALUES (2, 0); INSERT INTO files (folder, rel, size, mtime, state, track) VALUES (0, 'here.flac', 1, 1, 1, 2);").unwrap();
        assert!(cat.records_unsettled_held(), "a file holds it: unsettled");
        cat.db().execute_batch("INSERT INTO records (id, born) VALUES (9, 0); UPDATE tracks SET record = 9 WHERE id = 2;").unwrap();
        assert!(!cat.records_unsettled_held(), "given its record: settled");
    }
}
