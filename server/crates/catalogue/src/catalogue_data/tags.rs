//! What the trait's methods from `store`'s `userdata::tags` read of their own file, as it held it.

#[cfg(test)]
use cratarr_store::userdata::UserData;

/// A tag as it is kept: trimmed, lower case; `None` when nothing is left.
pub fn clean(tag: &str) -> Option<String> {
    let t = tag.trim().to_lowercase();
    (!t.is_empty()).then_some(t)
}

pub(super) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue_data::CatalogueData;

    #[test]
    fn tags_are_kept_clean_and_once() {
        let u = UserData::open(None).unwrap();
        assert!(u.file().write_blocking(|ud_tx| u.add_tag(ud_tx, "al-x", "  Gig ")).unwrap());
        assert!(!u.file().write_blocking(|ud_tx| u.add_tag(ud_tx, "al-x", "gig")).unwrap(), "already there, whatever the case");
        assert!(u.file().write_blocking(|ud_tx| u.add_tag(ud_tx, "al-x", "Summer")).unwrap());
        assert!(!u.file().write_blocking(|ud_tx| u.add_tag(ud_tx, "al-x", "   ")).unwrap(), "nothing to add");
        assert_eq!(u.tags_of("al-x").unwrap(), ["gig", "summer"]);
        assert_eq!(u.all_tags().unwrap(), [("gig".to_string(), 1), ("summer".to_string(), 1)]);
        assert_eq!(u.albums_tagged("GIG").unwrap(), ["al-x"]);
        assert!(u.file().write_blocking(|ud_tx| u.remove_tag(ud_tx, "al-x", "GIG")).unwrap());
        assert!(!u.file().write_blocking(|ud_tx| u.remove_tag(ud_tx, "al-x", "gig")).unwrap());
        assert_eq!(u.file().write_blocking(|ud_tx| u.clear_tags(ud_tx, "al-x")).unwrap(), ["summer"]);
        assert!(u.tags_of("al-x").unwrap().is_empty());
    }
}
