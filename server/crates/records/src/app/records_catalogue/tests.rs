//! The tests of records's methods on the catalogue, moved with them.

#[cfg(test)]
mod credits_tests {
    use super::super::*;
    use cratarr_store::catalogue::credits::testing::library;
    use cratarr_store::catalogue::credits::testing::record;
    use cratarr_discography::discography_catalogue::testing::said;
    use cratarr_store::catalogue::credits::testing::MUSIC;
    use cratarr_catalogue::catalogue::credits::CreditRow;
    use crate::app::records_catalogue::RecordsCatalogue;
    use cratarr_discography::discography_catalogue::{CatalogueCredits, CatalogueRecordRows};

    /// CRED.19 (the read's half, through F54's `credit_parts`): a role value splits only where the files or a source name each
    /// person. Track 1's COMPOSER "Kerys Lae & Yann Tiersen", no source naming the composers: one name-only credit (a); track 2's
    /// "Kerys Lae / Yann Tiersen" (the library's spaced slash): two (c); track 3's "Kerys Lae & Yann Tiersen" with MusicBrainz's work
    /// composers Kerys Lae and Yann Tiersen by id, their names joined the files' value: two, by MusicBrainz's ids (b); track 4's
    /// PERFORMER "Carlos Niño & Friends (percussion)": one performer, percussion, "Friends" no person (d). Never a credit cut on a bare
    /// "&"; never a split list of CRED's own. Red first: role values are kept as written, so (c) is one name and (b) stays one beside
    /// MusicBrainz's two.
    #[test]
    fn role_credits_split_by_f54_alone_in_the_read() {
        let cat = Catalogue::open(None).unwrap();
        let record = {
            let db = cat.db();
            db.execute("INSERT INTO records (born, title, artist) VALUES (1, 'ALL', 'Yann Tiersen')", []).unwrap();
            let record = db.last_insert_rowid();
            let roles = [("composer", "Kerys Lae & Yann Tiersen"), ("composer", "Kerys Lae / Yann Tiersen"), ("composer", "Kerys Lae & Yann Tiersen"), ("performer", "Carlos Niño & Friends (percussion)")];
            for (t, (role, value)) in roles.iter().enumerate() {
                let t = t as u32 + 1;
                db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, t]).unwrap();
                let track = db.last_insert_rowid();
                let rel = format!("all/{t:02}.flac");
                db.execute("INSERT INTO files (folder, rel, size, mtime, track, duration_ms, state) VALUES (0, ?1, 1, 1, ?2, 200000, 1)", params![rel, track]).unwrap();
                for (i, (name, value)) in [("title", format!("Track {t}")), ("tracknumber", t.to_string()), (*role, value.to_string())].iter().enumerate() {
                    db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, ?2, ?3, ?3, ?4)", params![rel, i as i64, name, value]).unwrap();
                }
            }
            record
        };
        let composer = |id: &str, name: &str| CreditRow { track: vec![(1, 3)], person: Some(id.into()), name: name.into(), word: "composer".into(), ..Default::default() };
        cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", "release:all", Some(&[composer("mb-kl", "Kerys Lae"), composer("mb-yt", "Yann Tiersen")]), false, 1)).unwrap();
        let c = cat.credits_read(record, &library).unwrap();
        let roles = cratarr_domain::credits::credits_of(&c.said, &c.here, &c.all);
        let people = |role: &str| -> Vec<(String, Option<Vec<u32>>, bool)> {
            roles.iter().filter(|r| r.role == role).flat_map(|r| r.people.iter()).map(|p| (p.name.clone(), p.tracks.clone(), p.person.is_some())).collect()
        };
        let composers = people("composer");
        assert!(composers.contains(&("Kerys Lae & Yann Tiersen".to_string(), Some(vec![1]), false)), "(a) one name-only credit on track 1 alone: {composers:?}");
        assert!(!composers.iter().any(|(n, _, _)| n.contains('/')), "(c) never the slash value whole: {composers:?}");
        for name in ["Kerys Lae", "Yann Tiersen"] {
            let one: Vec<&(String, Option<Vec<u32>>, bool)> = composers.iter().filter(|(n, _, _)| n == name).collect();
            assert_eq!(one.len(), 1, "{name}: one credit: {composers:?}");
            assert_eq!((one[0].1.clone(), one[0].2), (Some(vec![2, 3]), true), "(b), (c) {name}: tracks 2 and 3, by MusicBrainz's id: {composers:?}");
        }
        let performers = people("performer");
        assert_eq!(performers.iter().map(|(n, _, _)| n.as_str()).collect::<Vec<_>>(), ["Carlos Niño & Friends"], "(d) one performer, never \"Friends\"");
    }

    /// CRED.22 (kind 8), the limits a record's read holds: a box set of 3 discs and 60 tracks, MusicBrainz naming 140 players on each
    /// recording, a Discogs credit on "1 to 60" placed through its kept list, a COMPOSER of 193 characters. The answer's credits come
    /// grouped, each person once per role and detail, on every track with no tracks named ("1 to 60" reads as all of them), the long
    /// name kept whole as the files' words (its spaced slash two people's since CRED.19 (c)). One read: `credits_read` is one reader's
    /// transaction of a fixed set of queries, whatever
    /// the tracks or the people (by its shape: the store counts no statements). Never a name cut short in the store.
    #[test]
    fn a_records_credits_come_in_one_read() {
        let cat = Catalogue::open(None).unwrap();
        let long = format!("{} / Yann Tiersen", "Kerys Lae ".repeat(18).trim());
        assert!(long.len() >= 193);
        let record = {
            let db = cat.db();
            db.execute("INSERT INTO records (born, title, artist) VALUES (1, 'Box', 'Royal Concertgebouw Orchestra')", []).unwrap();
            let record = db.last_insert_rowid();
            for disc in 1..=3u32 {
                for t in 1..=20u32 {
                    db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, ?2, ?3)", params![record, disc, t]).unwrap();
                    let track = db.last_insert_rowid();
                    let rel = format!("box/{disc}-{t:02}.flac");
                    db.execute("INSERT INTO files (folder, rel, size, mtime, track, duration_ms, state) VALUES (0, ?1, 1, 1, ?2, 200000, 1)", params![rel, track]).unwrap();
                    for (i, (name, value)) in [("title", format!("Part {disc}.{t}")), ("tracknumber", t.to_string()), ("discnumber", disc.to_string()), ("composer", long.clone())].iter().enumerate() {
                        db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (0, ?1, ?2, ?3, ?3, ?4)", params![rel, i as i64, name, value]).unwrap();
                    }
                }
            }
            let tracks: Vec<serde_json::Value> =
                (1..=3u32).flat_map(|d| (1..=20u32).map(move |t| serde_json::json!({ "disc": 1, "position": (d - 1) * 20 + t, "title": format!("Part {d}.{t}"), "length_ms": 200_000 }))).collect();
            db.execute("INSERT INTO reference_tracks (record, source, kind, value, tracks, at) VALUES (?1, 'discogs', 'release', '4510', ?2, 1)", params![record, serde_json::Value::Array(tracks).to_string()]).unwrap();
            record
        };
        let players: Vec<CreditRow> = (1..=3u32)
            .flat_map(|d| (1..=20u32).map(move |t| (d, t)))
            .flat_map(|(d, t)| (0..140).map(move |p| CreditRow { track: vec![(d, t)], person: Some(format!("p{p}")), name: format!("Player {p}"), word: "instrument".into(), attributes: vec!["violin".into()], ..Default::default() }))
            .collect();
        cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", "release:box", Some(&players), false, 1)).unwrap();
        let all: Vec<(u32, u32)> = (1..=60).map(|p| (1, p)).collect();
        cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "discogs", "release:4510", Some(&[CreditRow { track: all, tracks_said: Some("1 to 60".into()), person: Some("9".into()), name: "Bernard Haitink".into(), word: "Conductor".into(), ..Default::default() }]), false, 1)).unwrap();
        let c = cat.credits_read(record, &library).unwrap();
        assert_eq!(c.all.len(), 60);
        let roles = cratarr_domain::credits::credits_of(&c.said, &c.here, &c.all);
        let performers = roles.iter().find(|r| r.role == "performer").expect("the players");
        assert_eq!(performers.people.len(), 140, "each player once, grouped");
        assert!(performers.people.iter().all(|p| p.tracks.is_none() && p.detail.as_deref() == Some("violin")), "on every track: no tracks named");
        let conductor = roles.iter().find(|r| r.role == "conductor").expect("the conductor");
        assert!(conductor.people[0].tracks.is_none() && conductor.people[0].at.is_none(), "\"1 to 60\" reads as all of them: {:?}", conductor.people[0]);
        let composer = roles.iter().find(|r| r.role == "composer").expect("the long composer value");
        // Changed by design (CRED.19 (c), DC3a 3a-1): the library's spaced slash names two composers; the long one kept whole.
        let (first, second) = long.split_once(" / ").unwrap();
        assert_eq!(composer.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), [first, second], "the long name kept whole as the files' words");
    }

    /// Whether the record is owed to the change log now; the owed rows let go of after (as the served library's check moves them).
    fn owed(cat: &Catalogue, record: i64) -> bool {
        let db = cat.db();
        let n: i64 = db.query_row("SELECT count(*) FROM record_owed WHERE record = ?1", [record], |r| r.get(0)).unwrap();
        db.execute("DELETE FROM record_owed", []).unwrap();
        n > 0
    }

    fn row(person: &str, name: &str, word: &str) -> CreditRow {
        CreditRow { person: Some(person.into()), name: name.into(), word: word.into(), ..Default::default() }
    }

    /// CRED.7 (kind 3): credits follow their sources. (a) Discogs' facts land after the panel opened: the record is owed once (LV1).
    /// (b) MusicBrainz no longer names Maëlle Dour: her credit goes, owed once. (e) a source answers the same again: nothing owed.
    /// (d) MusicBrainz answers the release is gone: "asked, none" kept with its time (FA15, VR40), and its part of each credit goes; the
    /// files' and Discogs' stay. (c) Discogs switched off reads nothing, so its kept credits stay. Never a credit flapping at a
    /// re-read; never a credit kept with a source that no longer names it. Red first: no store.
    #[test]
    fn credits_follow_their_sources() {
        let cat = cratarr_discography::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap();
        let record = record(&cat, 3, &[(MUSIC, vec![("mixer", "Gwen Arzel")])]);
        let _ = owed(&cat, record);
        let mb = "release:mb-all";
        let mut violin = row("md", "Maëlle Dour", "instrument");
        violin.attributes = vec!["guest".into(), "violin".into()];
        violin.track = vec![(1, 2), (1, 3)];
        let first = [violin.clone(), row("ga", "Gwen Arzel", "mix")];
        assert!(cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", mb, Some(&first), false, 10)).unwrap());
        assert!(owed(&cat, record), "MusicBrainz's read owes the record");
        // (a) Discogs lands later: owed once.
        assert!(cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "discogs", "release:4010", Some(&[row("90408", "Lou Kerjean", "Artwork")]), false, 11)).unwrap());
        assert!(owed(&cat, record), "(a) Discogs' facts owe the record");
        // (e) The same answer again: nothing.
        assert!(!cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", mb, Some(&first), false, 12)).unwrap());
        assert!(!owed(&cat, record), "(e) the same answer owes nothing");
        // (b) Maëlle Dour no longer named: her credit goes, owed once.
        assert!(cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", mb, Some(&[row("ga", "Gwen Arzel", "mix")]), false, 13)).unwrap());
        assert!(owed(&cat, record), "(b) owed");
        let names = |cat: &Catalogue| said(cat, record).into_iter().map(|s| (s.source, s.name)).collect::<std::collections::BTreeSet<_>>();
        assert!(!names(&cat).iter().any(|(_, n)| n == "Maëlle Dour"), "(b) her credit went with its one source");
        // (d) MusicBrainz knows the release no more: "asked, none" with its time; its part goes, the others stay.
        assert!(cat.file().write_blocking(|cat_tx| cat.keep_credits(cat_tx, record, "musicbrainz", mb, None, false, 14)).unwrap());
        let facts = cat.facts_said(record).unwrap();
        assert!(facts.iter().any(|f| f.fact == "credits" && f.source == "musicbrainz" && f.of == mb && f.value.is_none() && f.at == 14), "(d) asked, none: {facts:?}");
        let now = names(&cat);
        assert!(!now.iter().any(|(s, _)| s == "musicbrainz"), "(d) MusicBrainz's part gone: {now:?}");
        assert!(now.contains(&("discogs".to_string(), "Lou Kerjean".to_string())) && now.contains(&("files@0".to_string(), "Gwen Arzel".to_string())), "(c), (d) the others stay: {now:?}");
    }
}

#[cfg(test)]
mod lists_tests {
    use super::super::*;
            use cratarr_domain::facts::Reference;
    use cratarr_discography::discography_catalogue::CatalogueTracklists;
    use crate::app::records_catalogue::RecordsCatalogue;

    fn t(position: u32, title: &str, secs: i64) -> RefTrack {
        RefTrack { side: None, disc: 1, position, title: title.to_string(), length_ms: Some(secs * 1000), recording: None }
    }

    fn salt(n: u32) -> Vec<RefTrack> {
        (1..=n).map(|i| t(i, &format!("S{i}"), 200 + i64::from(i) * 7)).collect()
    }

    /// VR7 (b) and VR40 (H5): one list per reference, two releases of one source both kept; a re-read of one replaces it alone, and
    /// another reference's of the same source stays (VR6 (c), VR23 (b)). Red first: `reference_tracks` keyed (record, source), a
    /// later read of a source's other release replacing the first unsaid.
    #[test]
    fn two_releases_of_one_source_are_two_lists() {
        let cat = Catalogue::open(None).unwrap();
        let salt_lines = cat.record_for_tests("Salt Lines", 0);
        let (d70, d70v) = (Reference::new("discogs", "release", "D70"), Reference::new("discogs", "release", "D70v"));
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, salt_lines, &d70, &salt(12), 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, salt_lines, &d70v, &salt(10), 2)).unwrap();
        let kept = |cat: &Catalogue| cat.lists_kept(salt_lines).unwrap().into_iter().map(|l| (l.reference.value, l.tracks.len(), l.at)).collect::<Vec<_>>();
        assert_eq!(kept(&cat), [("D70".to_string(), 12, 1), ("D70v".to_string(), 10, 2)], "two Discogs versions, neither replaced unsaid");
        cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, salt_lines, &d70v, &salt(9), 3)).unwrap();
        assert_eq!(kept(&cat), [("D70".to_string(), 12, 1), ("D70v".to_string(), 9, 3)], "a re-read replaces its reference's row alone");
        let rows: i64 = cat.db().query_row("SELECT count(*) FROM reference_tracks WHERE record = ?1 AND value = 'D70v'", [salt_lines], |r| r.get(0)).unwrap();
        assert_eq!(rows, 1, "never two rows of one reference");
        // VR23 (b): a pasted link to another release lets go of no other reference's list.
        cat.file().write_blocking(|cat_tx| cat.forget_list(cat_tx, salt_lines, &d70v)).unwrap();
        assert_eq!(kept(&cat), [("D70".to_string(), 12, 1)]);
    }

    /// VR8's store half: a list's reference found by a name search alone, never confirmed, is a guess's; a link's, the files', a
    /// group's read release and a confirmed one are not. Red first: no reference on a list, so no list could be told a guess.
    #[test]
    fn a_guess_is_told_by_its_reference() {
        let cat = Catalogue::open(None).unwrap();
        let r = cat.record_for_tests("Salt Lines", 0);
        let subject = ids::record(r);
        for (value, how) in [("P70s", "search"), ("R70", "group"), ("P70", "link"), ("P70c", "search")] {
            let reference = Reference::new("bandcamp", "album", value);
            cat.db()
                .execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'bandcamp', 'album', ?2, 1, ?3)", params![subject, value, how])
                .unwrap();
            cat.file().write_blocking(|cat_tx| cat.keep_list(cat_tx, r, &reference, &salt(7), 1)).unwrap();
        }
        cat.db().execute("UPDATE \"references\" SET confirmed = 1 WHERE value = 'P70c'", []).unwrap();
        let guessed: Vec<(String, bool)> = cat.lists_kept(r).unwrap().into_iter().map(|l| (l.reference.value, l.guessed)).collect();
        assert_eq!(guessed, [("P70".into(), false), ("P70c".into(), false), ("P70s".into(), true), ("R70".into(), false)]);
    }
}

#[cfg(test)]
mod records_tests {
    use super::super::*;
    use cratarr_discography::discography_catalogue::testing::kites;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistLists, CatalogueLabels, CatalogueReferences};
    use crate::app::records_catalogue::RecordsCatalogue;

    /// R1: a link pasted by hand is taken by nothing but another hand, whatever takes; a retired record holds no release, and
    /// gives up one it held to the live record that names it.
    #[test]
    fn a_hand_is_never_taken_and_a_retired_record_holds_no_release() {
        let cat = Catalogue::open(None).unwrap();
        let (pasted, matched, retired) = (ids::record(cat.record_for_tests("Two Rooms", 2)), ids::record(cat.record_for_tests("Two Rooms", 2)), cat.record_for_tests("Partial Shore", 0));
        let release = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r2");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &pasted, &release, "hand")).unwrap());
        assert!(!cat.file().write_blocking(|cat_tx| cat.take_reference(cat_tx, &matched, &release, "search")).unwrap(), "a certain match takes no hand");
        assert!(!cat.file().write_blocking(|cat_tx| cat.take_reference(cat_tx, &matched, &release, "files")).unwrap());
        assert_eq!(cat.subject_of(&release).unwrap(), [pasted.clone()]);
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &matched, &release, "hand")).unwrap(), "a hand takes from a hand");
        assert_eq!(cat.subject_of(&release).unwrap(), [matched.clone()]);

        let (old, shore) = (ids::record(retired), cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r6"));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &old, &shore, "hand")).unwrap(), "held while it lives");
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &old, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", "g6"), "files")).unwrap());
        cat.db().execute("UPDATE records SET retired_at = 5 WHERE id = ?1", [retired]).unwrap();
        assert!(!cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &old, &cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r7"), "hand")).unwrap(), "retired: no release, even by hand");
        let live = ids::record(cat.record_for_tests("Partial Shore", 3));
        assert!(cat.file().write_blocking(|cat_tx| cat.set_reference(cat_tx, &live, &shore, "files")).unwrap(), "a retired record gives up its release to the live one, even a hand's");
        assert_eq!(cat.subject_of(&shore).unwrap(), [live]);
        assert_eq!(cat.references_of(&old).unwrap().into_iter().map(|(r, _)| r.kind).collect::<Vec<_>>(), ["release-group"], "it keeps its group");
    }

    /// A refused write deletes nothing: every holder is weighed before any lets go, so a guess held beside a hand (made here
    /// with the one-holder index dropped, the guess first) is still there after a certain match is refused by the hand.
    #[test]
    fn a_refused_write_deletes_nothing() {
        let cat = Catalogue::open(None).unwrap();
        let [guess, pasted, matched] = ["Guess", "Pasted", "Match"].map(|t| ids::record(cat.record_for_tests(t, 1)));
        assert!(guess < pasted, "the guess comes first");
        cat.db().execute_batch("DROP INDEX references_one").unwrap();
        for (subject, how) in [(&guess, "search"), (&pasted, "hand")] {
            cat.db().execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'musicbrainz', 'release', 'r1', 1, ?2)", params![subject, how]).unwrap();
        }
        let release = cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release", "r1");
        assert!(!cat.file().write_blocking(|cat_tx| cat.take_reference(cat_tx, &matched, &release, "files")).unwrap(), "a hand holds it");
        assert_eq!(cat.subject_of(&release).unwrap(), [guess, pasted], "nothing let go of");
    }

    // ---- F15: rows of one Discogs master, or one release group, are one record

    /// The release memory holding a release's master (F15), as a read of the release left it.
    fn remembered(cat: &Catalogue, release: i64, master: i64) {
        cat.db().execute("INSERT OR REPLACE INTO discogs_masters (release, master, at) VALUES (?1, ?2, 1)", params![release, master]).unwrap();
    }

    /// F15.2: (a) Kite Theory's record not had "Night Walks" holds release 3600003, whose master the memory knows (5000002); their Discogs
    /// list then names master 5000002 "Night Walks": the row is found by its master, no record made. (b) A label's kept rows "Night Walks"
    /// by Kite Theory, releases 3600004 and 3600005, both of master 5000002 by the memory, and a had untagged "Night Walks" credited to
    /// Kite Theory (the one artist of the name): the two rows count as one album, so either opened joins the had record (F11.2), never
    /// refused as "several". Rows of two masters, or of a master and a release whose master is unknown, stay two.
    #[test]
    fn rows_of_one_master_are_one_album_before_x8_is_asked() {
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let night = kites(&cat, kite, "Night Walks", &[("discogs", "release", "3600003")]);
        remembered(&cat, 3600003, 5000002);
        let records = |cat: &Catalogue| cat.db().query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0)).unwrap();
        let before = records(&cat);
        let row = Listing { title: "Night Walks".into(), artist: "Kite Theory".into(), kind: Some("album".into()), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "master", "5000002")], ..Listing::default() };
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_listing(cat_tx, Some(ArtistId::from_raw(kite)), std::slice::from_ref(&row), "link")).unwrap(), [night], "(a) found by its master");
        assert_eq!(records(&cat), before, "(a) no record made");
        // (b)
        let cat = Catalogue::open(None).unwrap();
        let kite = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Kite Theory")).unwrap();
        let had = cat.record_for_tests("Night Walks", 3);
        cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [had]).unwrap();
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![had, kite]).unwrap();
        let label = cat.file().write_blocking(|cat_tx| cat.label_for(cat_tx, "Low Tide Records")).unwrap();
        let listed = |release: &str| cratarr_discography::discography_catalogue::labels::LabelListed {
            reference: cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release),
            title: "Night Walks".into(),
            artist: "Kite Theory".into(),
            year: Some(2020),
            catno: format!("LTR-{release}"),
            ..Default::default()
        };
        cat.file().write_blocking(|cat_tx| cat.keep_label_rows(cat_tx, label, "discogs", &[listed("3600004"), listed("3600005")], None, true, 1)).unwrap();
        for release in [3600004, 3600005] {
            remembered(&cat, release, 5000002);
        }
        let kept = cat.label_kept(label).unwrap().unwrap();
        assert!(kept.rows.iter().all(|(_, r)| *r == Some(had)), "(b) on the label's page both rows are the had record's: {:?}", kept.rows);
        let opened = |release: &str| {
            let row = Listing { title: "Night Walks".into(), artist: "Kite Theory".into(), refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("discogs", "release", release)], ..Listing::default() };
            cat.file().write_blocking(|cat_tx| cat.keep_opened(cat_tx, &row, Some(label), 0)).unwrap().map(|r| cratarr_discography::records::merged_end(&cat.db(), r).unwrap().unwrap())
        };
        assert_eq!(opened("3600004"), Some(had), "(b) the two rows of one master are one album: joined to the had record");
        // Two masters: two albums, so a name several albums share joins nothing (X8).
        remembered(&cat, 3600005, 5000003);
        let other = opened("3600005");
        assert_ne!(other, Some(had), "two masters: two albums, X8");
    }
}
