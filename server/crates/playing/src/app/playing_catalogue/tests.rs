//! The tests of playing's methods on the catalogue, moved with them.

#[cfg(test)]
mod catalogue {
    use std::path::PathBuf;
    use rusqlite::params;
    use cratarr_store::catalogue::testing::gone_a_day;
    use cratarr_catalogue::catalogue::testing::identified;
    use cratarr_store::catalogue::testing::music;
    use cratarr_store::catalogue::testing::read_as_audio;
    use cratarr_store::catalogue::testing::retired;
    use cratarr_catalogue::catalogue::testing::track_in_first;
    use cratarr_catalogue::catalogue::testing::walked_and_read;
    use cratarr_catalogue::catalogue_ext::{CatalogueScan, CatalogueLinks, CatalogueFiles, CatalogueMoves};
    use crate::app::playing_catalogue::PlayingCatalogue;
    use cratarr_discography::discography_catalogue::CatalogueRecordRows;

    #[test]
    fn every_identified_file_gets_a_lasting_track_id() {
        let d = music();
        let cat = cratarr_catalogue::catalogue::testing::open_with_folders(None, vec![d.clone()]).unwrap();
        cat.walk_all();
        assert_eq!(identified(&cat), (0, 0), "tags not read yet: no ids");
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (0, 2));
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, "A - B (2020)/01 One.mp3".to_string())));
        assert_eq!(identified(&cat), (0, 0), "ids are given once");
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_folder_renamed_outside_cratarr_keeps_its_track_ids() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        let two = track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap();
        std::fs::rename(d.join("A - B (2020)"), d.join("A - B (2020) [FLAC]")).unwrap();
        cat.walk_all();
        assert_eq!(cat.status().unwrap().files, 2, "gone files are not counted twice");
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), None, "gone, waiting");
        read_as_audio(&cat);
        assert_eq!(identified(&cat), (2, 0), "same file names and lengths: recognised, no new ids");
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, "A - B (2020) [FLAC]/01 One.mp3".to_string())));
        assert_eq!(track_in_first(&cat, "A - B (2020) [FLAC]/02 Two.flac"), Some(two));
        std::fs::remove_dir_all(&d).ok();
    }

    /// A3.1.3: a copy whose files went (moved outside Cratarr) is not had while they are gone; recognised as moved within the day, it
    /// is had again, on the same tracks (the 24 hours are for track ids alone, `GONE_KEEP_SECS`).
    #[test]
    fn a_copy_back_within_a_day_is_had_again() {
        let d = music();
        let cat = walked_and_read(vec![d.clone()]);
        identified(&cat);
        let (one, two) = (track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap(), track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap());
        let record = cat.record_for_tests("B", 0);
        cat.db().execute("UPDATE tracks SET record = ?1 WHERE id IN (?2, ?3)", params![record, one, two]).unwrap();
        let had = || cat.record(record).unwrap().unwrap().had;
        assert!(had(), "its copy there");
        std::fs::rename(d.join("A - B (2020)"), d.join("A - B (2020) [FLAC]")).unwrap();
        cat.walk_all();
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), None, "gone, waiting");
        assert!(!had(), "gone: not had, its tracks kept for the day");
        read_as_audio(&cat);
        identified(&cat);
        assert_eq!(track_in_first(&cat, "A - B (2020) [FLAC]/01 One.mp3"), Some(one), "recognised as moved");
        assert!(had(), "back within the day: had again, on the same tracks");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A track is the record's (0101): two copies hold its id, and it lives until the last of them goes.
    #[test]
    fn a_track_with_two_copies_retires_with_the_last() {
        let (a, b) = (music(), music());
        let cat = walked_and_read(vec![a.clone(), b.clone()]);
        identified(&cat);
        let rel = "A - B (2020)/01 One.mp3";
        let one = track_in_first(&cat, rel).unwrap();
        cat.file().write_blocking(|cat_tx| cat.set_tracks(cat_tx, &[((1, rel.to_string()), Some(one))])).unwrap();
        let lost = |dir: &PathBuf| {
            std::fs::remove_file(dir.join(rel)).unwrap();
            cat.walk_all();
            gone_a_day(&cat);
            identified(&cat);
        };
        lost(&b);
        assert!(!retired(&cat, one), "a copy is left");
        assert_eq!(cat.file_of(cratarr_domain::ids::TrackId::from_raw(one)), Some((0, rel.to_string())));
        lost(&a);
        assert!(retired(&cat, one), "the last copy went");
        std::fs::remove_dir_all(&a).ok();
        std::fs::remove_dir_all(&b).ok();
    }

    #[test]
    fn a_wind_s_tracks_are_found_at_once_as_one_by_one() {
        let a = music();
        let cat = walked_and_read(vec![a.clone()]);
        identified(&cat);
        let one = track_in_first(&cat, "A - B (2020)/01 One.mp3").unwrap();
        let two = track_in_first(&cat, "A - B (2020)/02 Two.flac").unwrap();
        cat.file().write_blocking(|cat_tx| cat.record_links(cat_tx, "jf", "music", &[("j-2".into(), 0, "A - B (2020)/02 Two.flac".into())], 1)).unwrap();
        let (one, two) = (cratarr_rules::ids::song(one), cratarr_rules::ids::song(two));
        let each = |items: &[(&str, &str)]| -> Vec<(i64, String, Option<u64>)> {
            items
                .iter()
                .map_while(|(s, i)| {
                    let (folder, rel) = cat.file_of(cat.track_of_source(s, i)?)?;
                    let d = cat.duration_of(cratarr_domain::ids::FolderKey::of_row(folder), &rel);
                    Some((folder, rel, d))
                })
                .collect()
        };
        let asked = [("cratarr", two.as_str()), ("jf", "j-2"), ("cratarr", one.as_str()), ("jf", "j-unknown"), ("cratarr", one.as_str())];
        let found: Vec<(i64, String, Option<u64>)> = cat.files_of_sources(&asked).into_iter().map(|(_, mut files)| files.remove(0)).collect();
        assert_eq!(found, each(&asked));
        assert_eq!(found.len(), 3, "up to the first it has no file of: {found:?}");
        assert_eq!(found[1], (0, "A - B (2020)/02 Two.flac".to_string(), Some(200_000)), "a server's id, linked");
        assert!(cat.files_of_sources(&[]).is_empty());
        std::fs::remove_dir_all(&a).ok();
    }
}
