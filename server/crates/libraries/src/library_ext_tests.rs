//! The tests of libraries's methods on the library, moved with them.

#[cfg(test)]
mod release_type_tests {
    use super::super::*;

    #[test]
    fn another_server_s_album_is_typed_by_the_rule() {
        let album = |title: &str, tracks: u32, secs: f64, artist: &str| cratarr_core::source::Album {
            id: "x".into(),
            title: title.into(),
            artist: Some(artist.into()),
            year: None,
            added: None,
            path: None,
            tracks,
            format: None,
            bitrate_kbps: None,
            duration_secs: Some(secs),
            tags: Vec::new(),
            library: None,
            copies: Vec::new(),
            artists: Vec::new(),
            editions: None,
            release: Default::default(),
        };
        let typed = |mut a: cratarr_core::source::Album| {
            type_by_rule(&mut a);
            (a.release.kind, a.release.secondary)
        };
        assert_eq!(typed(album("Odd", 10, 2700.0, "Ott")), (Some("album".into()), Vec::<String>::new()));
        assert_eq!(typed(album("Odd", 5, 1300.0, "Ott")), (Some("ep".into()), Vec::new()));
        assert_eq!(typed(album("Odd", 2, 420.0, "Ott")), (Some("single".into()), Vec::new()));
        assert_eq!(typed(album("Hits", 14, 3600.0, "Various Artists")), (Some("album".into()), vec!["compilation".to_string()]));
        let mut said = album("Odd", 2, 420.0, "Ott");
        said.release.kind = Some("album".into());
        assert_eq!(typed(said).0.as_deref(), Some("album"), "what is known stays");
    }
}
