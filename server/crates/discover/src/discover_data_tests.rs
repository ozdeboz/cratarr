//! The tests moved with the methods of `discover_data`.

#[cfg(test)]
mod userdata {
    use cratarr_domain::ids::AccountId;
    use cratarr_store::userdata::UserData;
    use crate::discover_data::DiscoverData;

    #[test]
    fn discover_keeps_its_answers_and_leaves_out_an_artist_said_no_to_twice() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "rg-1", "bonobo", "no")).unwrap();
        u.file().write_blocking(|ud_tx| u.name_discover_answer(ud_tx, &AccountId::from_raw("me"), "rg-1", "Black Sands", "Bonobo", Some(2010), None)).unwrap();
        let kept = u.discover_exclusions(&AccountId::from_raw("me")).unwrap();
        assert_eq!((kept[0].name.as_deref(), kept[0].artist.as_deref(), kept[0].year), (Some("Black Sands"), Some("Bonobo"), Some(2010)), "its names kept with it");
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "rg-2", "air", "wanted")).unwrap();
        let (albums, artists) = u.discover_answered(&AccountId::from_raw("me")).unwrap();
        assert!(albums.contains("rg-1") && albums.contains("rg-2"));
        assert!(artists.is_empty(), "one no is not the artist's");
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "rg-3", "bonobo", "no")).unwrap();
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "rg-4", "air", "wanted")).unwrap();
        let (_, artists) = u.discover_answered(&AccountId::from_raw("me")).unwrap();
        assert_eq!(artists.into_iter().collect::<Vec<_>>(), ["bonobo"], "wanted is no no");
        assert!(u.discover_answered(&AccountId::from_raw("you")).unwrap().0.is_empty(), "each account its own");
        u.file().write_blocking(|ud_tx| u.set_discover_found(ud_tx, &AccountId::from_raw("me"), 5, "{}")).unwrap();
        assert_eq!(u.discover_found(&AccountId::from_raw("me")).unwrap(), Some((5, "{}".into())));
    }

    #[test]
    fn discover_leaves_out_an_artist_said_no_to_as_an_artist_at_once() {
        let u = UserData::open(None).unwrap();
        u.file().write_blocking(|ud_tx| u.answer_discover(ud_tx, &AccountId::from_raw("me"), "artist:air", "air", "artist")).unwrap();
        let (albums, artists) = u.discover_answered(&AccountId::from_raw("me")).unwrap();
        assert!(artists.contains("air"), "once is enough");
        assert!(albums.contains("artist:air"));
        assert_eq!(u.discover_exclusions(&AccountId::from_raw("me")).unwrap().len(), 1, "listed with the exclusions");
        u.file().write_blocking(|ud_tx| u.unanswer_discover_artist(ud_tx, &AccountId::from_raw("me"), "air")).unwrap();
        assert!(u.discover_answered(&AccountId::from_raw("me")).unwrap().1.is_empty(), "taken back");
    }
}
