//! Index's methods on the catalogue, as an extension trait the move made.

use cratarr_store::catalogue::Catalogue;

/// What index asks of the catalogue.
pub trait IndexCatalogue {
    /// Tests elsewhere: the crates' facts as read kept past the library's builds since (`Library::builds`), as a build whose songs'
    /// facts are not read yet leaves them: since 3a-3 a build of the catalogue's own library reads them again at the next asking.
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_kept_past_builds_for_tests(&self, server: &dyn crate::serve::view::ServeView);
}

impl IndexCatalogue for Catalogue {
    #[cfg(any(test, feature = "test-utils"))]
    fn facts_kept_past_builds_for_tests(&self, server: &dyn crate::serve::view::ServeView) {
        let (builds, genres) = server.facts_library().map_or((0, 0), |l| (l.builds(), l.builds_for_genres()));
        // Its server's build too, which a build moves (G3: the facts' own server, as in production, so the facts see it).
        let built = server.facts_changed_at();
        if let Some(kept) = self.facts().lock().unwrap().as_mut() {
            kept.kept.stamps.credited = builds.saturating_sub(genres);
            kept.kept.stamps.genres = genres;
            kept.kept.stamps.built = built;
        }
    }
}
