use anyhow::Result;
use cratarr_store::catalogue::Catalogue;
use cratarr_catalogue::catalogue_ext::served::FileRow;
use cratarr_catalogue::catalogue_ext::{CatalogueLines, CatalogueServedRows};

/// What playlists asks of the catalogue.
pub trait PlaylistsCatalogue {
    /// What the catalogue knows of the file each playlist line names, in order: a playlist's rows (decision 0023).
    /// Lines are relative to the Music folder (`place_of_line`). Files it has not read leave the facts empty. Blocking.
    fn line_rows(&self, source: &str, lines: &[String]) -> Result<Vec<FileRow>>;

    /// What the catalogue knows of each of these files (folder, rel), in order; `None` leaves the facts empty. Blocking.
    fn place_rows(&self, places: &[Option<(i64, String)>]) -> Result<Vec<FileRow>>;
}

impl PlaylistsCatalogue for Catalogue {
    fn line_rows(&self, source: &str, lines: &[String]) -> Result<Vec<FileRow>> {
        let places: Vec<Option<(i64, String)>> = lines.iter().map(|l| self.place_of_line(l)).collect();
        self.rows_at(source, &places)
    }

    fn place_rows(&self, places: &[Option<(i64, String)>]) -> Result<Vec<FileRow>> {
        self.rows_at("", places)
    }
}

#[cfg(test)]
#[path = "playlists_catalogue_tests.rs"]
mod playlists_catalogue_tests;
