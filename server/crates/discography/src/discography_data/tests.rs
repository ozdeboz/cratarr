//! The tests of discography's methods on the user data, moved with them.

#[cfg(test)]
mod overrides_tests {
    use super::super::*;
    use serde_json::json;
    use crate::discography_data::UserDataOverrides;

    #[test]
    fn facts_are_checked_as_they_are_set() {
        assert_eq!(overrides::check("type", &json!("EP")), Ok(Some(json!("ep"))));
        assert!(overrides::check("type", &json!("mixtape")).is_err());
        assert_eq!(overrides::check("secondary", &json!(["Live", "live", " Compilation "])), Ok(Some(json!(["live", "compilation"]))));
        assert!(overrides::check("secondary", &json!(["gig"])).is_err(), "only the secondary types");
        assert_eq!(overrides::check("year", &json!(1972)), Ok(Some(json!(1972))));
        assert!(overrides::check("year", &json!("1972")).is_err());
        assert_eq!(overrides::check("genres", &json!(["Jazz", " jazz", "", "Soul"])), Ok(Some(json!(["Jazz", "Soul"]))));
        assert_eq!(overrides::check("classical", &json!(false)), Ok(Some(json!(false))));
        assert_eq!(overrides::check("genres", &Value::Null), Ok(None), "null resets");
        // Changed by design (COU.13 (d), OQ-COU-2 (a)): a record's title is a hand fact with Reset; its artists stay its files'.
        assert_eq!(overrides::check("title", &json!(" Kind of Blue ")), Ok(Some(json!("Kind of Blue"))), "a title by hand");
        assert!(overrides::check("title", &json!("  ")).is_err(), "a title is some words");
        assert!(overrides::check("artist", &json!("Miles Davis")).is_err(), "a file's own artists are its credit");
    }

    #[test]
    fn facts_are_set_and_reset_for_several_records_at_once() {
        let u = UserData::open(None).unwrap();
        let albums = ["al-1".to_string(), "al-2".to_string()];
        u.file().write_blocking(|ud_tx| u.set_overrides(ud_tx, &albums, &[("type".into(), Some(json!("ep"))), ("year".into(), Some(json!(1999)))], 100)).unwrap();
        let before = u.overrides_stamp(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_overrides(ud_tx, &albums[..1], &[("year".into(), None), ("genres".into(), Some(json!(["Dub"])))], 200)).unwrap();
        assert_ne!(u.overrides_stamp(None).unwrap(), before);
        let all = u.overrides().unwrap();
        assert_eq!(all["al-1"], overrides::Overrides { kind: Some("ep".into()), genres: Some(vec!["Dub".into()]), ..Default::default() });
        assert_eq!(all["al-2"], overrides::Overrides { kind: Some("ep".into()), year: Some(1999), ..Default::default() });
        assert_eq!(u.overrides_of("al-1").unwrap().fields(), ["type", "genres"]);
        assert_eq!(u.overrides_of("al-3").unwrap(), overrides::Overrides::default());
    }
}

#[cfg(test)]
mod words_tests {
    use super::super::*;
    use crate::discography_data::UserDataDiscogs;

    #[test]
    fn an_album_more_moves_the_discogs_stamp_and_a_round_asking_old_ones_again_does_not() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_discogs_facts(ud_tx, "album:a", Some("{}"), 1)).unwrap();
        let said = u.discogs_albums_stamp().unwrap();
        assert_eq!(said, 1);
        u.file().write_blocking(|ud_tx| u.set_discogs_facts(ud_tx, "album:a", Some("{}"), 2)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_discogs_facts(ud_tx, "album:unknown there", None, 3)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_discogs_facts(ud_tx, "artist:x", Some("{}"), 3)).unwrap();
        assert_eq!(u.discogs_albums_stamp().unwrap(), said, "asked again, nothing said, and no album's");
        u.file().write_blocking(|ud_tx| u.set_discogs_facts(ud_tx, "album:b", Some("{}"), 4)).unwrap();
        assert_eq!(u.discogs_albums_stamp().unwrap(), 2);
    }
}

#[cfg(test)]
mod works_tests {
    use super::super::*;
    use crate::discography_data::{UserDataMusicBrainz, UserDataWorks, UserDataPersons};

    #[test]
    fn a_release_and_its_works_are_kept_and_one_not_found_is_asked_again_sooner() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r1", Some("{\"genres\":[\"classical\"]}"), &[("w1".into(), "Sonata".into(), "[]".into(), None)], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r2", None, &[], 100)).unwrap();
        assert_eq!(u.mb_releases().unwrap().keys().collect::<Vec<_>>(), ["r1"]);
        assert_eq!(u.mb_works().unwrap()["w1"].0, "Sonata");
        assert_eq!(u.mb_releases_asked(50, 50).unwrap().len(), 2);
        assert_eq!(u.mb_releases_asked(50, 200).unwrap(), ["r1".to_string()].into(), "the one not found is due first");
    }

    /// CRED.17, OQ-CRED-2 (a): a release 0.17 read, whose credits it never kept (no `with_credits` in its facts), is due again; one read
    /// since with its credits kept is not; one not found is no release to ask again. Red first: there was no such list.
    #[test]
    fn a_release_read_before_its_credits_were_kept_is_asked_again() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-017", Some("{\"genres\":[\"classical\"],\"with_parents\":true}"), &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-018", Some("{\"with_parents\":true,\"with_credits\":true}"), &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-gone", None, &[], 100)).unwrap();
        assert_eq!(u.mb_releases_without_credits().unwrap(), ["r-017".to_string()].into());
    }

    /// SCENARIOS-RN2 RN2.3 (a record's pending reads, asked for one subject): one release's "due again" is what the works round's
    /// two lists hold of it, never another answer: before its credits, before its parents, read since with both, not found, never asked.
    #[test]
    fn one_releases_again_is_the_rounds_lists() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-017", Some("{\"with_parents\":true}"), &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-old", Some("{\"with_credits\":true}"), &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-018", Some("{\"with_parents\":true,\"with_credits\":true}"), &[], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-gone", None, &[], 100)).unwrap();
        let mut again = u.mb_releases_without_parents().unwrap();
        again.extend(u.mb_releases_without_credits().unwrap());
        for r in ["r-017", "r-old", "r-018", "r-gone", "r-never"] {
            assert_eq!(u.mb_release_again(r).unwrap(), again.contains(r), "{r}");
        }
        assert_eq!(again.len(), 2, "two due again: {again:?}");
    }

    #[test]
    fn a_movement_s_work_is_kept_and_a_release_kept_before_is_asked_again() {
        let u = UserData::open(None).unwrap();
        // Kept before the parents were read (0.10's facts), and one read since.
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-old", Some("{\"genres\":[\"classical\"]}"), &[], 100)).unwrap();
        let movement = ("w-5-1".to_string(), "Symphony no. 5: I.".to_string(), "[]".to_string(), Some(("w-5".to_string(), "Symphony no. 5".to_string(), Some(1))));
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-new", Some("{\"with_parents\":true}"), &[movement], 100)).unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-gone", None, &[], 100)).unwrap();
        assert_eq!(u.mb_releases_without_parents().unwrap(), ["r-old".to_string()].into());
        assert_eq!(u.mb_work_parents().unwrap()["w-5-1"], ("w-5".to_string(), "Symphony no. 5".to_string(), Some(1)));
        // Asked again, MusicBrainz no longer names the parent: forgotten, and the stamp moves.
        let before = u.works_stamp().unwrap();
        u.file().write_blocking(|ud_tx| u.set_mb_release(ud_tx, "r-new", Some("{\"with_parents\":true}"), &[("w-5-1".into(), "Symphony no. 5: I.".into(), "[]".into(), None)], 101)).unwrap();
        assert!(u.mb_work_parents().unwrap().is_empty());
        assert_ne!(u.works_stamp().unwrap(), before);
    }

    #[test]
    fn a_performance_name_keeps_its_person_and_its_asking_apart() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.add_persons(ud_tx, &[("aphex".into(), "rdj".into(), "Richard D. James".into())])).unwrap();
        assert!(u.artists_asked(0).unwrap().is_empty(), "seen from the person's side, not asked yet");
        u.file().write_blocking(|ud_tx| u.set_artist_asked(ud_tx, "aphex", Some(45), 100)).unwrap();
        assert_eq!(u.persons().unwrap()["aphex"], ("rdj".to_string(), "Richard D. James".to_string()), "asking keeps the person");
        assert_eq!(u.artist_discogs().unwrap()["aphex"], 45u64);
        u.file().write_blocking(|ud_tx| u.set_discogs_names(ud_tx, 45, Some("Richard David James"), &["AFX".into(), "Polygon Window".into()], 100)).unwrap();
        assert_eq!(u.discogs_names().unwrap()[&45u64], ["Richard David James", "AFX", "Polygon Window"]);
    }

    #[test]
    fn a_composer_key_keeps_its_first_alias() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.note_composer_keys(ud_tx, &[("name:brahms".into(), "Brahms".into())], &[], 1)).unwrap();
        u.file().write_blocking(|ud_tx| u.note_composer_keys(ud_tx, &[("name:brahms".into(), "Other".into())], &[("name:brahms".into(), "mb-brahms".into())], 2)).unwrap();
        u.file().write_blocking(|ud_tx| u.note_composer_keys(ud_tx, &[], &[("name:brahms".into(), "mb-other".into())], 3)).unwrap();
        assert_eq!(u.composer_keys().unwrap()["name:brahms"], ("Brahms".to_string(), Some("mb-brahms".to_string())));
    }
}

#[cfg(test)]
mod userdata {
    use cratarr_store::userdata::UserData;
    use crate::discography_data::{UserDataReleaseTypes, UserDataDiscogs, UserDataMusicBrainz};

    #[test]
    fn discogs_genres_and_covers_are_kept() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_discogs_genres(ud_tx, &[("al-1".into(), vec!["Electronic".into(), "Dub".into()]), ("al-2".into(), Vec::new())], 100)).unwrap();
        assert_eq!(u.discogs_genres().unwrap(), [("al-1".to_string(), vec!["Electronic".to_string(), "Dub".to_string()])].into());
        u.file().write_blocking(|ud_tx| u.set_rg_cover(ud_tx, "rg-1", None, 5)).unwrap();
        assert_eq!(u.rg_cover("rg-1").unwrap(), Some((5, None)));
        assert_eq!(u.rg_cover("rg-2").unwrap(), None);
    }

    #[test]
    fn release_types_are_kept_by_their_key_and_one_without_a_type_waits() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_release_types(ud_tx, &[("mb:a".into(), Some("ep".into()), vec!["live".into()]), ("mb:b".into(), None, Vec::new()), ("dc:al-1".into(), Some("single".into()), Vec::new())], 100)).unwrap();
        let all = u.release_types().unwrap();
        assert_eq!(all.get("mb:a"), Some(&(Some("ep".to_string()), vec!["live".to_string()])));
        assert!(!all.contains_key("mb:b"), "nothing known");
        assert_eq!(u.release_types_asked("mb:", 200).unwrap(), ["a".to_string()].into(), "b asked again after a while");
        assert_eq!(u.release_types_asked("mb:", 50).unwrap().len(), 2);
        assert_eq!(u.release_types_asked("dc:", 50).unwrap(), ["al-1".to_string()].into());
    }

    #[test]
    fn release_types_an_older_rule_found_are_asked_again_where_the_rule_changed_and_kept_until_then() {
        let u = UserData::open(None).unwrap();
        let found: [(String, Option<String>, Vec<String>); 3] = [
            ("mb:ep".into(), Some("ep".into()), Vec::new()),
            ("mb:album".into(), Some("album".into()), Vec::new()),
            ("dc:al-1".into(), Some("single".into()), Vec::new()),
        ];
        u.file().write_blocking(|ud_tx| u.set_release_types(ud_tx, &found, 100)).unwrap();
        u.db().execute("UPDATE release_types SET rule = 1", []).unwrap();
        assert!(u.release_types_asked("mb:", 0).unwrap().is_empty(), "every one of MusicBrainz's asked again (an edition kept an album)");
        assert_eq!(u.release_types_asked("dc:", 0).unwrap().len(), 1, "Discogs' as rule 1 found them");
        u.db().execute("UPDATE release_types SET rule = 0", []).unwrap();
        assert!(u.release_types_asked("dc:", 0).unwrap().is_empty(), "Discogs' before rule 1 asked again");
        assert_eq!(u.release_types().unwrap().get("dc:al-1"), Some(&(Some("single".to_string()), Vec::new())), "kept until then");
        u.file().write_blocking(|ud_tx| u.set_release_types(ud_tx, &found, 200)).unwrap();
        assert_eq!(u.release_types_asked("mb:", 0).unwrap().len(), 2, "asked by this rule: done");
        assert_eq!(u.release_types_asked("dc:", 0).unwrap().len(), 1);
    }

    #[test]
    fn original_years_are_kept_and_a_release_without_one_waits() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.set_original_years(ud_tx, &[("rel-a".into(), Some(2008)), ("rel-b".into(), None)], 100)).unwrap();
        assert_eq!(u.original_years().unwrap(), [("rel-a".to_string(), 2008)].into());
        let asked = |since| u.original_years_asked(since).unwrap().into_iter().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(asked(50), ["rel-a".to_string(), "rel-b".to_string()].into());
        assert_eq!(asked(200), ["rel-a".to_string()].into(), "one MusicBrainz knew no year for, asked again later");
    }
}
