//! What Discogs says of the library's albums and artists, and of Discover's release groups (0.9.8, the owner: Missing
//! genres lacked Discogs' genres and styles; labels and catalogue numbers, credits, artist profiles; Discover's genres),
//! kept a while (`UserData::discogs_facts`). An album is asked when its fixes or its page are read, and in the background
//! for the albums missing a genre or a year; a release group in a Discover look. An album's genres and styles go into
//! the library's words as Discogs' too (as the harvest's), so every place the words reach has them.

#[cfg(test)]
use cratarr_records::app::discogs::MbLabel;
#[cfg(test)]
use cratarr_catalogue::catalogue::identity::Ref;

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_records::app::discogs_facts::album_subject;
    use cratarr_records::app::discogs_facts::kept_labels;
    use cratarr_records::app::discogs_facts::label_named;
    use cratarr_records::app::discogs_facts::musicbrainz_labels;
    use cratarr_records::app::discogs_facts::musicbrainz_subject;
    use cratarr_records::app::discogs_facts::read_record;
    use cratarr_discography::discography_data::DiscographyData;

    /// F9: a reference an album's labels were kept with, at Discogs (its facts) or at MusicBrainz (its release's labels, kept beside
    /// them), names the label one may be made by, by that name; another names none. The crates read Discogs' labels alone, as before.
    #[test]
    fn a_label_is_named_by_what_its_album_kept() {
        let (nonesuch, other) = ("00000000-0000-4000-8000-000000000902", "00000000-0000-4000-8000-000000000903");
        let served = cratarr_served::serve::Serve::open(None, &|_| None).unwrap();
        let facts = r#"{"labels":[{"name":"Low Tide Records","catno":"LTR-012","id":23528},{"name":"Kite Records"}]}"#;
        served.userdata.file().write_blocking(|ud_tx| served.userdata.set_discogs_facts(ud_tx, "album:al-1", Some(facts), 1)).unwrap();
        let kept = serde_json::to_string(&[MbLabel { name: "Nonesuch".into(), mbid: nonesuch.into(), catno: None }]).unwrap();
        served.userdata.file().write_blocking(|ud_tx| served.userdata.set_discogs_facts(ud_tx, &musicbrainz_subject("al-1"), Some(&kept), 1)).unwrap();
        let named = |r: Ref| label_named(&served.userdata, &r).unwrap();
        assert_eq!(named(Ref::new("discogs", "label", "23528")), Some(("Low Tide Records".to_string(), false)));
        assert_eq!(named(Ref::new("musicbrainz", "label", nonesuch)), Some(("Nonesuch".to_string(), false)));
        assert_eq!(named(Ref::new("discogs", "label", "4401")), None);
        assert_eq!(named(Ref::new("musicbrainz", "label", other)), None);
        assert_eq!(named(Ref::new("discogs", "master", "23528")), None, "a label's reference alone");
        assert_eq!(musicbrainz_labels(&served.userdata, "al-1").unwrap().len(), 1);
        assert_eq!(kept_labels(&served.userdata).unwrap().get("al-1"), Some(&vec!["Low Tide Records".to_string(), "Kite Records".to_string()]), "the crates as before");
        assert_eq!(kept_labels(&served.userdata).unwrap().len(), 1, "MusicBrainz's kept labels are no album's facts");
    }

    /// S11: a record's Discogs read is kept in one write: its facts, the read's due marker, with what they say (Discogs' words,
    /// the library's genres and type). A failure keeps none of them, so the record stays due, never read with no words until
    /// its facts go stale.
    #[tokio::test]
    async fn a_records_discogs_facts_and_words_are_kept_together() {
        let served = crate::app::app_serve::testing::with_empty_catalogue();
        let record = served.catalogue().record_for_tests("Night Ferry", 2);
        // Its words not kept, as a full disk would: a TEMP trigger on the writer's own connection.
        served.userdata.exec_for_tests("CREATE TEMP TRIGGER no_words BEFORE INSERT ON words_asked BEGIN SELECT RAISE(ABORT, 'refused'); END");
        // No MusicBrainz release, no Discogs reference and no names: read with nothing asked outside.
        assert!(read_record(served.library.clone(), served.catalogue.clone(), served.userdata.clone(), record, cratarr_outside::app::outside::By::for_tests()).await.is_err(), "the words' failure said");
        let kept = served.userdata.discogs_facts(&album_subject(&cratarr_domain::ids::served::record(record))).unwrap();
        assert!(kept.is_none(), "nothing kept, so the record stays due: {kept:?}");
    }
}
