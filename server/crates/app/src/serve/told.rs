//! The top's learner (OWN-1 S4): the composition root's own work, handed to Records' handle as the app is made (`App::new`).

use anyhow::Result;

use cratarr_discography::discography_catalogue::{CatalogueLabels, CatalogueRecordRows};

/// What a read taught, written in the catalogue's record glue (OWN-1 records row 20): the master joined or held, the artists credited
/// (`learn_from_read`, F15.1, F18.2), then the release's labels tied to the record it is now (RLB.1-.3, T-DC3-27). The composition
/// root's own work, kept beside Serve until B0 dissolves Serve into the top.
pub struct RecordGlueLearns;

impl cratarr_discography::serve::services::Learn for RecordGlueLearns {
    fn taught(&self, cat: &cratarr_store::catalogue::Catalogue, taught: &cratarr_discography::serve::services::Taught) -> Result<()> {
        let now = cat.file().write_blocking(|cat_tx| cat.learn_from_read(cat_tx, taught.record, &taught.read, &taught.also, &taught.artists))?;
        cat.file().write_blocking(|cat_tx| cat.tie_read_labels(cat_tx, now, &taught.read.source, &taught.labels))?;
        Ok(())
    }
}
