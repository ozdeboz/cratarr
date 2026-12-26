//! What the trait's methods from `store`'s `catalogue::records` read of their own file, as it held it.

use cratarr_discography::discography_catalogue::records::ReferenceRow;

/// The one reference of `source` that speaks for a record: a link pasted by hand, else its release (or album page) before its
/// release group or master, else the surest found (the References panel's one rule).
pub fn main_ref<'k>(refs: &'k [(cratarr_catalogue::catalogue::identity::Ref, ReferenceRow)], source: &str) -> Option<&'k (cratarr_catalogue::catalogue::identity::Ref, ReferenceRow)> {
    let kind = |r: &cratarr_catalogue::catalogue::identity::Ref| match r.kind.as_str() {
        "release" | "album" => 0,
        "release-group" | "master" => 1,
        _ => 2,
    };
    let how = |h: &str| match h {
        "hand" => 0,
        "files" => 1,
        "link" => 2,
        _ => 3,
    };
    refs.iter().filter(|(r, _)| r.source == source).min_by_key(|(r, row)| (row.how != "hand", kind(r), how(&row.how)))
}
