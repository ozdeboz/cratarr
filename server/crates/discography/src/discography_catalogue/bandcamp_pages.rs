//! What the trait's methods from `store`'s `catalogue::bandcamp_pages` read of their own file, as it held it.
use std::collections::HashSet;

use anyhow::Result;

use cratarr_store::catalogue::Catalogue;
use crate::discography_catalogue::DiscographyCatalogue;

/// A page as the table keys it: the album page's normal form (`bandcamp_ids::album_page`); none for a page that is no album's.
pub fn key(page: &str) -> Option<String> {
    cratarr_outside::bandcamp_ids::album_page(page)
}

/// The catalogue's Bandcamp pages as core's port hands them to the outside services: the records' own, over the catalogue's file,
/// held as an `Arc` where it is kept or borrowed for one call. A type of its own, so the port's impl stands with the records'
/// tables wherever they are (the owner, 2026-12-21, by question).
pub struct Pages<C>(pub C);

impl<C: std::ops::Deref<Target = Catalogue> + Send + Sync> cratarr_core::serve::pages::BandcampPages for Pages<C> {
    fn keep_pages(&self, pages: &[(String, usize)], at: i64) -> Result<()> {
        // A port's call, from outside the catalogue: its top, every page in one transaction.
        let cat = &*self.0;
        cat.catalogue_file().write_blocking(|tx| {
            for (page, streamable) in pages {
                cat.keep_bandcamp_page(tx, page, *streamable, at)?;
            }
            Ok(())
        })
    }

    fn silent_pages(&self, pages: &[&str]) -> Result<HashSet<String>> {
        self.0.silent_bandcamp_pages(pages.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discography_catalogue::DiscographyCatalogue;

    /// CN4: a page keeps its last read's count by its normal form; silent only at 0, a page never read unknown, a page that is no
    /// album's keeps nothing.
    #[test]
    fn a_page_keeps_how_many_of_its_tracks_can_be_heard() {
        let cat = Catalogue::open(None).unwrap();
        let (silent, heard, unread) = ("https://quay.bandcamp.com/album/silent", "https://quay.bandcamp.com/album/heard", "https://quay.bandcamp.com/album/unread");
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, &format!("{silent}?from=search"), 0, 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, heard, 0, 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, heard, 2, 2)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_page(cat_tx, "https://quay.example.org/album/elsewhere", 0, 1)).unwrap();
        let asked = [silent, heard, unread, "https://quay.example.org/album/elsewhere"];
        assert_eq!(cat.silent_bandcamp_pages(asked).unwrap(), HashSet::from([silent.to_string()]), "the read again replaces the count");
        assert!(cat.silent_bandcamp_pages([&*format!("http://quay.bandcamp.com:80/album/silent#t")]).unwrap().len() == 1, "by its normal form");
    }
}
