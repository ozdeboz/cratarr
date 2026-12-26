use cratarr_store::catalogue::Catalogue;

/// What served asks of the catalogue.
pub trait ServedCatalogue {
    /// The catalogue's rows changed: outside a pass (`changed_outside_pass`), or by a pass that ended.
    fn reread_done(&self) -> tokio::sync::futures::Notified<'_>;

    /// The albums' gains reader, as its server attaches it (OWN-1's cut: the analyses' owner stands above the catalogue).
    fn attach_gains(&self, gains: std::sync::Arc<dyn cratarr_core::gains::AlbumGains>);

    /// Where a track's row file is (`row_line`), as its server answers it: the library sits above the catalogue (OWN-1, cut 24),
    /// so the server hands the lookup in as it opens over the catalogue. Once; a later one is ignored.
    fn attach_row_of(&self, row_of: impl Fn(cratarr_domain::ids::TrackId) -> Option<(i64, String)> + Send + Sync + 'static);
}

impl ServedCatalogue for Catalogue {
    fn reread_done(&self) -> tokio::sync::futures::Notified<'_> {
        self.reread_field().notified()
    }

    fn attach_gains(&self, gains: std::sync::Arc<dyn cratarr_core::gains::AlbumGains>) {
        let _ = self.gains_field().set(gains);
    }

    fn attach_row_of(&self, row_of: impl Fn(cratarr_domain::ids::TrackId) -> Option<(i64, String)> + Send + Sync + 'static) {
        let _ = self.row_of().set(Box::new(row_of));
    }
}

#[cfg(test)]
mod tests;
