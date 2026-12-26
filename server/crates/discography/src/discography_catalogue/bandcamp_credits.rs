//! What the trait's methods from `store`'s `catalogue::bandcamp_credits` read of their own file, as it held it.

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;

/// A page's lookup as kept: the credit's name it was asked by, its outcome (the asker's own form), and when it was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptCredit {
    pub credit: String,
    pub outcome: String,
    pub at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discography_catalogue::CatalogueBandcampPages;

    /// BCA.4: a page keeps its last lookup by its normal form, replaced by the next; a page that is no album's keeps nothing.
    #[test]
    fn a_page_keeps_its_last_lookup() {
        let cat = Catalogue::open(None).unwrap();
        let page = "https://quay.bandcamp.com/album/tidewater";
        assert_eq!(cat.bandcamp_credit(page).unwrap(), None, "none asked yet");
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_credit(cat_tx, &format!("{page}?from=search"), "Quay", "first", 1)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_credit(cat_tx, page, "Quay", "second", 2)).unwrap();
        let kept = KeptCredit { credit: "Quay".into(), outcome: "second".into(), at: 2 };
        assert_eq!(cat.bandcamp_credit("http://quay.bandcamp.com:80/album/tidewater#t").unwrap(), Some(kept), "the last, by its normal form");
        cat.file().write_blocking(|cat_tx| cat.keep_bandcamp_credit(cat_tx, "https://quay.example.org/album/elsewhere", "Quay", "x", 1)).unwrap();
        assert_eq!(cat.bandcamp_credit("https://quay.example.org/album/elsewhere").unwrap(), None);
    }
}
