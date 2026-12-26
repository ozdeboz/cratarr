//! What the trait's methods from `store`'s `userdata::works` read of their own file, as it held it.

#[cfg(test)]
use cratarr_store::userdata::UserData;

/// A work as kept: (title, composers as JSON).
pub type KeptWork = (String, String);
/// The work a work is a part of, as kept (0.12): (the parent, its title, the part's number in it).
pub type KeptParent = (String, String, Option<u32>);
/// A work as a release's answer gives it: (id, title, composers as JSON, its parent where MusicBrainz names one).
pub type ReadWork = (String, String, String, Option<KeptParent>);

/// A mark as kept before 0.13: `classical` or `not`.
pub fn mark_of(classical: bool) -> cratarr_domain::record::ClassicalMark {
    if classical { cratarr_domain::record::ClassicalMark::Classical } else { cratarr_domain::record::ClassicalMark::Not }
}

#[cfg(test)]
mod work_titles_tests {
    use super::*;
    use crate::discography_data::DiscographyData;

    /// SCENARIOS-MN MN.1: the work titles are kept (song → its work and that work's title), written only where a row differs, and
    /// never counted as a works fact (a write never rebuilds the classical index).
    #[test]
    fn work_titles_are_kept_and_written_only_where_changed() {
        let u = UserData::open(None).unwrap();
        let rows: std::collections::BTreeMap<String, (String, String)> = [("tr-3".to_string(), ("w-3".to_string(), "Concerto for Piano and Orchestra no. 2 in B-flat major, op. 83: III. Andante – Più adagio".to_string()))].into();
        let stamp = u.works_stamp().unwrap();
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_work_titles(ud_tx, &rows)).unwrap(), 1);
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_work_titles(ud_tx, &rows)).unwrap(), 0, "nothing changed, nothing written");
        assert_eq!(u.work_titles().unwrap(), std::collections::HashMap::from([("tr-3".to_string(), "Concerto for Piano and Orchestra no. 2 in B-flat major, op. 83: III. Andante – Più adagio".to_string())]));
        assert_eq!(u.works_stamp().unwrap(), stamp, "never a works fact");
        assert_eq!(u.file().write_blocking(|ud_tx| u.set_work_titles(ud_tx, &std::collections::BTreeMap::new())).unwrap(), 1, "a row gone");
        assert!(u.work_titles().unwrap().is_empty());
    }
}
