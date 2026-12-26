//! The tests moved with the methods of `served_catalogue`.

#[cfg(test)]
mod catalogue {
    use crate::catalogue::testing::one_track_twice;
    use crate::serve::served_catalogue::ServedCatalogue;
    use crate::catalogue_ext::CatalogueLines;

    /// The row file comes from the lookup its server attached (cut 24: the library sits above the catalogue).
    #[test]
    fn a_tracks_row_comes_from_the_lookup_its_server_attached() {
        let (root, cat) = one_track_twice();
        cat.attach_row_of(|track| (track.number() == 77).then(|| (1, "A/01.mp3".to_string())));
        assert_eq!(cat.row_line(cratarr_domain::ids::TrackId::from_raw(77)).as_deref(), Some("../own/A/01.mp3"));
        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod folders {
    use std::sync::Arc;
    use std::time::Duration;
    use crate::serve::served_catalogue::ServedCatalogue;

    /// A pass's end tells the library at once (the owner, 2026-12-08: in a release too), as a change outside a pass does: what the
    /// pass read is in the list now, not at the build's next check a minute on. Each told once; a build that built nothing wakes
    /// no pass (`a_build_that_built_no_folder_wakes_no_pass`), so no chain.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_pass_that_ends_tells_the_library_at_once() {
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        while tokio::time::timeout(Duration::from_millis(20), cat.reread_done()).await.is_ok() {}
        let pass = tokio::spawn(crate::catalogue_ext::folders::run(cat.clone(), Vec::new, |_: &cratarr_store::catalogue::Catalogue| {}));
        let told = tokio::time::timeout(Duration::from_secs(10), cat.reread_done()).await.is_ok();
        pass.abort();
        assert!(told, "the first pass ended and told no one");
    }

    /// A pass is named while it runs, with what it does, so a jump of memory in it says so; between passes it is not.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_pass_is_named_while_it_runs() {
        let cat = Arc::new(cratarr_store::catalogue::Catalogue::open(None).unwrap());
        while tokio::time::timeout(Duration::from_millis(20), cat.reread_done()).await.is_ok() {}
        let heard = Arc::new(std::sync::Mutex::new(Vec::new()));
        let hears = heard.clone();
        let after = move |_: &cratarr_store::catalogue::Catalogue| hears.lock().unwrap().extend(cratarr_core::memwatch::works());
        let pass = tokio::spawn(crate::catalogue_ext::folders::run(cat.clone(), Vec::new, after));
        assert!(tokio::time::timeout(Duration::from_secs(10), cat.reread_done()).await.is_ok(), "the first pass ends");
        pass.abort();
        let heard = heard.lock().unwrap().clone();
        assert!(heard.iter().any(|w| w.starts_with("folder pass (after the pass) ")), "named with its step: {heard:?}");
    }
}
